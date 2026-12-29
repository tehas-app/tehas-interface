//! The places at the program's door: what a visitor meets who asks for too
//! much, and that the others go on.

use std::time::{Duration, Instant};

use tehas_interface_fake_industry::Answer;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::from_proxy;
use super::sessions::{Got, ask};
use super::through_industry::{LANDING, Run, handle, open_stream};
use super::views::pages_fixture;

const FROM_YOU: &str = "Many pages are being asked for, some of them from your network. Reload this page in a few seconds.";

/// A visitor at `address` asks for `path`.
async fn from(run: &Run, address: &str, path: &str) -> Got {
    ask(run.port, LANDING, "GET", path, &from_proxy(address)).await
}

/// How often industry was asked whether `acme` may be read.
fn questions(run: &Run) -> usize {
    let calls = run.fake().requests().into_iter();
    calls
        .filter(|c| c.path.starts_with("/v1/people/reads/"))
        .count()
}

/// Industry is slow to say who may read. One address has 32 pages under way and
/// waits for more in vain; another one gets in, and the signed in notice
/// nothing. What is refused is the same for a name nobody knows.
#[tokio::test]
async fn one_visitor_does_not_hold_up_the_others() {
    let run = Run::start().await;
    let cookie = run.sign_in(LANDING).await;
    let never = Answer::never();
    for name in ["acme", "nobody"] {
        let path = format!("/v1/people/reads/{name}");
        run.fake().record("GET", &path, never.clone());
    }
    let page = "/factory/acme/usage.json";
    let one = "192.0.2.1";
    let many = futures_util::future::join_all((0..32).map(|_| from(&run, one, page)));
    let meanwhile = async {
        while questions(&run) < 32 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let began = Instant::now();
        // A person who is signed in, from the visitor's own network.
        let [address, word] = from_proxy(one);
        let with = [("cookie", cookie.as_str()), address, word];
        let got = ask(run.port, LANDING, "GET", "/usage.json", &with).await;
        assert_eq!(got.status, 200, "{}", got.body);
        assert!(began.elapsed() < Duration::from_secs(1), "it waited");
        let (known, unknown, shown, other) = tokio::join!(
            from(&run, one, page),
            from(&run, one, "/factory/nobody/usage.json"),
            from(&run, one, "/factory/acme"),
            async {
                tokio::time::sleep(Duration::from_secs(1)).await;
                let asked = from(&run, "192.0.2.2", page);
                tokio::time::timeout(Duration::from_secs(1), asked).await
            }
        );
        let waited = began.elapsed().as_secs_f32();
        assert!((2.0..5.0).contains(&waited), "it waited {waited} s");
        for got in [&known, &unknown] {
            assert_eq!(got.status, 429, "{}", got.body);
            assert_eq!(got.header("retry-after"), Some("2"));
            assert!(got.body.contains(FROM_YOU), "{}", got.body);
        }
        assert_eq!(known.body, unknown.body);
        assert_eq!(shown.status, 429);
        let html = Some("text/html; charset=utf-8");
        assert_eq!(shown.header("content-type"), html);
        assert!(shown.body.contains(FROM_YOU), "{}", shown.body);
        assert!(other.is_err(), "it has a place, and waits for industry");
        assert_eq!(questions(&run), 33, "who has no place asks nothing");
    };
    let (many, ()) = tokio::join!(many, meanwhile);
    // Nobody could say that they may read: the sign-in's answer.
    assert!(many.iter().all(|got| got.status == 401));
    run.stop().await;
}

