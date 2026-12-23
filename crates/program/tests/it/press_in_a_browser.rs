//! One click on the milestones page, in a browser whose connection ends before
//! the press has its answer: the browser sends the press again by itself, and
//! industry hears of it once. A small proxy stands before the program, as the
//! people's does, and cuts the connection. Skipped where no browser is named in
//! `INDUSTRY_TEST_BROWSER`, as the pages' own tests are without one.

use std::io::Result;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use serde_json::json;
use tehas_interface_fake_industry::Answer;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use super::through_industry::{LANDING, Run, handle};

const PAGE: &str = "/factory/acme/milestones";
const CALL: &str = "/v1/f/acme/milestones";

/// Clicks once, and tells what the page then says.
const CLICK: &str = r#"<script>
window.confirm = () => true;
let clicked = false;
const look = setInterval(() => {
  const button = [...document.querySelectorAll("button.btn")].find((b) => b.textContent.includes("0.11.0"));
  const note = document.getElementById("ms-note");
  if (!clicked && button) { clicked = true; button.click(); }
  else if (clicked && !note.hidden) { clearInterval(look); fetch("/end", { method: "POST", body: note.textContent }); }
}, 50);
</script></body>"#;

/// What the proxy knows.
struct Proxy {
    program: u16,
    cookie: String,
    presses: AtomicUsize,
    /// The id of each press, and at the end what the page says.
    seen: UnboundedSender<(bool, String)>,
}

/// A head's first line and its headers, and the body.
type Message = (String, Vec<(String, String)>, Vec<u8>);

async fn read(from: &mut BufReader<TcpStream>) -> Result<Option<Message>> {
    let mut first = String::new();
    if from.read_line(&mut first).await? == 0 {
        return Ok(None);
    }
    let (mut headers, mut long) = (Vec::new(), None);
    loop {
        let mut line = String::new();
        from.read_line(&mut line).await?;
        let Some((name, value)) = line.trim().split_once(':') else {
            break;
        };
        let (name, value) = (name.to_ascii_lowercase(), value.trim().to_owned());
        if name == "content-length" {
            long = value.parse::<usize>().ok();
        } else if !["connection", "content-security-policy"].contains(&&*name) {
            headers.push((name, value));
        }
    }
    let mut body = vec![0; long.unwrap_or(0)];
    from.read_exact(&mut body).await?;
    Ok(Some((first.trim().to_owned(), headers, body)))
}

async fn write(to: &mut TcpStream, (first, headers, body): Message) -> Result<()> {
    let mut head = first + "\r\n";
    for (name, value) in headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str(&format!("content-length: {}\r\n\r\n", body.len()));
    to.write_all(head.as_bytes()).await?;
    to.write_all(&body).await
}

/// One connection of the browser, for as long as it lasts.
async fn carry(proxy: &Proxy, stream: TcpStream) -> Result<()> {
    let mut browser = BufReader::new(stream);
    while let Some((first, mut headers, body)) = read(&mut browser).await? {
        let post = first.starts_with("POST ");
        if first.starts_with("POST /end ") {
            let text = String::from_utf8_lossy(&body).into_owned();
            let _ = proxy.seen.send((true, text));
            return Ok(());
        }
        headers.retain(|(n, _)| !["host", "origin", "cookie", "accept-encoding"].contains(&&**n));
        headers.push(("host".to_owned(), LANDING.to_owned()));
        headers.push(("cookie".to_owned(), proxy.cookie.clone()));
        if post {
            headers.push(("origin".to_owned(), "http://industry.example".to_owned()));
            let id = headers.iter().find(|(n, _)| n == "x-industry-press");
            let id = id.map_or(String::new(), |(_, id)| id.clone());
            let _ = proxy.seen.send((false, id));
        }
        let mut program = TcpStream::connect(("127.0.0.1", proxy.program)).await?;
        write(&mut program, (first.clone(), headers, body)).await?;
        if post && proxy.presses.fetch_add(1, Ordering::SeqCst) == 0 {
            // Industry has it by now, and is at work on it.
            tokio::time::sleep(Duration::from_millis(300)).await;
            return Ok(());
        }
        let answer = read(&mut BufReader::new(program)).await?;
        let Some((status, headers, mut body)) = answer else {
            return Ok(());
        };
        if first.starts_with(&format!("GET {PAGE} ")) {
            let page = String::from_utf8_lossy(&body);
            body = page.replace("</body>", CLICK).into_bytes();
        }
        write(browser.get_mut(), (status, headers, body)).await?;
    }
    Ok(())
}

#[tokio::test]
async fn one_click_is_one_press_when_the_browser_sends_it_again() {
    let Some(browser) = std::env::var_os("INDUSTRY_TEST_BROWSER").filter(|b| !b.is_empty()) else {
        return;
    };
    let run = Run::with_milestones(&["acme"], &["acme"]).await;
    run.signs_in("person-1", &handle('a'));
    let cookie = run.sign_in(LANDING).await;
    let next =
        json!({"number": 2, "title": "0.11", "open_issues": 0, "closed_issues": 1, "epics": []});
    let view = json!({"view": {
        "repo": "example/acme", "target": null, "pending": null, "latest": "0.10.0",
        "hand": false, "own_releases": false, "buttons": {"minor": "0.11.0"},
        "patch_holds": [], "current": null, "next": next, "later": [],
        "backlog": null, "epics": [],
    }});
    run.fake().record("GET", CALL, Answer::json(&view));
    let done = Answer::json(&json!({"ok": true, "said": "Released once."}));
    let done = done.after(Duration::from_secs(1));
    run.fake().record("POST", CALL, done);

    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let port = listener.local_addr().expect("its address").port();
    let (tell, mut seen) = unbounded_channel();
    let proxy = Arc::new(Proxy {
        program: run.port,
        cookie,
        presses: AtomicUsize::new(0),
        seen: tell,
    });
    let listens = tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let proxy = Arc::clone(&proxy);
            tokio::spawn(async move { carry(&proxy, stream).await });
        }
    });
    let mut child = Command::new(browser)
        .args(["--headless", "--no-sandbox", "--disable-gpu"])
        .arg(format!("http://127.0.0.1:{port}{PAGE}"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        // Its own group, so that all its processes stop with it.
        .process_group(0)
        .spawn()
        .expect("the browser starts");
    let mut ids = Vec::new();
    let said = loop {
        match tokio::time::timeout(Duration::from_secs(60), seen.recv()).await {
            Ok(Some((true, said))) => break Some(said),
            Ok(Some((false, id))) => ids.push(id),
            _ => break None,
        }
    };
    let group = format!("-{}", child.id());
    let _ = Command::new("kill").args(["-TERM", "--", &group]).status();
    let _ = child.wait();
    listens.abort();

    assert_eq!(said.as_deref(), Some("Released once."), "{ids:?}");
    assert!(ids.len() > 1, "the browser sent it once: {ids:?}");
    ids.dedup();
    assert_eq!(ids.len(), 1, "{ids:?}");
    assert_eq!(run.fake().arrived("POST", CALL), 1);
    run.stop().await;
}
