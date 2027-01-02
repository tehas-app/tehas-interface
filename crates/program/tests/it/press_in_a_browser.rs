//! One click on the milestones page, and one message, choice, move and taking of
//! control in the chat, in a wide window and a narrow one, in a browser whose connection ends before
//! the press has its answer: the browser sends the press again by itself, and
//! industry hears of it once. A small proxy stands before the program, as the
//! people's does, and cuts the connection. Whether the browser sends it again is its
//! own choice, so a press that it sent once is followed by a new one, on a new page.
//! And the releases, which complete themselves while nothing is pressed.
//! Skipped where no browser is named in
//! `INDUSTRY_TEST_BROWSER`, as the pages' own tests are without one.

use std::io::Result;
use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use serde_json::json;
use tehas_interface_fake_industry::{Answer, Frame};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use tokio::task::JoinSet;

use super::chat;
use super::own_browser::{Profile, start_browser};
use super::through_industry::{CHAT, LANDING, Run, handle, known};

/// The most presses until the browser sends one again.
const TRIES: usize = 8;

/// How long the browser has to send a press again. It does so at once.
const AGAIN: Duration = Duration::from_secs(5);

/// What became of a press.
enum Got {
    NoBrowser,
    /// The browser did not send it again, so it shows nothing.
    SentOnce,
    /// What the page says after it, with the path and the id of each press that came.
    Said(String, Vec<String>),
}

/// A page that presses.
#[derive(Clone, Copy)]
struct Page {
    site: &'static str,
    path: &'static str,
    /// Industry's call.
    call: &'static str,
}

const MILESTONES: Page = Page {
    site: LANDING,
    path: "/factory/acme/milestones",
    call: "/v1/f/acme/milestones",
};

/// Before each script. A browser sends a request again only where its connection had
/// carried another one before. So a press waits until the page is loaded and one
/// more read of it is answered whole: then such a connection is free.
const FREE: &str = r#"<script>
let free = false;
addEventListener("load", async () => {
  await (await fetch(location.href)).text();
  free = true;
});
</script>"#;

/// Clicks once, and tells what the page then says.
const CLICK: &str = r#"<script>
window.confirm = () => true;
let clicked = false;
const look = setInterval(() => {
  const button = [...document.querySelectorAll("button.btn")].find((b) => b.textContent.includes("0.11.0"));
  const note = document.getElementById("ms-note");
  if (!clicked && button && free) { clicked = true; button.click(); }
  else if (clicked && !note.hidden) { clearInterval(look); fetch("/end", { method: "POST", body: note.textContent }); }
}, 50);
</script></body>"#;

/// Before each press in the chat. It waits for the queue, and presses once.
const IN_THE_CHAT: &str = r#"<script>
window.confirm = () => true;
const $ = (s) => document.querySelector(s);
const once = (press, done) => {
  let pressed = false;
  const look = setInterval(() => {
    const ready = free && $('.item[data-n="10"]') && $(".waits button");
    if (!pressed && ready) { pressed = true; press(); }
    else if (pressed && done()) {
      clearInterval(look);
      const wide = document.documentElement.scrollWidth <= innerWidth ? "" : ", wider than the window";
      const said = [...document.querySelectorAll(".note.local:not([hidden])")].map((n) => n.textContent).filter(Boolean);
      fetch("/end", { method: "POST", body: said.join() + "done at " + innerWidth + wide });
    }
  }, 50);
};
"#;

const SAY: &str = r#"
once(() => { $(".compose textarea").value = "hello"; $(".compose button").click(); },
  () => $(".compose textarea").value === "" && !$(".compose button").disabled);
</script></body>"#;

const CHOOSE: &str = r#"
once(() => $(".waits button").click(), () => !$(".waits button").disabled && !$(".thinking").hidden);
</script></body>"#;