/// A person has 24 live streams open and no more. One that ends leaves its
/// place, and another person has their own.
#[tokio::test]
async fn a_person_has_24_streams() {
    let run = Run::start().await;
    run.is_quiet();
    let cookie = run.sign_in(LANDING).await;
    let mut open = Vec::new();
    for _ in 0..24 {
        open.push(open_stream(run.port, "/live", Some(&cookie)).await);
    }
    let more = || run.get(LANDING, "/live", Some(&cookie));
    let got = tokio::time::timeout(Duration::from_secs(5), more()).await;
    let got = got.expect("one more was opened");
    assert_eq!(got.status, 429, "{}", got.body);
    run.signs_in("person-2", &handle('b'));
    let other = run.sign_in(LANDING).await;
    open_stream(run.port, "/live", Some(&other)).await;
    open.pop();
    for _ in 0..200 {
        let got = tokio::time::timeout(Duration::from_millis(100), more()).await;
        if got.is_err() {
            drop(open);
            return run.stop().await;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("no place came free");
}

/// A file of a view's site is a page of nobody's: it has a place by address, or
/// waits for one, and a plain word where the line is full too. All who ask share
/// one question. Whoever goes away while they wait leaves the line at once, and
/// people at other addresses and the signed in notice nothing.
#[tokio::test]
async fn the_files_of_a_view_have_places_too() {
    super::many_files();
    let run = Run::start().await;
    let cookie = run.sign_in(LANDING).await;
    run.fake().record("GET", "/v1/annexes", Answer::never());
    let port = run.port;
    let file = |address: &'static str| async move {
        let with = from_proxy(address);
        let path = "/plugin/room/dist/main.js";
        ask(port, "green-view.example", "GET", path, &with).await
    };
    let one = "192.0.2.1";
    let reads = || {
        let calls = run.fake().requests().into_iter();
        calls.filter(|c| c.path == "/v1/annexes").count()
    };
    let waits = async |address| {
        let soon = Duration::from_millis(500);
        tokio::time::timeout(soon, file(address)).await.is_err()
    };
    let mut many: Vec<_> = (0..432).map(|_| tokio::spawn(file(one))).collect();
    // Each is there as soon as its request is, and the question has an end only
    // after ten seconds.
    tokio::time::sleep(Duration::from_secs(3)).await;
    let began = Instant::now();
    let got = file(one).await;
    assert!(began.elapsed() < Duration::from_millis(500), "it waited");
    assert_eq!(got.status, 429, "{}", got.body);
    assert_eq!(got.header("retry-after"), Some("2"));
    assert_eq!(got.body, format!("{FROM_YOU}\n"));
    assert!(waits("192.0.2.2").await, "another address was refused");
    let page = from(&run, "192.0.2.2", "/").await;
    assert_eq!(page.status, 200, "{}", page.body);
    let page = run.get(LANDING, "/usage.json", Some(&cookie)).await;
    assert_eq!(page.status, 200, "{}", page.body);
    // Nor does the way in, also from the address whose files wait.
    let health = from(&run, one, "/health").await;
    assert_eq!((health.status, health.body.trim()), (200, "ok"));
    let way_in = from(&run, one, "/auth/signin?back=%2F").await;
    assert_eq!(way_in.status, 303, "{}", way_in.body);
    assert!(began.elapsed() < Duration::from_millis(1500), "they waited");
    // One a second at the most, and all may take a few to come.
    assert!(reads() < 6, "{}", reads());
    // One who goes makes room for one, and all of them for all.
    many.pop().expect("one").abort();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(waits(one).await, "the line is as full as it was");
    many.iter().for_each(tokio::task::JoinHandle::abort);
    tokio::time::sleep(Duration::from_millis(300)).await;
    let none = Answer::json(&serde_json::json!({"annexes": []}));
    run.fake().record("GET", "/v1/annexes", none);
    let again = futures_util::future::join_all((0..160).map(|_| file(one))).await;
    assert!(again.iter().all(|got| got.status == 404));
    run.stop().await;
}

/// `head`, asked for the file of a view for the visitor at `address`. The connection
/// stays.
async fn sent(port: u16, address: &str, head: &str) -> TcpStream {
    let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let mut lines = String::new();
    for (name, value) in from_proxy(address) {
        lines += &format!("{name}: {value}\r\n");
    }
    let host = "Host: green-view.example\r\n";
    let ask = head.replace("\r\n\r\n", &format!("\r\n{host}{lines}\r\n"));
    s.write_all(ask.as_bytes()).await.unwrap();
    s
}

/// What comes on `s` until its end, within `time`.
async fn rest(s: &mut TcpStream, time: Duration) -> Option<String> {
    let mut all = Vec::new();
    // A connection that is cut off may end with an error: what came counts.
    let end = tokio::time::timeout(time, s.read_to_end(&mut all)).await;
    end.ok().map(|_| String::from_utf8_lossy(&all).into_owned())
}

const PLAIN: &str = "GET /plugin/room/dist/main.js HTTP/1.1\r\n\r\n";

/// Whether a client has gone is seen only while its connection is read, and of a
/// request with a body it is not. So what is no plain `GET` never waits. Neither is
/// it seen of a client that sent a second request behind the first: that one keeps
/// its place in the line, of its own address and for nobody else.
#[tokio::test]
async fn only_a_plain_get_waits_for_a_file() {
    super::many_files();
    let run = Run::start().await;
    run.fake().record("GET", "/v1/annexes", Answer::never());
    let one = "192.0.2.1";
    let soon = Duration::from_millis(700);
    let mut held = Vec::new();
    for _ in 0..160 {
        held.push(sent(run.port, one, PLAIN).await);
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    let path = "/plugin/room/dist/main.js HTTP/1.1\r\n";
    for head in [
        format!("GET {path}Content-Length: 5\r\n\r\n"),
        format!("GET {path}Content-Length: 5\r\n\r\nab"),
        format!("GET {path}Content-Length: 5\r\n\r\nabcde"),
        format!("GET {path}Content-Length: 5\r\nExpect: 100-continue\r\n\r\n"),
        format!("GET {path}Transfer-Encoding: chunked\r\n\r\n"),
        format!("POST {path}Content-Length: 0\r\n\r\n"),
        format!("HEAD {path}\r\n"),
    ] {
        let mut s = sent(run.port, one, &head).await;
        let got = rest(&mut s, soon).await;
        let got = got.unwrap_or_else(|| panic!("it waits: {head}"));
        assert!(got.starts_with("HTTP/1.1 429 "), "{head}: {got}");
    }
    // With no body named, or an empty one, it waits.
    for more in ["", "Content-Length: 0\r\n", "Expect: 100-continue\r\n"] {
        let head = format!("GET {path}{more}\r\n");
        let mut s = sent(run.port, one, &head).await;
        assert_eq!(rest(&mut s, soon).await, None, "{more}");
    }
    // Clients that go with a second request behind the first.
    for _ in 0..272 {
        drop(sent(run.port, one, &format!("{PLAIN}{PLAIN}")).await);
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    let other = "192.0.2.2";
    let mut s = sent(run.port, other, PLAIN).await;
    assert_eq!(rest(&mut s, soon).await, None, "another was refused");
    let began = Instant::now();
    assert_eq!(from(&run, other, "/").await.status, 200);
    assert!(began.elapsed() < soon, "the page waited");
    run.stop().await;
}

/// At a stop who waits has the eight seconds of every request: whoever's place
/// comes in them has the file, and the rest ends without an answer.
#[tokio::test]
async fn a_stop_with_a_full_line_ends_in_its_time() {
    super::many_files();
    let none = Answer::json(&serde_json::json!({"annexes": []}));
    for (answer, all_come) in [
        (none.after(Duration::from_secs(4)), true),
        (Answer::never(), false),
    ] {
        let run = Run::start().await;
        run.fake().record("GET", "/v1/annexes", answer);
        let mut all = Vec::new();
        for _ in 0..432 {
            all.push(sent(run.port, "192.0.2.1", PLAIN).await);
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
        if all_come {
            // Those who move up ask again, and are answered at once.
            let none = Answer::json(&serde_json::json!({"annexes": []}));
            run.fake().record("GET", "/v1/annexes", none);
        }
        let began = Instant::now();
        run.stop().await;
        let took = began.elapsed().as_secs_f32();
        let most = if all_come { 1.0..8.0 } else { 7.5..9.5 };
        assert!(most.contains(&took), "it took {took} s");
        for s in &mut all {
            let got = rest(s, Duration::from_secs(1)).await.expect("it is open");
            if all_come {
                assert!(got.starts_with("HTTP/1.1 404 "), "{got}");
            } else {
                assert_eq!(got, "");
            }
        }
    }
}

/// A person has eight pages on their way, also when nobody reads them, and the
/// ninth waits in vain. Another person has their own.
#[tokio::test]
async fn a_page_that_nobody_reads_keeps_its_place() {
    let run = Run::start().await;
    let mut status = pages_fixture("status.json");
    let factories = status["pools"][0]["factories"].as_array_mut();
    let factories = factories.expect("factories");
    let one = factories[0].clone();
    factories.resize(8000, one);
    run.fake()
        .record("GET", "/v1/status", Answer::json(&status));
    let cookie = run.sign_in(LANDING).await;
    let mut open = Vec::new();
    for _ in 0..8 {
        open.push(open_stream(run.port, "/", Some(&cookie)).await);
    }
    let got = run.get(LANDING, "/", Some(&cookie)).await;
    assert_eq!(got.status, 429, "{}", got.body);
    assert!(got.body.contains("some of them by you"), "{}", got.body);
    // The code for an annex's frame is asked of industry like a page.
    let challenge = "a".repeat(43);
    let frame = format!("/auth/frame?origin=http://annex.example&challenge={challenge}");
    assert_eq!(run.get(LANDING, &frame, Some(&cookie)).await.status, 429);
    assert!(run.asked("/v1/people/frame").is_empty());
    // A press has no page's place and waits for none.
    let origin = format!("http://{LANDING}");
    let with = [("cookie", cookie.as_str()), ("origin", origin.as_str())];
    let began = Instant::now();
    let press = ask(run.port, LANDING, "POST", "/", &with).await;
    assert_ne!(press.status, 429, "{}", press.body);
    assert!(began.elapsed() < Duration::from_secs(1), "it waited");
    run.signs_in("person-2", &handle('b'));
    let other = run.sign_in(LANDING).await;
    assert_eq!(run.get(LANDING, "/room", Some(&other)).await.status, 200);
    drop(open);
    let got = run.get(LANDING, "/", Some(&cookie)).await;
    assert_eq!(got.status, 200);
    assert!(got.body.len() > 2 << 20, "{}", got.body.len());
    run.stop().await;
}

/// After an answer to a visitor the connection ends, whatever they asked for.
/// Somebody signed in goes on with theirs.
#[tokio::test]
async fn only_the_signed_in_keep_their_connection() {
    let run = Run::start().await;
    let cookie = run.sign_in(LANDING).await;
    let ends = async |method: &str, path: &str, cookie: Option<&str>| {
        let mut s = TcpStream::connect(("127.0.0.1", run.port)).await.unwrap();
        let cookie = cookie.map_or(String::new(), |c| format!("Cookie: {c}\r\n"));
        let ask = format!("{method} {path} HTTP/1.1\r\nHost: {LANDING}\r\n{cookie}\r\n");
        s.write_all(ask.as_bytes()).await.unwrap();
        let mut all = Vec::new();
        let end = tokio::time::timeout(Duration::from_millis(500), s.read_to_end(&mut all));
        let ends = end.await.is_ok();
        assert!(all.starts_with(b"HTTP/1.1 "), "{method} {path}");
        ends
    };
    let old = Some("industry_session=not-a-session");
    for (method, path) in [
        ("GET", "/"),
        ("GET", "/favicon.svg"),
        ("GET", "/health"),
        ("GET", "/annex/green/api"),
        ("POST", "/host/x"),
    ] {
        assert!(ends(method, path, None).await, "{method} {path}");
        assert!(ends(method, path, old).await, "{method} {path}");
    }
    for path in ["/room", "/favicon.svg"] {
        assert!(!ends("GET", path, Some(&cookie)).await, "{path}");
    }
    run.stop().await;
}
