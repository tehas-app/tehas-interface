//! What holds for the streams of the chat and of a ticket alike.

use std::time::Duration;

use serde_json::json;
use tehas_interface_fake_industry::{Answer, Frame};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::{Instant, sleep, timeout, timeout_at};

use super::through_industry::{CHAT, LANDING, Run, handle};
use super::{from_proxy, plans};

/// The chat's stream of a factory, or that of a ticket of it.
type Which = (&'static str, Option<u32>);

/// A person on the chat's site, and the factories acme and beta.
async fn start() -> (Run, String) {
    let (run, landing) = plans::start().await;
    let chat = run.session_on(CHAT, &landing).await;
    (run, chat)
}

/// The stream's address here, and industry's.
fn at((f, ticket): Which) -> (String, String) {
    ticket.map_or_else(
        || {
            let here = format!("/api/{f}/events?viewer=w1&tail=9");
            (here, format!("/v1/f/{f}/events"))
        },
        |n| {
            let rest = format!("{f}/ticket/{n}/events");
            (format!("/api/{rest}"), format!("/v1/f/{rest}"))
        },
    )
}

fn word(word: &str) -> Answer {
    Answer::sse(&[Frame::Event {
        id: Some("1".to_owned()),
        event: Some("line".to_owned()),
        data: format!("\"{word}\""),
    }])
}

async fn open(run: &Run, path: &str, cookie: &str) -> TcpStream {
    let mut s = TcpStream::connect(("127.0.0.1", run.port)).await.unwrap();
    let ask = format!("GET {path} HTTP/1.1\r\nHost: {CHAT}\r\nCookie: {cookie}\r\n\r\n");
    s.write_all(ask.as_bytes()).await.unwrap();
    s
}

/// What comes in `wait`, or until the end.
async fn some(s: &mut TcpStream, wait: Duration) -> String {
    let (mut all, mut piece) = (Vec::new(), vec![0; 1 << 16]);
    let end = Instant::now() + wait;
    while let Ok(Ok(n @ 1..)) = timeout_at(end, s.read(&mut piece)).await {
        all.extend_from_slice(&piece[..n]);
    }
    String::from_utf8_lossy(&all).into_owned()
}

/// Six streams of one person at once. Each has its own events alone, and with
/// the right to one factory its three end, and no other.
#[tokio::test]
async fn no_stream_has_another_ones_events() {
    let (run, cookie) = start().await;
    let all: [Which; 6] = [
        ("acme", None),
        ("beta", None),
        ("acme", Some(7)),
        ("acme", Some(8)),
        ("beta", Some(7)),
        ("beta", Some(8)),
    ];
    let name = |(f, n): Which| format!("of-{f}-{}", n.unwrap_or(0));
    for which in all {
        let talks = word(&name(which)).again(Duration::from_millis(20));
        run.fake().record("GET", &at(which).1, talks);
    }
    let mut streams = Vec::new();
    for which in all {
        streams.push(open(&run, &at(which).0, &cookie).await);
    }
    for (which, s) in all.into_iter().zip(&mut streams) {
        let got = some(s, Duration::from_millis(300)).await;
        for other in all {
            assert_eq!(got.contains(&name(other)), other == which, "{which:?}");
        }
    }
    let no = Answer::json(&json!({"reads": "no"}));
    run.fake().record("GET", "/v1/people/reads/acme", no);
    let until = Instant::now() + Duration::from_secs(12);
    while run.fake().streams() > 3 && Instant::now() < until {
        for s in &mut streams {
            some(s, Duration::from_millis(10)).await;
        }
    }
    // One look more, for the three that stay.
    sleep(Duration::from_secs(6)).await;
    assert_eq!(run.fake().streams(), 3);
    for ((f, ticket), s) in all.into_iter().zip(&mut streams) {
        some(s, Duration::from_millis(50)).await;
        let more = some(s, Duration::from_millis(200)).await;
        assert_eq!(!more.is_empty(), f == "beta", "{f} {ticket:?}");
    }
    drop(streams);
    run.stop().await;
}

/// Of a browser that reads nothing the program holds no more than an event or
/// two beside what the connection takes: the rest stays with industry.
#[tokio::test]
async fn one_event_waits_for_a_slow_browser() {
    const EVENT: usize = 7 << 20;
    for which in [("acme", None), ("acme", Some(7))] {
        let (run, cookie) = start().await;
        let (here, there) = at(which);
        let talks = word(&"x".repeat(EVENT)).again(Duration::from_millis(1));
        run.fake().record("GET", &there, talks);
        let mut s = open(&run, &here, &cookie).await;
        sleep(Duration::from_secs(3)).await;
        run.sign_out(CHAT, &cookie).await;
        let until = Instant::now() + Duration::from_secs(8);
        while run.fake().streams() > 0 && Instant::now() < until {
            sleep(Duration::from_millis(20)).await;
        }
        assert_eq!(run.fake().streams(), 0, "{which:?}");
        let (mut held, mut piece) = (0, vec![0; 1 << 20]);
        let read = async {
            while let Ok(n @ 1..) = s.read(&mut piece).await {
                held += n;
                if piece[..n].ends_with(b"0\r\n\r\n") {
                    break;
                }
            }
        };
        assert!(timeout(Duration::from_secs(20), read).await.is_ok());
        assert!(held < 4 * EVENT, "{which:?}: {} MiB", held >> 20);
        run.stop().await;
    }
}

/// The streams of one person for one factory ask together whether it may be read,
/// once at each look.
#[tokio::test]
async fn the_streams_of_a_person_share_their_looks() {
    const READS: &str = "/v1/people/reads/acme";
    let (run, cookie) = start().await;
    let mut streams = Vec::new();
    for n in 0..8 {
        let which = ("acme", (n > 3).then_some(n));
        let quiet = word("one").left_open();
        run.fake().record("GET", &at(which).1, quiet);
        streams.push(open(&run, &at(which).0, &cookie).await);
    }
    for s in &mut streams {
        some(s, Duration::from_millis(100)).await;
    }
    assert_eq!(run.fake().streams(), 8);
    let asked = || {
        let calls = run.fake().requests().into_iter();
        calls.filter(|call| call.path == READS).count()
    };
    let before = asked();
    sleep(Duration::from_secs(11)).await;
    // Two or three looks in eleven seconds.
    let looks = asked() - before;
    assert!((2..=3).contains(&looks), "{looks}");
    drop(streams);
    run.stop().await;
}

/// The live streams there are: of all factories, of one, of a chat and of a ticket.
/// Visitors have the second alone, of a public factory.
const LANDINGS: (&str, &str) = (LANDING, "/live");
const FACTORYS: (&str, &str) = (LANDING, "/factory/acme/live");
const CHATS: (&str, &str) = (CHAT, "/api/acme/events?viewer=w1&tail=9");
const TICKETS: (&str, &str) = (CHAT, "/api/acme/ticket/7/events");

/// Asks for a stream with the lines `with` of its head, and gives what the program
/// says first: all of it, but for a stream that is open.
async fn ask(run: &Run, (host, path): (&str, &str), with: &[(&str, &str)]) -> (TcpStream, String) {
    let mut s = TcpStream::connect(("127.0.0.1", run.port)).await.unwrap();
    let with: String = with.iter().map(|(n, v)| format!("{n}: {v}\r\n")).collect();
    let ask = format!("GET {path} HTTP/1.1\r\nHost: {host}\r\n{with}\r\n");
    s.write_all(ask.as_bytes()).await.unwrap();
    let mut head = vec![0; 4096];
    let n = timeout(Duration::from_secs(5), s.read(&mut head)).await;
    let n = n.expect("no answer").unwrap();
    let mut said = String::from_utf8_lossy(&head[..n]).into_owned();
    if !said.starts_with("HTTP/1.1 200") {
        said += &some(&mut s, Duration::from_millis(100)).await;
    }
    (s, said)
}

/// Every stream of industry's is open, and says one word at the most.
fn all_are_quiet(run: &Run) {
    run.is_quiet();
    for which in [("acme", None), ("acme", Some(7))] {
        run.fake()
            .record("GET", &at(which).1, word("one").left_open());
    }
}

/// Visitors have all the streams they can. Whoever is signed in opens one of each
/// kind nevertheless, up to their share, and that leaves the others theirs.
#[tokio::test]
async fn neither_visitors_nor_one_person_take_the_streams_of_the_others() {
    super::many_files();
    let (run, landing) = plans::start().await;
    let chat = run.session_on(CHAT, &landing).await;
    all_are_quiet(&run);
    run.signs_in("person-2", &handle('b'));
    let other = run.sign_in(LANDING).await;
    let mut open = Vec::new();
    for n in 0..64 {
        let address = format!("192.0.2.{n}");
        let (s, said) = ask(&run, FACTORYS, &from_proxy(&address)).await;
        assert!(said.starts_with("HTTP/1.1 200"), "{n}: {said}");
        open.push(s);
    }
    let (_, said) = ask(&run, FACTORYS, &from_proxy("192.0.2.99")).await;
    assert!(said.starts_with("HTTP/1.1 503"), "{said}");
    assert!(
        said.contains("Who signs in has places of their own."),
        "{said}"
    );
    let of_one = [
        (LANDINGS, &landing),
        (FACTORYS, &landing),
        (CHATS, &chat),
        (TICKETS, &chat),
    ];
    for n in 0..24 {
        let (of, cookie) = of_one[n % 4];
        let (s, said) = ask(&run, of, &[("Cookie", cookie)]).await;
        assert!(said.starts_with("HTTP/1.1 200"), "{n} {of:?}: {said}");
        open.push(s);
    }
    for (of, cookie) in of_one {
        let (_, said) = ask(&run, of, &[("Cookie", cookie)]).await;
        assert!(said.starts_with("HTTP/1.1 429"), "{of:?}: {said}");
    }
    let (s, said) = ask(&run, LANDINGS, &[("Cookie", &other)]).await;
    assert!(said.starts_with("HTTP/1.1 200"), "{said}");
    drop((open, s));
    run.stop().await;
}

/// A visitor's stream ends after 15 minutes or so, with a word that nothing is
/// wrong, and can be asked for again. A person's stays open.
#[tokio::test]
async fn a_visitors_stream_ends_after_a_while_and_a_persons_does_not() {
    let (run, landing) = plans::start().await;
    let chat = run.session_on(CHAT, &landing).await;
    all_are_quiet(&run);
    let (mut visitor, said) = ask(&run, FACTORYS, &from_proxy("192.0.2.1")).await;
    assert!(said.starts_with("HTTP/1.1 200"), "{said}");
    let mut persons = Vec::new();
    for (of, cookie) in [(FACTORYS, &landing), (CHATS, &chat), (TICKETS, &chat)] {
        let (s, said) = ask(&run, of, &[("Cookie", cookie)]).await;
        assert!(said.starts_with("HTTP/1.1 200"), "{of:?}: {said}");
        persons.push((of, s));
    }
    let later = async |minutes: u64| {
        tokio::time::pause();
        tokio::time::advance(Duration::from_secs(minutes * 60)).await;
        tokio::time::resume();
    };
    later(11).await;
    let first = std::iter::once((FACTORYS, &mut visitor));
    for (of, s) in first.chain(persons.iter_mut().map(|(of, s)| (*of, s))) {
        let got = some(s, Duration::from_millis(300)).await;
        assert!(!got.contains("\r\n0\r\n\r\n"), "{of:?} ended: {got}");
    }
    later(8).await;
    let got = some(&mut visitor, Duration::from_millis(500)).await;
    let end = "event: again\ndata: {}\n\n\r\n0\r\n\r\n";
    assert!(got.ends_with(end), "{got}");
    let (_, said) = ask(&run, FACTORYS, &from_proxy("192.0.2.1")).await;
    assert!(said.starts_with("HTTP/1.1 200"), "{said}");
    for (of, s) in &mut persons {
        let got = some(s, Duration::from_millis(300)).await;
        assert!(!got.contains("\r\n0\r\n\r\n"), "{of:?} ended: {got}");
    }
    drop((visitor, persons));
    run.stop().await;
}