const MOVE: &str = r#"
once(() => {
  const dataTransfer = new DataTransfer();
  const fire = (at, type) => at.dispatchEvent(new DragEvent(type, { bubbles: true, cancelable: true, dataTransfer }));
  const item = $('.item[data-n="10"]');
  fire(item, "dragstart");
  fire($('[data-list="prio"]'), "dragover");
  fire($('[data-list="prio"]'), "drop");
  fire(item, "dragend");
}, () => $('[data-list="prio"] .item[data-n="10"]'));
</script></body>"#;

const TAKE: &str = r#"
once(() => $(".take").click(), () => $(".take").hidden);
</script></body>"#;

/// Tells what the menu has as soon as the line below it is gone, or what that line
/// says once the page has given up.
const COMPLETES: &str = r#"<script>
const look = setInterval(() => {
  const few = document.querySelector(".shell-few");
  if (few && !few.textContent.includes("no longer")) return;
  clearInterval(look);
  const menu = [...document.querySelectorAll(".shell-nav a")].map((a) => a.textContent.trim());
  fetch("/end", { method: "POST", body: few ? few.textContent : menu.join() });
}, 50);
</script></body>"#;

/// What the proxy knows.
struct Proxy {
    page: Page,
    /// The page's script, after its own.
    script: String,
    program: u16,
    cookie: String,
    presses: AtomicUsize,
    /// The id of each press, and at the end what the page says.
    seen: UnboundedSender<(bool, String)>,
}

/// A head's first line and its headers, and the body.
pub(super) type Message = (String, Vec<(String, String)>, Vec<u8>);

pub(super) async fn read(from: &mut BufReader<TcpStream>) -> Result<Option<Message>> {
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

pub(super) async fn write(to: &mut TcpStream, (first, headers, body): Message) -> Result<()> {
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
        headers.push(("host".to_owned(), proxy.page.site.to_owned()));
        headers.push(("cookie".to_owned(), proxy.cookie.clone()));
        // The one press that is looked at; a choice has another one after it.
        let call = proxy.page.call.rsplit('/').next().unwrap_or("");
        let looked_at = post && first.contains(&format!("/{call} "));
        let cut = looked_at && proxy.presses.fetch_add(1, Ordering::SeqCst) == 0;
        if post {
            headers.push(("origin".to_owned(), format!("http://{}", proxy.page.site)));
            let id = headers.iter().find(|(n, _)| n == "x-industry-press");
            let id = id.map_or(String::new(), |(_, id)| id.clone());
            let path = first.split(' ').nth(1).unwrap_or("");
            let _ = proxy.seen.send((false, format!("{path} {id}")));
        }
        let mut program = TcpStream::connect(("127.0.0.1", proxy.program)).await?;
        write(&mut program, (first.clone(), headers, body)).await?;
        if first.contains("/events?") {
            // A stream goes on as it comes, for as long as both are there.
            let mut browser = browser.into_inner();
            tokio::io::copy(&mut program, &mut browser).await?;
            return Ok(());
        }
        if cut {
            // Industry has it by now, and is at work on it.
            tokio::time::sleep(Duration::from_millis(300)).await;
            return Ok(());
        }
        let answer = read(&mut BufReader::new(program)).await?;
        let Some((status, headers, mut body)) = answer else {
            return Ok(());
        };
        if first.starts_with(&format!("GET {} ", proxy.page.path)) {
            let page = String::from_utf8_lossy(&body);
            body = page
                .replace("</body>", &format!("{FREE}{}", proxy.script))
                .into_bytes();
        }
        write(browser.get_mut(), (status, headers, body)).await?;
    }
    Ok(())
}

