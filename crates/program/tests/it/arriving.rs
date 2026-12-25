//! The body of a request that comes slowly, over a real connection and by a clock
//! that the test moves: of a press and of a framed view's call.

use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::through_industry::{LANDING, Run, handle};

const BODY: &str = r#"{"version":"0.11.0","action":"release"}"#;
/// Each way a body goes: the page's path, and industry's.
const WAYS: [(&str, &str); 2] = [
    ("/factory/acme/milestones", "/v1/f/acme/milestones"),
    ("/relay/green/x", "/v1/relay/green/x"),
];

async fn started() -> (Run, String) {
    let run = Run::start().await;
    run.fake().record_annexes("acme");
    run.fake().record_presses("acme", 7);
    run.signs_in("person-1", &handle('a'));
    let cookie = run.sign_in(LANDING).await;
    (run, cookie)
}

/// The head of a `POST` to `path` with a body of `long` bytes, as a page sends it
/// that goes on with its connection.
fn head(path: &str, cookie: &str, long: usize) -> String {
    format!(
        "POST {path} HTTP/1.1\r\nHost: {LANDING}\r\ncookie: {cookie}\r\n\
         origin: http://{LANDING}\r\ncontent-type: application/json\r\n\
         x-industry-login: person-1\r\nx-industry-relay: call\r\n\
         x-industry-method: POST\r\nx-industry-factory: acme\r\n\
         content-length: {long}\r\n\r\n"
    )
}

/// A connection to `run` that has sent `begun`, and the program has read it.
async fn sent(run: &Run, begun: &str) -> TcpStream {
    let mut s = TcpStream::connect(("127.0.0.1", run.port)).await.unwrap();
    s.write_all(begun.as_bytes()).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    s
}

#[tokio::test]
async fn a_slow_body_is_read_as_long_as_it_comes() {
    let (run, cookie) = started().await;
    for (path, call) in WAYS {
        let mut s = sent(&run, &head(path, &cookie, BODY.len())).await;
        tokio::time::pause();
        for piece in BODY.as_bytes().chunks(8) {
            tokio::time::sleep(Duration::from_secs(12)).await;
            s.write_all(piece).await.unwrap();
        }
        tokio::time::resume();
        let mut status = [0; 12];
        s.read_exact(&mut status).await.unwrap();
        assert_eq!(&status, b"HTTP/1.1 200", "{path}");
        assert_eq!(run.fake().arrived("POST", call), 1);
        let calls = run.fake().requests().into_iter();
        let came = calls.filter(|c| c.path == call).map(|c| c.body.len());
        assert_eq!(came.collect::<Vec<_>>(), [BODY.len()]);
    }
    run.stop().await;
}

/// The answer is a 400 that closes the connection. Another request stands in what
/// came of the body, and nobody reads it as one.
#[tokio::test]
async fn a_body_that_stops_is_a_400_and_the_last_of_its_connection() {
    let (run, cookie) = started().await;
    for (path, call) in WAYS {
        let within = format!("{}{BODY}", head(path, &cookie, BODY.len()));
        let begun = format!("{}{within}", head(path, &cookie, 5000));
        let mut s = sent(&run, &begun).await;
        let calls = run.fake().arrived("POST", call);
        tokio::time::pause();
        let from = tokio::time::Instant::now();
        let mut got = Vec::new();
        let _ = s.read_to_end(&mut got).await;
        let took = from.elapsed().as_secs();
        tokio::time::resume();
        let got = String::from_utf8_lossy(&got).to_lowercase();
        assert!(got.starts_with("http/1.1 400 "), "{path}: {got}");
        assert!(got.contains("\r\nconnection: close\r\n"), "{path}: {got}");
        assert!(got.contains("in time. nothing was done."), "{path}: {got}");
        assert_eq!(got.matches("http/1.1 ").count(), 1, "{path}: {got}");
        assert!((29..35).contains(&took), "{path}: {took} s");
        assert_eq!(run.fake().arrived("POST", call), calls, "{path}");
    }
    run.stop().await;
}
