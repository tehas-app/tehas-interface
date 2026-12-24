//! The places at the program's door: what a visitor meets who asks for too
//! much, and that the others go on.

use std::time::{Duration, Instant};

use tehas_interface_fake_industry::Answer;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::sessions::{Got, ask};
use super::through_industry::{LANDING, Run, handle, open_stream};
use super::views::pages_fixture;

const FROM_YOU: &str = "Many pages are being asked for, some of them from your network. Reload this page in a few seconds.";

/// A visitor at `address` asks for `path`.
async fn from(run: &Run, address: &str, path: &str) -> Got {
    let with = [("x-forwarded-for", address)];
    ask(run.port, LANDING, "GET", path, &with).await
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
        let with = [("cookie", cookie.as_str()), ("x-forwarded-for", one)];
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

/// A login has 24 live streams open and no more. One that ends leaves its
/// place, and another login has its own.
#[tokio::test]
async fn a_login_has_24_streams() {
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

/// A file of a view's site is a page of nobody's: it has a place by address,
/// and a plain word where there is none. All who ask share one question.
#[tokio::test]
async fn the_files_of_a_view_have_places_too() {
    super::many_files();
    let run = Run::start().await;
    run.fake().record("GET", "/v1/annexes", Answer::never());
    let file = async |address: &str| {
        let with = [("x-forwarded-for", address)];
        let path = "/plugin/room/dist/main.js";
        ask(run.port, "green-view.example", "GET", path, &with).await
    };
    let reads = || {
        let calls = run.fake().requests().into_iter();
        calls.filter(|c| c.path == "/v1/annexes").count()
    };
    let many = futures_util::future::join_all((0..160).map(|_| file("192.0.2.1")));
    let meanwhile = async {
        // Each place is taken as soon as its request is there, and the question
        // has an end only after ten seconds.
        tokio::time::sleep(Duration::from_secs(4)).await;
        let got = file("192.0.2.1").await;
        assert_eq!(got.status, 429, "{}", got.body);
        assert_eq!(got.header("retry-after"), Some("2"));
        assert_eq!(got.body, format!("{FROM_YOU}\n"));
        // One a second at the most, and all may take a few to come.
        assert!(reads() < 5, "{}", reads());
    };
    let (many, ()) = tokio::join!(many, meanwhile);
    assert!(many.iter().all(|got| got.status == 404));
    run.stop().await;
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