/// Opens `page` in the browser, in a window as wide as `width`, and gives what it
/// says after its press.
async fn pressed(run: &Run, cookie: &str, page: Page, script: String, width: u32) -> Got {
    let browser = std::env::var_os("INDUSTRY_TEST_BROWSER").filter(|b| !b.is_empty());
    let Some(browser) = browser else {
        return Got::NoBrowser;
    };
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let port = listener.local_addr().expect("its address").port();
    let (tell, mut seen) = unbounded_channel();
    let proxy = Arc::new(Proxy {
        page,
        script,
        program: run.port,
        cookie: cookie.to_owned(),
        presses: AtomicUsize::new(0),
        seen: tell,
    });
    let proxied = Arc::clone(&proxy);
    // Its connections end with it: an open stream would hold up the program's end.
    let listens = tokio::spawn(async move {
        let mut open = JoinSet::new();
        while let Ok((stream, _)) = listener.accept().await {
            let proxy = Arc::clone(&proxy);
            open.spawn(async move { carry(&proxy, stream).await });
        }
    });
    let more = [
        format!("--window-size={width},844"),
        format!("http://127.0.0.1:{port}{}", page.path),
    ];
    let open = start_browser(Path::new(&browser), &Profile::new(), more, Stdio::null());
    let mut ids = Vec::new();
    let once = || proxied.presses.load(Ordering::SeqCst) == 1;
    let said = loop {
        let wait = if once() {
            AGAIN
        } else {
            Duration::from_secs(60)
        };
        match tokio::time::timeout(wait, seen.recv()).await {
            Ok(Some((true, said))) => break said,
            Ok(Some((false, id))) => ids.push(id),
            _ => break format!("nothing: {ids:?}"),
        }
    };
    drop(open);
    listens.abort();
    if once() {
        // Industry has it no more than once all the same.
        assert!(run.fake().arrived("POST", page.call) <= 1);
        eprintln!("SENT ONCE {}: {said}", page.call);
        return Got::SentOnce;
    }
    Got::Said(said, ids)
}

/// The presses of `path` were more than one by the browser, all with one id, and
/// one for industry.
fn hold_once(run: &Run, page: Page, path: &str, ids: &[String]) {
    let mut ids: Vec<_> = ids
        .iter()
        .filter(|id| id.starts_with(&format!("{path} ")))
        .collect();
    assert!(ids.len() > 1, "the browser sent it once: {ids:?}");
    ids.dedup();
    assert_eq!(ids.len(), 1, "{ids:?}");
    assert_eq!(run.fake().arrived("POST", page.call), 1);
}

#[tokio::test]
async fn one_click_is_one_press_when_the_browser_sends_it_again() {
    for _ in 0..TRIES {
        if one_click().await {
            return;
        }
    }
    panic!("the browser sent none of {TRIES} presses again");
}

/// One click on a new page: whether it showed what it is to show, or there is no
/// browser to show it.
async fn one_click() -> bool {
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
    run.fake()
        .record("GET", MILESTONES.call, Answer::json(&view));
    let done = Answer::json(&json!({"ok": true, "said": "Released once."}));
    let done = done.after(Duration::from_secs(1));
    run.fake().record("POST", MILESTONES.call, done);
    let got = pressed(&run, &cookie, MILESTONES, CLICK.to_owned(), 1280).await;
    if let Got::Said(said, ids) = &got {
        assert_eq!(said, "Released once.", "{ids:?}");
        hold_once(&run, MILESTONES, MILESTONES.path, ids);
    }
    run.stop().await;
    !matches!(got, Got::SentOnce)
}

/// The same for each press of the chat, at both widths: the box is emptied, the
/// choice goes on as a message, the move is drawn, control is taken.
#[tokio::test]
async fn one_press_in_the_chat_is_one_when_the_browser_sends_it_again() {
    let presses = [
        ("say", "/v1/f/acme/say", SAY),
        ("waits", "/v1/f/acme/waits", CHOOSE),
        ("queue", "/v1/f/acme/queue", MOVE),
        ("control", "/v1/f/acme/control", TAKE),
    ];
    for press in presses {
        for width in [1280, 500] {
            let mut shown = false;
            for _ in 0..TRIES {
                shown = one_press(press, width).await;
                if shown {
                    break;
                }
            }
            let name = press.0;
            assert!(
                shown,
                "{name}: the browser sent none of {TRIES} presses again"
            );
        }
    }
}

