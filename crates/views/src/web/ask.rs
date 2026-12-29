//! The ask of the view-list poll ([`super::view_lists`]): the door guard,
//! the `Host` header, the body cap, the timeout and the by-kind fault log.
//! It only asks, says how the ask itself went, and logs a fault by its kind
//! once. Industry's bridge-fragment poll asks the same way with a key; that
//! one stays there, and no key is sent from here.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Duration;

use axum::http::{Request, StatusCode, header};
use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::Connect;

use super::lock;

/// The client the poll asks with, over industry's own connector: plain HTTP
/// to the door, which speaks it, while the `Host` names the annex's site.
pub type Asker<C> = Client<C, Full<Bytes>>;

/// How an ask itself went, before any poll reads the body. Every way the
/// ask fails carries its kind here; what a body means is the poll's.
#[derive(Debug)]
pub(crate) enum Raw {
    /// The door answered 200 with a body the cap held.
    Ok(Bytes),
    /// The door answered 404: it serves nothing at this path.
    NotFound,
    /// Any other status, as the poll words its kind.
    Status(u16),
    /// Told no door: nothing was asked, so no key went where it was not
    /// meant to.
    NoDoor,
    /// The request itself could not be made.
    CannotAsk,
    /// The ask did not answer within the timeout.
    Timeout,
    /// The transport refused the ask.
    Refused,
    /// A 200 answer's body went over the cap: no reader could hold it.
    /// An answer of another status says its kind before its body is
    /// read, so this is never an error page that happens to be large
    /// (tehas-app/tehas-industry#2866).
    TooLarge,
    /// The body broke mid-read.
    BrokenBody,
}

/// Asks the bridge's `door` for `path` under the `Host` `authority`, the
/// site Caddy serves there, for each registered annex (#2262). The door is
/// always the bridge's own, whichever annex is named: an annex's registered
/// url gives only the `Host`. No key is sent.
pub(crate) async fn ask_door<C: Connect + Clone + Send + Sync + 'static>(
    client: &Asker<C>,
    door: Option<std::net::SocketAddr>,
    authority: &str,
    path: &str,
    body_max: usize,
    timeout: Duration,
) -> Raw {
    // Told no door, nothing is asked.
    let Some(door) = door else {
        return Raw::NoDoor;
    };
    let builder = Request::get(format!("http://{door}{path}")).header(header::HOST, authority);
    let Ok(req) = builder.body(Full::new(Bytes::new())) else {
        return Raw::CannotAsk;
    };
    let answer = async {
        let Ok(resp) = client.request(req).await else {
            return Err(Raw::Refused);
        };
        let status = resp.status();
        // The status is judged before the body: an answer of another
        // status says its kind whatever its body holds, so a proxy error
        // page over the cap keeps the ask a status and the poll its list
        // (tehas-app/tehas-industry#2866). The cap then bounds only what a reader would hold.
        if status != StatusCode::OK {
            return Err(if status == StatusCode::NOT_FOUND {
                Raw::NotFound
            } else {
                Raw::Status(status.as_u16())
            });
        }
        match Limited::new(resp.into_body(), body_max).collect().await {
            Ok(body) => Ok(body.to_bytes()),
            Err(e) if e.is::<http_body_util::LengthLimitError>() => Err(Raw::TooLarge),
            Err(_) => Err(Raw::BrokenBody),
        }
    };
    match tokio::time::timeout(timeout, answer).await {
        Err(_) => Raw::Timeout,
        Ok(Err(raw)) => raw,
        Ok(Ok(body)) => Raw::Ok(body),
    }
}

