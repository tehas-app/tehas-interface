//! What a browser itself does with a press: when the connection ends before the
//! answer it may send the request again, which the page's script never learns.
//! The id of the press is then the same, so the program can know it. Skipped
//! without a browser, as the pages are.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use crate::support::browser::{find_browser, launch, skipped, stop, workspace_root};

const PAGE: &str = r#"<!doctype html><html><body data-run="00ff00ff00ff00ff">
<script type="module">
import { send } from "/crates/pages/assets/page-press.wire.js";
const said = [];
for (const at of ["/cut", "/slow", "/cut"]) {
  // A connection that has carried an answer is one the browser uses again.
  await (await fetch("/read")).text();
  said.push(await send(at, { method: "POST", body: "{}" }).then((r) => r.status, () => "none"));
}
await fetch("/end", { method: "POST", body: said.join(" ") });
</script></body></html>"#;

/// Serves one connection for as long as it lasts, and says each POST: its path,
/// its id and its body.
fn serve(mut out: TcpStream, posts: &Sender<[String; 3]>) -> std::io::Result<()> {
    let mut reader = BufReader::new(out.try_clone()?);
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            return Ok(());
        }
        let (mut id, mut long) = (String::new(), 0);
        loop {
            let mut header = String::new();
            reader.read_line(&mut header)?;
            let Some((name, value)) = header.trim().split_once(':') else {
                break;
            };
            match name.to_ascii_lowercase().as_str() {
                "x-industry-press" => value.trim().clone_into(&mut id),
                "content-length" => long = value.trim().parse().unwrap_or(0),
                _ => {}
            }
        }
        let mut body = vec![0; long];
        reader.read_exact(&mut body)?;
        let path = line.split(' ').nth(1).unwrap_or("").to_owned();
        let post = line.starts_with("POST");
        if post {
            let body = String::from_utf8_lossy(&body).into_owned();
            let _ = posts.send([path.clone(), id, body]);
        }
        let (status, kind, body) = match path.as_str() {
            "/cut" => return out.shutdown(std::net::Shutdown::Both),
            "/slow" => (400, "application/problem+json", "{}".to_owned()),
            "/page" => (200, "text/html", PAGE.to_owned()),
            _ if path.ends_with(".js") => {
                let file = workspace_root().join(path.trim_start_matches('/'));
                (200, "text/javascript", std::fs::read_to_string(file)?)
            }
            _ => (200, "text/plain", String::new()),
        };
        write!(
            out,
            "HTTP/1.1 {status} Said\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\
             Cache-Control: no-store\r\n\r\n{body}",
            body.len()
        )?;
    }
}

#[test]
fn a_press_that_the_browser_sends_again_has_the_same_id() {
    let Some(browser) = find_browser() else {
        skipped("a_press_that_the_browser_sends_again_has_the_same_id");
        return;
    };
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = listener.local_addr().expect("its address").port();
    let (tell, posts) = channel();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let tell = tell.clone();
            std::thread::spawn(move || {
                let _ = serve(stream, &tell);
            });
        }
    });
    let url = format!("http://127.0.0.1:{port}/page");
    let mut child = launch(Path::new(&browser), &url, 800, 600);
    let mut seen: Vec<[String; 3]> = Vec::new();
    let end = loop {
        match posts.recv_timeout(Duration::from_secs(60)) {
            Ok([path, _, body]) if path == "/end" => break Some(body),
            Ok(post) => seen.push(post),
            Err(_) => break None,
        }
    };
    let told = child.told();
    stop(&mut child);
    let end = end.unwrap_or_else(|| panic!("no end: {seen:?}\n{told}"));
    let of = |path: &str| -> Vec<&str> {
        let posts = seen.iter().filter(|[p, _, _]| p == path);
        posts.map(|[_, id, _]| id.as_str()).collect()
    };
    // Each is told as the script's one press, which failed.
    assert_eq!(end, "none 400 none");
    // A 400 is not sent again, as a 408 is.
    assert_eq!(of("/slow").len(), 1, "{seen:?}");
    // Two presses were cut, and each was sent more than once, all with its id.
    let mut ids = of("/cut");
    let sent = ids.len();
    ids.dedup();
    assert_eq!(ids.len(), 2, "{seen:?}");
    assert!(sent > 2, "this browser sends no press again: {seen:?}");
    assert!(ids.iter().all(|id| id.starts_with("00ff00ff00ff00ff-")));
}
