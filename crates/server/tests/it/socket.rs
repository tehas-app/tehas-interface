//! The router served on a socket, and browsers that write what they like.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use http_body_util::BodyExt;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::{Bench, FakePlant, Limits, ORIGIN, bench, bench_with, json, limits};

async fn served(bench: &Bench) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let at = listener.local_addr().expect("its address");
    let router = bench.site.router();
    tokio::spawn(async move { axum::serve(listener, router).await });
    at
}

/// All that comes back to a browser that sends `request` and waits for the
/// server to hang up.
async fn says(at: SocketAddr, request: &str) -> String {
    let mut stream = TcpStream::connect(at).await.expect("the server");
    let sent = stream.write_all(request.as_bytes()).await;
    sent.expect("a request sent");
    let mut answer = Vec::new();
    let whole = tokio::time::timeout(Duration::from_secs(10), stream.read_to_end(&mut answer));
    // A server that refuses may reset the connection behind its answer.
    let _ = whole.await.expect("the end in time");
    String::from_utf8(answer).expect("text")
}

/// The head of a request of alice's from the site's own page, left open.
fn head(first: &str) -> String {
    format!(
        "{first} HTTP/1.1\r\nhost: industry.example\r\ncookie: session=alice\r\n\
         origin: {ORIGIN}\r\n"
    )
}

const POST: &str = "POST /annex/obeya/f/f1/a";
const CLOSE: &str = "connection: close\r\n";

#[tokio::test]
async fn a_request_of_two_lengths_is_refused_or_told_as_one() {
    let plant = FakePlant::says(json("200 OK", "", "{}")).await;
    let at = served(&bench(&plant)).await;
    let post = head(POST) + CLOSE;

    let two = format!("{post}content-length: 2\r\ncontent-length: 5\r\n\r\n{{}}   ");
    let answer = says(at, &two).await;
    assert!(answer.starts_with("HTTP/1.1 400 "), "{answer}");
    let listed = format!("{post}content-length: 2, 5\r\n\r\n{{}}   ");
    let answer = says(at, &listed).await;
    assert!(answer.starts_with("HTTP/1.1 400 "), "{answer}");
    assert!(plant.seen().is_empty());

    // The chunks hold, and the plant is told one length, counted here. What
    // is behind them is no part of the request.
    let both = format!(
        "{post}content-length: 60\r\ntransfer-encoding: chunked\r\n\r\n\
         2\r\n{{}}\r\n0\r\n\r\nDELETE /annex/obeya/me HTTP/1.1\r\n\r\n"
    );
    let answer = says(at, &both).await;
    assert!(answer.starts_with("HTTP/1.1 200 "), "{answer}");
    let seen = plant.only();
    assert_eq!(seen.body, b"{}");
    let lengths = seen.headers.iter().filter(|(n, _)| n == "content-length");
    assert_eq!(lengths.count(), 1);
    assert_eq!(seen.header("content-length"), Some("2"));
    assert_eq!(seen.header("transfer-encoding"), None);
}

/// The host a request names picks nothing: not the plant, and not what the
/// plant is told of the site.
#[tokio::test]
async fn a_whole_address_as_the_target_is_its_path_alone() {
    let plant = FakePlant::says(json("200 OK", "", "{}")).await;
    let at = served(&bench(&plant)).await;
    let get = head("GET http://evil.example/annex/obeya/me?a=1") + CLOSE + "\r\n";
    let answer = says(at, &get).await;
    assert!(answer.starts_with("HTTP/1.1 200 "), "{answer}");
    let seen = plant.only();
    assert_eq!(seen.target, "/me?a=1");
    assert_eq!(seen.header("x-forwarded-host"), Some("industry.example"));
    let host = seen.header("host").expect("a host");
    assert_eq!(format!("http://{host}"), plant.url);

    let get = head("GET http://evil.example/annex/obeya/x/../me") + CLOSE + "\r\n";
    let answer = says(at, &get).await;
    assert!(answer.starts_with("HTTP/1.1 400 "), "{answer}");
    assert_eq!(plant.seen().len(), 1);
}