/// Logs a failed ask by its kind only, and only when the kind changes, so
/// a poll that stays broken says so once and not every round; the ending
/// of a fault is said once too. `said` words the line for a subject and a
/// kind, `recovered` the line that the subject reads again. Each subject
/// owns one kept kind.
pub(crate) fn fault_said(
    faults: &Mutex<BTreeMap<String, String>>,
    subject: &str,
    fault: Option<String>,
    said: impl Fn(&str, &str) -> String,
    recovered: impl Fn(&str) -> String,
) {
    let mut faults = lock(faults);
    match fault {
        Some(kind) if faults.get(subject) != Some(&kind) => {
            eprintln!("{}", said(subject, &kind));
            faults.insert(subject.to_owned(), kind);
        }
        Some(_) => {}
        None => {
            if faults.remove(subject).is_some() {
                eprintln!("{}", recovered(subject));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings;
    use crate::testing::asker;
    use std::sync::Arc;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    /// What the fake door answers, and what the last ask brought it.
    #[derive(Clone)]
    struct Says {
        status: u16,
        body: Vec<u8>,
        delay: Duration,
        /// Answer with a body that breaks mid-read: the head promises
        /// more than is written, then the connection closes.
        broken: bool,
        asked: Arc<Mutex<String>>,
    }

    impl Says {
        fn to(status: u16, body: &str) -> Self {
            Says {
                status,
                body: body.as_bytes().to_vec(),
                delay: Duration::ZERO,
                broken: false,
                asked: Arc::new(Mutex::new(String::new())),
            }
        }
    }

    /// A door at the returned address, answering every ask with what
    /// `says` holds and keeping the request head of the last one.
    async fn fake_door(says: Says) -> std::net::SocketAddr {
        let says = Arc::new(Mutex::new(says));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let door = listener.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let says = Arc::clone(&says);
                tokio::spawn(async move {
                    let says = says.lock().unwrap().clone();
                    let mut head = Vec::new();
                    let mut byte = [0u8; 1];
                    while !head.ends_with(b"\r\n\r\n") {
                        if stream.read(&mut byte).await.unwrap_or(0) == 0 {
                            break;
                        }
                        head.push(byte[0]);
                    }
                    *says.asked.lock().unwrap() = String::from_utf8_lossy(&head).to_string();
                    tokio::time::sleep(says.delay).await;
                    let promised = says.body.len() + if says.broken { 50 } else { 0 };
                    let answer = format!(
                        "HTTP/1.1 {} X\r\nContent-Length: {promised}\r\nConnection: close\r\n\r\n",
                        says.status,
                    );
                    let _ = stream.write_all(answer.as_bytes()).await;
                    let _ = stream.write_all(&says.body).await;
                });
            }
        });
        door
    }

    /// The `Host` these tests ask under.
    const HOST: &str = "obeya.example.org";

    async fn ask(says: Says, path: &str) -> (Raw, String) {
        let asked = Arc::clone(&says.asked);
        let door = fake_door(says).await;
        let raw = ask_door(
            &asker(),
            Some(door),
            HOST,
            path,
            4096,
            Duration::from_secs(2),
        )
        .await;
        let head = asked.lock().unwrap().clone();
        (raw, head)
    }

    #[tokio::test]
    async fn told_no_door_nothing_is_asked() {
        assert!(matches!(
            ask_door(
                &asker(),
                None,
                HOST,
                "/bridge/x.json",
                4096,
                Duration::from_secs(1)
            )
            .await,
            Raw::NoDoor
        ));
    }

    #[tokio::test]
    async fn a_read_answer_comes_whole() {
        let (raw, head) = ask(Says::to(200, "hello"), "/bridge/one.json").await;
        match raw {
            Raw::Ok(body) => assert_eq!(body, Bytes::from_static(b"hello")),
            other => panic!("a good answer reads, not {other:?}"),
        }
        let head = head.to_lowercase();
        assert!(head.starts_with("get /bridge/one.json"), "{head}");
        assert!(head.contains("host: obeya.example.org"), "{head}");
    }

    #[tokio::test]
    async fn a_public_ask_keeps_the_key_home() {
        let (raw, head) = ask(Says::to(200, "list"), "/view-list").await;
        assert!(matches!(raw, Raw::Ok(_)));
        let head = head.to_lowercase();
        assert!(head.contains("host: obeya.example.org"), "{head}");
        // Every header it sends: no key, whatever its name.
        let names: Vec<&str> = head
            .lines()
            .skip(1)
            .filter_map(|l| l.split_once(':'))
            .map(|(name, _)| name)
            .collect();
        assert_eq!(names, ["host"], "{head}");
    }

    #[tokio::test]
    async fn a_missing_answer_is_not_served() {
        let (raw, _) = ask(Says::to(404, ""), "/view-list").await;
        assert!(matches!(raw, Raw::NotFound));
    }

    #[tokio::test]
    async fn another_status_carries_its_number() {
        let (raw, _) = ask(Says::to(503, "later"), "/view-list").await;
        assert!(matches!(raw, Raw::Status(503)));
    }

    #[tokio::test]
    async fn a_body_over_the_cap_is_too_large() {
        let door = fake_door(Says::to(200, &"x".repeat(100))).await;
        let raw = ask_door(
            &asker(),
            Some(door),
            HOST,
            "/view-list",
            10,
            Duration::from_secs(2),
        )
        .await;
        assert!(matches!(raw, Raw::TooLarge));
    }

    /// The cap never swallows an error status: a proxy error page over
    /// the cap says its kind, as the same status with a small body does
    /// (tehas-app/tehas-industry#2866).
    #[tokio::test]
    async fn an_error_status_under_a_body_over_the_cap_says_its_kind() {
        let door = fake_door(Says::to(502, &"x".repeat(100))).await;
        let raw = ask_door(
            &asker(),
            Some(door),
            HOST,
            "/view-list",
            10,
            Duration::from_secs(2),
        )
        .await;
        assert!(matches!(raw, Raw::Status(502)), "{raw:?}");
    }

    #[tokio::test]
    async fn a_not_found_under_a_body_over_the_cap_is_not_served() {
        let door = fake_door(Says::to(404, &"x".repeat(100))).await;
        let raw = ask_door(
            &asker(),
            Some(door),
            HOST,
            "/view-list",
            10,
            Duration::from_secs(2),
        )
        .await;
        assert!(matches!(raw, Raw::NotFound), "{raw:?}");
    }

    #[tokio::test]
    async fn a_body_broken_mid_read_is_broken() {
        let says = Says {
            broken: true,
            ..Says::to(200, "only some of it")
        };
        let (raw, _) = ask(says, "/view-list").await;
        assert!(matches!(raw, Raw::BrokenBody));
    }

    #[tokio::test]
    async fn a_door_that_is_not_there_refused() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let door = listener.local_addr().unwrap();
        drop(listener);
        let raw = ask_door(
            &asker(),
            Some(door),
            HOST,
            "/view-list",
            4096,
            Duration::from_secs(2),
        )
        .await;
        assert!(matches!(raw, Raw::Refused));
    }

    #[tokio::test]
    async fn a_slow_door_times_out() {
        let says = Says {
            delay: Duration::from_millis(500),
            ..Says::to(200, "late")
        };
        let door = fake_door(says).await;
        let raw = ask_door(
            &asker(),
            Some(door),
            HOST,
            "/view-list",
            4096,
            Duration::from_millis(50),
        )
        .await;
        assert!(matches!(raw, Raw::Timeout));
    }

    #[test]
    fn a_kind_is_said_once_and_its_ending_once() {
        let faults: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());
        let said = |s: &str, k: &str| format!("{s}: {k}");
        let back = |s: &str| format!("{s} is read again");
        fault_said(
            &faults,
            settings::view::annex::NAME,
            Some("timeout".to_owned()),
            said,
            back,
        );
        assert_eq!(
            lock(&faults)
                .get(settings::view::annex::NAME)
                .map(String::as_str),
            Some("timeout")
        );
        // The same kind again changes nothing; a new kind replaces it.
        fault_said(
            &faults,
            settings::view::annex::NAME,
            Some("timeout".to_owned()),
            said,
            back,
        );
        assert_eq!(lock(&faults).len(), 1);
        fault_said(
            &faults,
            settings::view::annex::NAME,
            Some("refused".to_owned()),
            said,
            back,
        );
        assert_eq!(
            lock(&faults)
                .get(settings::view::annex::NAME)
                .map(String::as_str),
            Some("refused")
        );
        // The ending empties it, and an ending with nothing to end does
        // not keep an entry.
        fault_said(&faults, settings::view::annex::NAME, None, said, back);
        assert!(lock(&faults).is_empty());
        fault_said(&faults, settings::view::annex::NAME, None, said, back);
        assert!(lock(&faults).is_empty());
    }
}