/// One press in the chat, on a new page in a window as wide as `width`, as
/// [`one_click`].
async fn one_press((name, call, script): (&str, &'static str, &str), width: u32) -> bool {
    let (run, cookie) = chat::start().await;
    let loose = |n: u32| json!({"issue": n, "title": "Fix it", "state": "CanStart"});
    let queue = |order: serde_json::Value| {
        let view = json!({"epics": {}, "loose": {"9": loose(9), "10": loose(10)}});
        json!({"order": order, "view": view, "next": [9], "paused": null})
    };
    let factories = json!([{"name": "acme", "waiting": false, "repo": "example/acme"}]);
    run.fake()
        .record("GET", "/v1/factories", Answer::json(&factories));
    let holder = if name == "control" {
        json!("Viewer 1")
    } else {
        json!(null)
    };
    let row = json!([{"issue": 4, "link": "example/acme/issues/4", "question": "Ship it?", "options": ["Yes"]}]);
    let events = [
        (
            "presence",
            json!({"here": 1, "holder": holder, "you": "Viewer 2"}),
        ),
        (
            "queue",
            queue(json!({"priority": [], "epics": [], "loose": [9, 10]})),
        ),
        ("waits", row.clone()),
    ];
    let events = events.map(|(event, data)| Frame::Event {
        id: None,
        event: Some(event.to_owned()),
        data: data.to_string(),
    });
    let stream = Answer::sse(&events).left_open();
    run.fake().record("GET", "/v1/f/acme/events", stream);
    run.fake()
        .record("GET", "/v1/f/acme/waits", Answer::json(&row));
    run.fake().record_presses("acme", 4);
    let done = match name {
        "queue" => queue(json!({"priority": [{"issue": 10}], "epics": [], "loose": [9, 10]})),
        "control" => json!({"holder": "Viewer 2"}),
        _ => json!({"ok": true}),
    };
    let done = Answer::json(&done).after(Duration::from_secs(1));
    run.fake().record("POST", call, done);
    let page = Page {
        site: CHAT,
        path: "/chat/acme",
        call,
    };
    let script = format!("{IN_THE_CHAT}{script}");
    let got = pressed(&run, &cookie, page, script, width).await;
    if let Got::Said(said, ids) = &got {
        assert_eq!(*said, format!("done at {width}"), "{name}: {ids:?}");
        hold_once(&run, page, &format!("/api/acme/{name}"), ids);
        let messages = usize::from(["say", "waits"].contains(&name));
        assert_eq!(run.fake().arrived("POST", "/v1/f/acme/say"), messages);
    }
    run.stop().await;
    !matches!(got, Got::SentOnce)
}

/// Opened while industry is still finding out what the person may read, the releases
/// with the menu take themselves anew, by a script, and have the whole menu then.
#[tokio::test]
async fn the_releases_complete_their_menu_by_themselves() {
    let run = Run::with_milestones(&["acme", "beta"], &["acme"]).await;
    run.signs_in("person-1", &handle('a'));
    let cookie = run.sign_in(LANDING).await;
    let some = known(&["acme"]).seen("waiting 00000000000000cc");
    run.fake().record("GET", "/v1/known", some);
    let page = Page {
        site: LANDING,
        path: "/factory/acme/releases?menu",
        call: "/v1/f/acme/releases",
    };
    let before = run.fake().arrived("GET", page.call);
    let opened = pressed(&run, &cookie, page, COMPLETES.to_owned(), 1280);
    let found_out = async {
        // The page's own script has run by the time it asks for its data.
        while run.fake().arrived("GET", page.call) == before {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let all = known(&["acme", "beta"]);
        run.fake().record("GET", "/v1/known", all);
        std::future::pending().await
    };
    let got = tokio::select! {
        got = opened => got,
        () = found_out => unreachable!("it goes on for ever"),
    };
    if let Got::Said(said, _) = got {
        assert_eq!(said, "Industry,Chat,acme,beta");
    }
    run.stop().await;
}