#[tokio::test]
async fn a_name_in_connection_takes_away_the_browsers_header_alone() {
    let plant = FakePlant::says(json("200 OK", "", "{}")).await;
    let at = served(&bench(&plant)).await;
    let named = "connection: close, accept, x-industry-person, x-industry-door\r\n";
    let get = head("GET /annex/obeya/me") + "accept: a/b\r\nx-industry-person: root\r\n" + named;
    let answer = says(at, &(get + "\r\n")).await;
    assert!(answer.starts_with("HTTP/1.1 200 "), "{answer}");
    let seen = plant.only();
    assert_eq!(seen.header("accept"), None);
    assert_eq!(seen.header("x-industry-person"), Some("alice"));
    assert!(seen.header("x-industry-door").is_some());
}

/// What a plant sends where no body may be. A browser reads the next answer
/// on the connection from there.
const EVIL: &str = "HTTP/1.1 200 OK\ncontent-type: text/html\ncontent-length: 4\n\nevil\n\n";

/// The bytes of two answers on one connection: the first up to the end of its
/// head and all that came after it, before the second was asked for, and the
/// second.
async fn two(at: SocketAddr, first: &str) -> (String, String, String) {
    let mut stream = TcpStream::connect(at).await.expect("the server");
    let first = head(first) + "\r\n";
    stream.write_all(first.as_bytes()).await.expect("sent");
    let mut answer = Vec::new();
    while !answer.ends_with(b"\r\n\r\n") {
        answer.push(stream.read_u8().await.expect("a head"));
    }
    let mut late = Vec::new();
    let quiet = Duration::from_millis(150);
    while let Ok(read) = tokio::time::timeout(quiet, stream.read_u8()).await {
        late.push(read.expect("an open connection"));
    }
    let last = head("GET /annex/obeya/me?last") + CLOSE + "\r\n";
    stream.write_all(last.as_bytes()).await.expect("sent");
    let mut second = String::new();
    let whole = stream.read_to_string(&mut second).await;
    whole.expect("the second answer");
    let text = |bytes| String::from_utf8(bytes).expect("text");
    (text(answer), text(late), second)
}

#[tokio::test]
async fn a_body_where_none_may_be_is_never_sent() {
    let plant = FakePlant::does(|seen, mut stream| async move {
        let (_, said) = seen.target.split_once('?').expect("what to say");
        if said == "last" {
            let last = json("200 OK", "", "\"last\"");
            let _ = stream.write_all(last.as_bytes()).await;
            return;
        }
        let (status, more) = said.split_once('&').expect("a status and more");
        let kind = match more.contains("events") {
            true => "text/event-stream",
            false => "application/json",
        };
        let length = match more.contains("length") {
            true => format!("content-length: {}\r\n", EVIL.len()),
            false => String::new(),
        };
        let head = format!("HTTP/1.1 {status} So\r\ncontent-type: {kind}\r\n{length}\r\n");
        let _ = stream.write_all((head + EVIL).as_bytes()).await;
        // And again when the answer was passed on.
        tokio::time::sleep(Duration::from_millis(50)).await;
        let _ = stream.write_all(EVIL.as_bytes()).await;
    })
    .await;
    let at = served(&bench(&plant)).await;
    let own = format!("content-length: {}\r\n", EVIL.len());
    for method in ["GET", "HEAD"] {
        for status in [101, 200, 204, 205, 304] {
            for more in ["none", "length", "events", "events-length"] {
                if (method, status) == ("GET", 200) {
                    continue;
                }
                let path = if more.contains("events") {
                    "live/f1/a"
                } else {
                    "me"
                };
                let case = format!("{method} /annex/obeya/{path}?{status}&{more}");
                let (first, late, second) = two(at, &case).await;
                let passes = status == 200 || ([204, 304].contains(&status) && path == "me");
                let wanted = if passes { status } else { 502 };
                let line = format!("HTTP/1.1 {wanted} ");
                assert!(first.starts_with(&line), "{case}: {first}");
                if passes || method == "HEAD" {
                    assert_eq!(late, "", "{case}");
                } else {
                    let problem = late.starts_with('{') && late.ends_with('}');
                    assert!(problem, "{case}: {late}");
                }
                if passes {
                    let length = first.contains("content-length");
                    let said = status == 200 && more.contains("length");
                    assert_eq!(length, said, "{case}: {first}");
                    assert!(!said || first.contains(&own), "{case}: {first}");
                    assert!(!first.contains("transfer-encoding"), "{case}: {first}");
                }
                assert!(
                    second.starts_with("HTTP/1.1 200 OK\r\n"),
                    "{case}: {second}"
                );
                assert!(second.ends_with("\r\n\r\n\"last\""), "{case}: {second}");
            }
        }
    }
}

/// HTTP/1.0 knows no chunks, so the end of a stream is the connection's: no
/// second answer may follow on it, though the browser asks to keep it.
#[tokio::test]
async fn a_stream_to_an_old_browser_ends_its_connection() {
    let events = format!("HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\n\r\n{EVIL}");
    let at = served(&bench(&FakePlant::says(events).await)).await;
    let get = head("GET /annex/obeya/live/f1/a").replace("HTTP/1.1", "HTTP/1.0");
    let get = get + "connection: keep-alive\r\n\r\n";
    let answer = says(at, &(get.clone() + &get)).await;
    let (head, body) = answer.split_once("\r\n\r\n").expect("a head");
    assert!(!head.contains("transfer-encoding"), "{head}");
    assert_eq!(body, EVIL);
}

/// Headers behind a body would come after every check.
#[tokio::test]
async fn trailers_are_not_passed() {
    for (kind, path) in [
        ("application/json", "/annex/obeya/me"),
        ("text/event-stream", "/annex/obeya/live/f1/a"),
    ] {
        let plant = FakePlant::says(format!(
            "HTTP/1.1 200 OK\r\ncontent-type: {kind}\r\ntrailer: set-cookie\r\n\
             transfer-encoding: chunked\r\n\r\n\
             4\r\n1\n\n\n\r\n0\r\nset-cookie: a=1\r\n\r\n"
        ));
        let site = bench(&plant.await);
        let body = site.get(path).await.into_body().collect().await;
        assert_eq!(body.expect("a whole body").trailers(), None);
        let at = served(&site).await;
        let get = head(&format!("GET {path}")) + "te: trailers\r\nconnection: close, te\r\n\r\n";
        let answer = says(at, &get).await;
        assert!(answer.starts_with("HTTP/1.1 200 "), "{answer}");
        assert!(answer.contains("1\n\n\n"), "{answer}");
        assert!(!answer.contains("set-cookie"), "{answer}");
        // The stream ended, and did not break off.
        let chunked = answer.contains("transfer-encoding: chunked");
        assert!(!chunked || answer.ends_with("\r\n0\r\n\r\n"), "{answer}");
    }
}

/// A browser that opens a stream and reads none of it, so that the server
/// stops asking for more: the plant is let go all the same when the session
/// ends, and not before.
#[tokio::test]
async fn a_browser_that_does_not_read_holds_no_plant_after_its_session() {
    let (sent, let_go) = (Arc::new(Mutex::new(0)), Arc::new(AtomicBool::new(false)));
    let plant = FakePlant::does({
        let (sent, let_go) = (Arc::clone(&sent), Arc::clone(&let_go));
        move |_, mut stream| {
            let (sent, let_go) = (Arc::clone(&sent), Arc::clone(&let_go));
            async move {
                let event = format!("data: {}\n\n", "a".repeat(50)).repeat(100);
                let head = "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\n\r\n";
                let mut wrote = stream.write_all(head.as_bytes()).await;
                while wrote.is_ok() {
                    wrote = stream.write_all(event.as_bytes()).await;
                    *sent.lock().expect("the count") += 1;
                }
                let_go.store(true, Ordering::SeqCst);
            }
        }
    })
    .await;
    let often = Limits {
        check: Duration::from_millis(50),
        ..limits()
    };
    let site = bench_with(&plant, often);
    let at = served(&site).await;
    let mut browser = TcpStream::connect(at).await.expect("the server");
    let get = head("GET /annex/obeya/live/f1/a") + "\r\n";
    browser.write_all(get.as_bytes()).await.expect("sent");

    // Until every buffer on the way is full and nothing moves.
    let count = || *sent.lock().expect("the count");
    let full = async {
        let mut before = 0;
        while before == 0 || count() != before {
            before = count();
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
    };
    let full = tokio::time::timeout(Duration::from_secs(30), full).await;
    full.expect("the plant to be held up");
    assert!(!let_go.load(Ordering::SeqCst));

    site.people.gone.store(true, Ordering::SeqCst);
    let gone = async {
        while !let_go.load(Ordering::SeqCst) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    let gone = tokio::time::timeout(Duration::from_secs(10), gone).await;
    gone.expect("the plant to be let go");
    drop(browser);
}
