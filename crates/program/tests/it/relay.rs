//! The relay of a framed annex view (tehas-app/tehas-interface#141), over a
//! fake industry with two annexes: who gets by, what goes to industry, each
//! answer that comes back, and the page's own script against the route.

#[path = "../../../pages/tests/it/support/node.rs"]
mod node;

use std::ffi::OsStr;
use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};
use tehas_interface_fake_industry::{ANNEXES, Answer, Seen};
use tehas_interface_inside::OTHER_PERSON_HEADER;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::sessions::{Got, ask, ask_with, hold_refusal};
use super::through_industry::{CHAT, HOST, LANDING, Run, ends, handle, signed_out};

const JSON: &str = "application/json";
const EVENTS: &str = "text/event-stream";
const NOTHING: &str = "There is nothing here by that name.";
const SIGN_IN: &str = "sign in first";
const NO_PATH: &str = "not a path the relay sends";

/// The program with two factories and industry's two annexes, on for `acme`,
/// and `person-1` signed in.
pub(super) async fn started() -> (Run, String) {
    let run = Run::with(&["acme", "beta"]).await;
    run.fake().record_annexes("acme");
    let yes = Answer::json(&json!({"reads": "yes"}));
    run.fake().record("GET", "/v1/people/reads/beta", yes);
    run.signs_in("person-1", &handle('a'));
    let cookie = run.sign_in(LANDING).await;
    (run, cookie)
}

/// The headers of the page's own call, for a view opened for `acme`. The page is
/// person-1's.
pub(super) fn own(cookie: &str) -> Vec<(&str, &str)> {
    vec![
        ("cookie", cookie),
        ("x-industry-login", "person-1"),
        ("x-industry-relay", "call"),
        ("x-industry-factory", "acme"),
        ("sec-fetch-site", "same-origin"),
        ("sec-fetch-mode", "cors"),
    ]
}

/// [`own`] without `name`, and with `more`.
fn but<'a>(cookie: &'a str, name: &str, more: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
    let mut with = own(cookie);
    with.retain(|(n, _)| *n != name);
    with.extend(more);
    with
}

async fn get(run: &Run, path: &str, with: &[(&str, &str)]) -> Got {
    ask(run.port, LANDING, "GET", path, with).await
}

/// A connection with the head of a write of `method`, and `body` for the start
/// of one of `len` bytes.
async fn begin(run: &Run, cookie: &str, method: &str, body: &str, len: usize) -> TcpStream {
    let len = len.to_string();
    begin_with(run, cookie, method, body, ("content-length", &len)).await
}

/// [`begin`] with the header `length`, which may name none.
async fn begin_with(
    run: &Run,
    cookie: &str,
    method: &str,
    body: &str,
    length: (&str, &str),
) -> TcpStream {
    let mut s = TcpStream::connect(("127.0.0.1", run.port)).await.unwrap();
    let mut head = format!("POST /relay/green/x HTTP/1.1\r\nHost: {LANDING}\r\n");
    let more = [("x-industry-method", method), length];
    for (name, value) in but(cookie, "", &more) {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str("connection: close\r\n\r\n");
    s.write_all(head.as_bytes()).await.unwrap();
    s.write_all(body.as_bytes()).await.unwrap();
    s
}

async fn rest(mut s: TcpStream) -> String {
    let mut all = Vec::new();
    // A refusal can come before the whole body is read, and the connection
    // breaks after it.
    let _ = s.read_to_end(&mut all).await;
    String::from_utf8_lossy(&all).into_owned()
}

async fn write(run: &Run, cookie: &str, method: &str, body: &str) -> String {
    rest(begin(run, cookie, method, body, body.len()).await).await
}

/// The calls that went on to an annex.
fn relayed(run: &Run) -> Vec<Seen> {
    let mut seen = run.fake().requests();
    seen.retain(|call| call.path.starts_with("/v1/relay/"));
    seen
}

/// Holds `got` to one answer of the relay's own.
fn said(got: &Got, word: &str, status: u16, why: &str) {
    hold_refusal(got, status, why);
    assert_eq!(got.header("x-industry-relay"), Some(word), "{got:?}");
    kept_apart(got);
}

/// Every answer of the relay is kept by no cache, read as no other type and run
/// as no page, and has no header but the ones named here.
fn kept_apart(got: &Got) {
    assert_eq!(got.header("cache-control"), Some("no-store"));
    assert_eq!(got.header("x-content-type-options"), Some("nosniff"));
    let policy = got.header("content-security-policy");
    assert_eq!(policy, Some("default-src 'none'; sandbox"));
    let known = [
        "cache-control",
        "x-content-type-options",
        "content-security-policy",
        "content-type",
        "content-length",
        "transfer-encoding",
        "connection",
        "date",
        "x-industry-relay",
        OTHER_PERSON_HEADER,
    ];
    // For somebody else's page alone, whose sentence says who is signed in.
    let others = got.body.contains("You are signed in ").then_some("true");
    assert_eq!(got.header(OTHER_PERSON_HEADER), others, "{got:?}");
    for (i, (name, _)) in got.headers.iter().enumerate() {
        assert!(known.contains(&name.as_str()), "{name}: {got:?}");
        let again = got.headers[..i].iter().any(|(n, _)| n == name);
        assert!(!again, "{name} twice: {got:?}");
    }
}

#[tokio::test]
async fn a_call_goes_to_its_own_annex_for_the_person_signed_in() {
    let (run, cookie) = started().await;
    for annex in ANNEXES {
        let with = [("x-industry-framed", "1.1.0"), ("accept", JSON)];
        // What a browser sends beside, and what a page could add.
        let with = [&with[..], &[("x-industry-person", "forged"), ("x-a", "b")]].concat();
        let path = format!("/relay/{annex}/f/a%20b/board/?q=a%2Fb");
        let got = get(&run, &path, &but(&cookie, "", &with)).await;
        assert_eq!(got.status, 200, "{got:?}");
        assert_eq!(got.body, format!("{{\"of\":\"{annex}\"}}"));
        assert_eq!(got.header("content-type"), Some(JSON));
        assert_eq!(got.header("x-industry-relay"), None);
        kept_apart(&got);
        let call = relayed(&run).pop().expect("a call");
        assert_eq!(call.path, format!("/v1/relay/{annex}/f/a%20b/board/"));
        assert_eq!(call.query.as_deref(), Some("q=a%2Fb"));
        assert_eq!(call.header("x-industry-person"), Some(&*handle('a')));
        assert_eq!(call.header("x-industry-factory"), Some("acme"));
        assert_eq!(call.header("x-industry-framed"), Some("1.1.0"));
        for name in ["cookie", "x-a", "x-industry-relay", "sec-fetch-site"] {
            assert_eq!(call.header(name), None, "{name}");
        }
    }
    for method in ["POST", "PUT", "PATCH", "DELETE"] {
        for body in ["{\"a\": 1}", ""] {
            let got = write(&run, &cookie, method, body).await;
            assert!(got.starts_with("HTTP/1.1 200 "), "{got}");
            let call = relayed(&run).pop().expect("a call");
            assert_eq!(
                (call.method.as_str(), &call.body[..]),
                (method, body.as_bytes())
            );
            let kind = (!body.is_empty()).then_some(JSON);
            assert_eq!(call.header("content-type"), kind);
        }
    }
    run.stop().await;
}

/// `proxy-status` is the word of industry's proxy about an answer of its own, so
/// no answer of the relay has it: an annex's, its stream, or industry's word.
#[tokio::test]
async fn no_answer_of_the_relay_has_proxy_status() {
    let (run, cookie) = started().await;
    let of = |answer: Answer| {
        let marked = answer.header("proxy-status", "industry; error=http_request_denied");
        let marked = marked.header("Proxy-Status", "another");
        run.fake().record("GET", "/v1/relay/green/live", marked);
    };
    for (answer, status) in [
        (Answer::of_annex(200, JSON, "{}"), 200),
        (Answer::of_annex(403, JSON, "{}"), 403),
        (Answer::relay_word("refused", 404), 404),
        (Answer::relay_word("down", 503), 503),
    ] {
        of(answer);
        let got = get(&run, "/relay/green/live", &own(&cookie)).await;
        assert_eq!(got.status, status, "{got:?}");
        assert_eq!(got.header("proxy-status"), None, "{got:?}");
        kept_apart(&got);
    }
    of(Answer::of_annex(200, EVENTS, "data: 1\n\n").left_open());
    let (s, head) = stream(&run, &cookie, Some("acme")).await;
    assert!(head.starts_with("HTTP/1.1 200 "), "{head}");
    assert!(
        !head.to_ascii_lowercase().contains("proxy-status"),
        "{head}"
    );
    drop(s);
    run.stop().await;
}

/// The page's own calls alone, each refusal by its word and status, and none of
/// them reaches an annex.
#[tokio::test]
async fn what_is_no_call_of_the_pages_goes_nowhere() {
    let (run, cookie) = started().await;
    let path = "/relay/green/x";
    let strangers = [
        ("x-industry-relay", None),
        ("x-industry-relay", Some("refused")),
        ("sec-fetch-site", Some("same-site")),
        ("sec-fetch-site", Some("cross-site")),
        ("sec-fetch-site", Some("none")),
        ("sec-fetch-mode", Some("navigate")),
        ("origin", Some("http://green-view.example")),
        ("origin", Some("http://chat.example")),
        ("origin", Some("https://industry.example")),
        ("origin", Some("null")),
    ];
    for (name, value) in strangers {
        let more: Vec<_> = value.map(|v| (name, v)).into_iter().collect();
        let got = get(&run, path, &but(&cookie, name, &more)).await;
        said(&got, "refused", 403, "call from the site itself");
    }
    for name in ["relay", "method", "framed", "factory"] {
        let name = format!("x-industry-{name}");
        let twice = [(name.as_str(), "call"), (name.as_str(), "call")];
        let got = get(&run, path, &but(&cookie, &name, &twice)).await;
        said(&got, "refused", 400, "a relay header named twice");
    }
    for cookie in ["", "tehas_session=made-up"] {
        let got = get(&run, path, &own(cookie)).await;
        said(&got, "refused", 401, SIGN_IN);
    }
    let before = run.fake().requests().len();
    let named = [("x-industry-login", "person-2")];
    let got = ask(
        run.port,
        LANDING,
        "POST",
        path,
        &but(&cookie, "x-industry-login", &named),
    )
    .await;
    let why = "You are signed in as person-1 now, so nothing was posted. \
               Load the page again to go on as person-1.";
    said(&got, "refused", 409, why);
    let got = get(&run, "/relay/green/%2e%2e/x", &own(&cookie)).await;
    said(&got, "refused", 400, "the path is not a plain one");
    assert_eq!(run.fake().requests().len(), before);

    for method in ["PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"] {
        let got = ask(run.port, LANDING, method, path, &own(&cookie)).await;
        assert_eq!(got.status, 404, "{method}");
        assert_eq!(got.header("x-industry-relay"), None, "{method}");
    }
    for more in [
        &[][..],
        &[("x-industry-method", "GET")],
        &[("x-industry-method", "post")],
    ] {
        let got = ask(run.port, LANDING, "POST", path, &but(&cookie, "", more)).await;
        said(&got, "refused", 400, "not a method the relay sends");
    }
    for framed in ["", "../1", "-1", "1/2", &"1".repeat(65)] {
        let with = but(&cookie, "", &[("x-industry-framed", framed)]);
        let got = get(&run, path, &with).await;
        said(&got, "refused", 400, "not a version the relay sends");
    }
    // On no other site is there a relay.
    let chat = run.session_on(CHAT, &cookie).await;
    for (host, cookie) in [
        (CHAT, &chat),
        ("acme.example", &cookie),
        ("acme-host.example", &cookie),
    ] {
        let got = ask(run.port, host, "GET", path, &own(cookie)).await;
        assert_eq!(got.header("x-industry-relay"), None, "{host}: {got:?}");
    }
    assert!(relayed(&run).is_empty(), "{:?}", relayed(&run));
    run.stop().await;
}

/// The paths the relay takes, each of which goes on as it came, and those it
/// refuses.
#[tokio::test]
async fn a_path_goes_on_only_when_it_is_a_plain_one_below_the_annex() {
    let (run, cookie) = started().await;
    let long = "a".repeat(2047);
    let fits = [
        "x",
        "f/1/x.json",
        "f/1/",
        "f/a%20b",
        "a?p=a%2Fb",
        "a?at=10:30",
        "a?..",
        "a?",
        "...",
        "a/...",
        "a;b",
        "f/%C3%A9",
        &long,
    ];
    let over = format!("{long}?a");
    let refused = [
        "",
        "/x",
        "a//b",
        "-a",
        "_a",
        "%41",
        "a/..;x/b",
        "a/%2e%2e;x/b",
        "a%2F..%2Fb",
        "a%5Cb",
        "a:b",
        "a%3Ab",
        "a%2541",
        "a%00",
        "a%0Ab",
        "a%7F",
        "a%C2%85",
        "a%zz",
        "a%2",
        "a%C3",
        "a?%00",
        "a?%zz",
        "a?x=%0A",
        &over,
    ];
    for path in fits.into_iter().filter(|p| !p.starts_with('.')) {
        let got = get(&run, &format!("/relay/green/{path}"), &own(&cookie)).await;
        assert_eq!(got.status, 200, "{path}: {got:?}");
        let call = relayed(&run).pop().expect("a call");
        let sent = path
            .split_once('?')
            .map_or((path, None), |(p, q)| (p, Some(q)));
        assert_eq!(call.path, format!("/v1/relay/green/{}", sent.0));
        assert_eq!(call.query.as_deref(), sent.1, "{path}");
    }
    let before = relayed(&run).len();
    for path in refused {
        let got = get(&run, &format!("/relay/green/{path}"), &own(&cookie)).await;
        // Some of them are not plain for any route of the program.
        assert_eq!(
            (got.status, got.header("x-industry-relay")),
            (400, Some("refused")),
            "{path}"
        );
        let plain = got.body.contains("the path is not a plain one");
        assert!(plain || got.body.contains(NO_PATH), "{path}: {got:?}");
        kept_apart(&got);
    }
    assert_eq!(relayed(&run).len(), before);
    run.stop().await;
}

/// The view's own page opens for a factory with a chat that the annex is on for
/// and that the person may read, and so does the relay. Every other case is one
/// answer.
#[tokio::test]
async fn the_relay_opens_where_the_view_would() {
    let (run, cookie) = started().await;
    let of = |annex: &str, factory: Option<&str>| {
        let more: Vec<_> = factory
            .map(|f| ("x-industry-factory", f))
            .into_iter()
            .collect();
        let with: Vec<_> = but(&cookie, "x-industry-factory", &more);
        let with: Vec<_> = with
            .into_iter()
            .map(|(n, v)| (n.to_owned(), v.to_owned()))
            .collect();
        let (port, path) = (run.port, format!("/relay/{annex}/x"));
        async move {
            let with: Vec<_> = with.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
            ask(port, LANDING, "GET", &path, &with).await
        }
    };
    let record = |served: bool, pinned: Option<&str>, factories: Value| {
        let one = json!({"name": "green", "origin": "http://green.example",
            "view_origin": "http://green-view.example", "served": served, "pinned": pinned,
            "factories": factories});
        let all = Answer::json(&json!({"annexes": [one]}));
        run.fake().record("GET", "/v1/annexes", all);
    };
    let reads = |answer: Answer| run.fake().record("GET", "/v1/people/reads/acme", answer);
    let yes = || Answer::json(&json!({"reads": "yes"}));

    assert_eq!(of("green", None).await.status, 200);
    let call = relayed(&run).pop().expect("a call");
    assert_eq!(call.header("x-industry-factory"), None);
    assert_eq!(of("green", Some("acme")).await.status, 200);
    let gone = relayed(&run).len();
    // The annex is not on for beta, and gamma is no factory.
    for factory in ["beta", "gamma"] {
        said(&of("green", Some(factory)).await, "refused", 404, NOTHING);
    }
    for annex in ["none", "Green", ""] {
        said(&of(annex, Some("acme")).await, "refused", 404, NOTHING);
    }
    for (served, pinned) in [(false, Some("v1.1.0")), (true, None)] {
        record(served, pinned, json!(["acme"]));
        said(&of("green", Some("acme")).await, "refused", 404, NOTHING);
        said(&of("green", None).await, "refused", 404, NOTHING);
    }
    record(true, Some("v1.1.0"), json!(["acme", "gamma"]));
    run.fake().record("GET", "/v1/people/reads/gamma", yes());
    said(&of("green", Some("gamma")).await, "refused", 404, NOTHING);
    // They may not read it, or industry has every word and none of it.
    let whole = super::through_industry::known(&["beta"]);
    run.fake().record("GET", "/v1/known", whole.clone());
    for word in ["no", "unsure"] {
        reads(Answer::json(&json!({ "reads": word })));
        said(&of("green", Some("acme")).await, "refused", 404, NOTHING);
    }
    // A doubt is no refusal: the view may ask again. The annexes do not name a
    // factory in doubt, so it is one whatever they say.
    run.fake()
        .record("GET", "/v1/known", whole.seen("waiting 00000000000000aa"));
    for unsure in [
        Answer::json(&json!({"reads": "unsure"})),
        Answer::problem(500, "internal", "No.").odd(),
    ] {
        record(true, Some("v1.1.0"), json!(["acme"]));
        reads(unsure);
        let got = of("green", Some("acme")).await;
        said(&got, "down", 503, "industry is not answering");
        record(true, Some("v1.1.0"), json!(["gamma"]));
        let got = of("green", Some("acme")).await;
        said(&got, "down", 503, "industry is not answering");
        record(false, Some("v1.1.0"), json!(["acme"]));
        said(&of("green", Some("acme")).await, "refused", 404, NOTHING);
    }
    // Neither is an annex that is not on for the factory as far as is known.
    reads(yes());
    for (seen, word, status, title) in [
        ("whole 00000000000000aa", "refused", 404, NOTHING),
        (
            "waiting 00000000000000aa",
            "down",
            503,
            "industry is not answering",
        ),
    ] {
        let one = json!({"name": "green", "origin": "http://green.example",
            "view_origin": "http://green-view.example", "served": true, "pinned": "v1.1.0",
            "factories": []});
        let all = Answer::json(&json!({"annexes": [one]})).seen(seen);
        run.fake().record("GET", "/v1/annexes", all);
        said(&of("green", Some("acme")).await, word, status, title);
    }
    // While words are still to come about the person, a factory in doubt and a name
    // that is none have the one answer, after the same questions, and so has a no.
    record(true, Some("v1.1.0"), json!(["acme"]));
    let open = super::through_industry::known(&["beta"]).seen("waiting 00000000000000aa");
    run.fake().record("GET", "/v1/known", open);
    let none = Answer::json(&json!({"reads": "none"}));
    run.fake()
        .record("GET", "/v1/people/reads/ghost", none.clone());
    let mut told = Vec::new();
    for (name, answer) in [
        ("acme", Answer::json(&json!({"reads": "unsure"}))),
        ("acme", Answer::json(&json!({"reads": "no"}))),
        ("acme", Answer::never()),
        ("ghost", none),
    ] {
        run.fake()
            .record("GET", &format!("/v1/people/reads/{name}"), answer);
        let before = run.fake().requests().len();
        let got = of("green", Some(name)).await;
        said(&got, "down", 503, "industry is not answering");
        let calls = run.fake().requests().into_iter().skip(before);
        let mut calls: Vec<_> = calls.map(|c| c.path.replace(name, "~")).collect();
        calls.sort();
        told.push((got.body, calls));
    }
    assert!(told.iter().all(|one| *one == told[0]), "{told:?}");
    run.fake().record(
        "GET",
        "/v1/known",
        Answer::json(&json!({
            "factories": ["acme"], "repos": {}, "endpoints": [],
        })),
    );
    said(&of("green", Some("ghost")).await, "refused", 404, NOTHING);
    reads(yes());
    // No answer about the annexes is no answer about the view.
    run.fake().record(
        "GET",
        "/v1/annexes",
        Answer::problem(500, "internal", "No.").odd(),
    );
    let got = of("green", Some("acme")).await;
    said(&got, "down", 503, "industry is not answering");
    record(true, Some("v1.1.0"), json!(["acme"]));
    // The provider no longer takes the person's credential.
    reads(signed_out());
    said(&of("green", Some("acme")).await, "refused", 401, SIGN_IN);
    assert!(!run.is_in(LANDING, &cookie).await);
    assert_eq!(relayed(&run).len(), gone);
    run.stop().await;
}

/// How a call names the factory its view was opened for: once, by its own name,
/// or not at all, which is a view opened for none.
#[tokio::test]
async fn a_factory_is_named_once_and_as_it_is_written() {
    let (run, cookie) = started().await;
    let path = "/relay/green/x";
    let asked = |path: &str| {
        let seen = run.fake().requests();
        seen.iter().filter(|c| c.path.starts_with(path)).count()
    };
    // With no header nobody's right to a factory is asked, and industry is told
    // that there is none.
    let got = get(&run, path, &but(&cookie, "x-industry-factory", &[])).await;
    assert_eq!(got.status, 200, "{got:?}");
    assert_eq!(asked("/v1/people/reads/"), 0);
    let call = relayed(&run).pop().expect("a call");
    assert_eq!(call.header("x-industry-factory"), None);

    let gone = relayed(&run).len();
    for twice in [["acme", "acme"], ["acme", "beta"], ["beta", "acme"]] {
        let with = twice.map(|f| ("x-industry-factory", f));
        let with = but(&cookie, "x-industry-factory", &with);
        said(
            &get(&run, path, &with).await,
            "refused",
            400,
            "a relay header named twice",
        );
    }
    for odd in [
        "",
        "ACME",
        "Acme",
        "acme/",
        "/acme",
        "acme/x",
        "../acme",
        "acme%2F",
        "acme,beta",
        "none",
    ] {
        let with = but(
            &cookie,
            "x-industry-factory",
            &[("x-industry-factory", odd)],
        );
        said(&get(&run, path, &with).await, "refused", 404, NOTHING);
    }
    assert_eq!(relayed(&run).len(), gone);
    // Neither letters outside ASCII nor a name of any length.
    let long = "a".repeat(20_000);
    for odd in ["acmé", "ácme", "\u{430}cme", &long] {
        let with = but(
            &cookie,
            "x-industry-factory",
            &[("x-industry-factory", odd)],
        );
        said(&get(&run, path, &with).await, "refused", 404, NOTHING);
    }
    assert_eq!(relayed(&run).len(), gone);
    // No odd name became another path of industry's.
    assert_eq!(asked("/v1/people/reads/acme"), 0);
    run.stop().await;
}

/// The factory is what the page says. The program refuses one that the person
/// may not read, whatever the path names. It does not hold the path, the query
/// or the body to the one it let by: these go to the annex as they are, for this
/// person, and the annex's refusal comes back whole (the design's 3.5).
#[tokio::test]
async fn what_a_path_names_is_the_annexs_to_check() {
    let (run, cookie) = started().await;
    run.fake().record(
        "GET",
        "/v1/people/reads/beta",
        Answer::json(&json!({"reads": "no"})),
    );
    let no = "{\"title\":\"You may not read this factory.\"}";
    let refuses = Answer::of_annex(403, "application/problem+json", no);
    for method in ["GET", "POST"] {
        let path = "/v1/relay/green/f/beta/board";
        run.fake().record(method, path, refuses.clone());
    }
    let path = "/relay/green/f/beta/board?factory=beta";
    let post = but(&cookie, "", &[("x-industry-method", "POST")]);
    for (method, with) in [("GET", own(&cookie)), ("POST", post)] {
        let got = ask(run.port, LANDING, method, path, &with).await;
        assert_eq!((got.status, got.body.as_str()), (403, no));
        assert_eq!(got.header("x-industry-relay"), None);
        let call = relayed(&run).pop().expect("a call");
        // What industry is told: the factory that was checked, the path as it
        // came, and who asks.
        assert_eq!(call.header("x-industry-factory"), Some("acme"));
        assert_eq!(call.path, "/v1/relay/green/f/beta/board");
        assert_eq!(call.query.as_deref(), Some("factory=beta"));
        assert_eq!(call.header("x-industry-person"), Some(&*handle('a')));
    }
    let gone = relayed(&run).len();
    let with = but(
        &cookie,
        "x-industry-factory",
        &[("x-industry-factory", "beta")],
    );
    for path in [path, "/relay/green/f/acme/board"] {
        said(&get(&run, path, &with).await, "refused", 404, NOTHING);
    }
    assert_eq!(relayed(&run).len(), gone);
    run.stop().await;
}

/// Everywhere but under `/relay/` the header is nothing: with any value, or
/// twice, each answer and each call to industry is the one without it, and no
/// call has it.
#[tokio::test]
async fn the_views_factory_is_nothing_on_any_other_path() {
    let (run, cookie) = started().await;
    let fake = run.fake();
    fake.record(
        "GET",
        "/v1/people/reads/beta",
        Answer::json(&json!({"reads": "no"})),
    );
    let nothing = Answer::problem(500, "internal", "No.").odd();
    fake.record("GET", "/v1/usage", nothing);
    let known = json!({
        "factories": ["acme", "beta"],
        "repos": {"acme": "example/acme", "beta": "example/beta"},
        "endpoints": [],
    });
    fake.record("GET", "/v1/known", Answer::json(&known));
    let live = Answer::bytes(200, EVENTS, ": hello\n\n");
    fake.record("GET", "/v1/live", live);
    for method in ["GET", "POST", "PUT"] {
        let done = Answer::json(&json!({"done": true}));
        fake.record_prefix(&format!("{method} /v1/public/"), done);
    }
    fake.record_presses("acme", 7);
    let chat = run.session_on(CHAT, &cookie).await;
    let at_host = run.session_on(HOST, &cookie).await;
    let calls = [
        // Pages, a view's own page among them, and reads.
        (LANDING, "GET", "/"),
        (LANDING, "GET", "/room"),
        (LANDING, "GET", "/factory/acme"),
        (LANDING, "GET", "/factory/beta"),
        (LANDING, "GET", "/v/green/main?factory=acme"),
        (LANDING, "GET", "/usage.json"),
        (LANDING, "GET", "/factory/acme/usage.json"),
        (LANDING, "GET", "/factory/beta/usage.json"),
        // Streams.
        (LANDING, "GET", "/live"),
        (LANDING, "GET", "/factory/acme/live"),
        (LANDING, "GET", "/factory/beta/live"),
        (CHAT, "GET", "/api/acme/events"),
        // Presses.
        (LANDING, "POST", "/factory/acme/milestones"),
        (CHAT, "POST", "/api/acme/say"),
        (HOST, "POST", "/api/ticket/7/act"),
        // What is carried to industry.
        ("acme.example", "GET", "/host/bridge.json"),
        // What is refused.
        (CHAT, "POST", "/api/acme/messages"),
        (LANDING, "POST", "/annex/green/take"),
        (LANDING, "GET", "/annex/obeya/f/acme/tickets"),
    ];
    // Without it twice, so that nothing the first call warms makes a difference.
    let names: [&[&str]; 6] = [&[], &[], &["acme"], &["beta"], &["../x"], &["acme", "beta"]];
    let (mut carried, mut pressed) = (0, 0);
    for (host, method, path) in calls {
        let presses = ["/milestones", "/say", "/act"];
        let presses = presses.iter().any(|end| path.ends_with(end));
        let origin = format!("http://{host}");
        let mut first = None;
        for named in names {
            let before = fake.requests().len();
            let cookie = match host {
                CHAT => &chat,
                HOST => &at_host,
                _ => &cookie,
            };
            let mut with = vec![("cookie", cookie.as_str())];
            with.extend(named.iter().map(|f| ("x-industry-factory", *f)));
            if presses {
                with.extend([
                    ("x-industry-login", "person-1"),
                    ("origin", &origin),
                    ("content-type", JSON),
                    ("x-viewer", "w1"),
                ]);
            }
            let body = if presses { "{}" } else { "" };
            let got = ask_with(run.port, (host, method, path), &with, body).await;
            if presses {
                assert_eq!(got.status, 200, "{path} with {named:?}: {}", got.body);
            }
            let calls = fake.requests().split_off(before);
            for call in &calls {
                assert_eq!(call.header("x-industry-factory"), None, "{path}: {call:?}");
            }
            carried += calls
                .iter()
                .filter(|c| c.path.starts_with("/v1/public/"))
                .count();
            pressed += calls
                .iter()
                .filter(|c| c.method == "POST" && c.path.starts_with("/v1/f/acme/"))
                .count();
            let mut asked: Vec<_> = calls
                .into_iter()
                .map(|c| (c.method, c.path, c.query))
                .collect();
            asked.sort();
            let is = (got.status, got.body, asked);
            if let Some(was) = &first {
                assert_eq!(&is, was, "{method} {host}{path} with {named:?}");
            }
            first = Some(is);
        }
    }
    assert_eq!(carried, 6, "the one that is carried, each time");
    assert_eq!(pressed, 18, "the three presses, each time");
    run.stop().await;
}

/// The calls of a framed view go on, by the relay. The same annex's own calls,
/// which a program makes, do not: not with a person's session either.
#[tokio::test]
async fn a_framed_view_s_call_goes_on_and_its_annex_s_own_does_not() {
    let (run, cookie) = started().await;
    let own = Answer::bytes(200, "application/json", "{}");
    run.fake().record("GET", "/v1/public/annex/green/x", own);
    let with = but(&cookie, "", &[]);
    for (path, status) in [("/annex/green/x", 404), ("/relay/green/x", 200)] {
        let got = get(&run, path, &with).await;
        assert_eq!(got.status, status, "{path}: {}", got.body);
    }
    assert_eq!(run.fake().arrived("GET", "/v1/relay/green/x"), 1);
    assert_eq!(run.fake().arrived("GET", "/v1/public/annex/green/x"), 0);
    run.stop().await;
}

/// What the annex answers, and what industry says of it, each as the program
/// hands it to the page.
#[tokio::test]
async fn each_answer_comes_back_whole_or_as_one_word() {
    let (run, cookie) = started().await;
    let answers = |answer: &Answer| {
        for method in ["GET", "POST"] {
            run.fake()
                .record(method, "/v1/relay/green/x", answer.clone());
        }
    };
    let post = but(&cookie, "", &[("x-industry-method", "POST")]);
    let nasty = |answer: Answer| {
        answer
            .header("set-cookie", "tehas_session=x; Path=/")
            .header("location", "http://elsewhere.example/")
            .header("content-security-policy", "default-src *")
            .header("cache-control", "public")
            .header("access-control-allow-origin", "*")
            .header("clear-site-data", "\"*\"")
            .header("x-industry-login", "person-2")
    };
    let kinds = [
        (JSON, Some(JSON)),
        ("Application/JSON; charset=utf-8", Some(JSON)),
        ("application/problem+json", Some("application/problem+json")),
        ("text/plain", Some("text/plain; charset=utf-8")),
        (
            "text/plain; charset=utf-16",
            Some("text/plain; charset=utf-8"),
        ),
        ("text/html", None),
        ("application/json, text/html", None),
        ("application/json;a=b, text/html", None),
        ("text/event-stream", None),
        ("image/svg+xml", None),
        ("application/jsonx", None),
        ("", None),
    ];
    let unread =
        "The annex's answer cannot be passed on, so it is not known whether this was done.";
    for (kind, goes) in kinds {
        for status in [200, 302, 401, 409, 500] {
            answers(&nasty(Answer::of_annex(status, kind, "{}")));
            let odd = "the annex answered a type the relay does not pass on";
            let of_a_read = get(&run, "/relay/green/x", &own(&cookie)).await;
            let of_a_write = ask(run.port, LANDING, "POST", "/relay/green/x", &post).await;
            for (got, why) in [(of_a_read, odd), (of_a_write, unread)] {
                let Some(goes) = goes else {
                    said(&got, "failed", 502, why);
                    continue;
                };
                assert_eq!((got.status, got.body.as_str()), (status, "{}"));
                assert_eq!(got.header("content-type"), Some(goes));
                assert_eq!(got.header("x-industry-relay"), None);
                kept_apart(&got);
            }
        }
    }
    // An empty answer needs no type, whatever it says it is.
    answers(&Answer::of_annex(204, "text/html", ""));
    let got = get(&run, "/relay/green/x", &own(&cookie)).await;
    assert_eq!((got.status, got.header("content-type")), (204, None));
    // These two have no body, and say no length of one.
    for status in [204, 304] {
        answers(&Answer::of_annex(status, "text/html", "{}"));
        let got = get(&run, "/relay/green/x", &own(&cookie)).await;
        assert_eq!((got.status, got.header("content-type")), (status, None));
        let length = got.header("content-length");
        assert!(length.is_none_or(|n| n == "0"), "{got:?}");
    }

    let unsure = "No answer came from the annex, so it is not known whether this was done.";
    let late = "The annex did not answer in time, so it is not known whether this was done.";
    let none = "the annex's answer is none the relay passes on";
    let large = Answer::of_annex(200, JSON, "1".repeat((1 << 20) + 1));
    let rows = [
        (
            Answer::relay_word("refused", 401),
            ("refused", 401, SIGN_IN),
            None,
        ),
        (
            Answer::relay_word("refused", 404),
            ("refused", 404, NOTHING),
            None,
        ),
        (
            Answer::relay_word("refused", 400),
            ("refused", 400, "the call was refused"),
            None,
        ),
        (
            Answer::relay_word("refused", 429).odd(),
            ("refused", 429, "the call was refused"),
            Some("The press was refused, so nothing was posted."),
        ),
        (
            Answer::relay_word("refused", 200).odd(),
            ("refused", 403, "the call was refused"),
            None,
        ),
        (
            Answer::relay_word("reload", 409),
            ("reload", 409, "the annex does not serve this version"),
            None,
        ),
        (
            Answer::relay_word("failed", 502),
            ("failed", 502, none),
            Some(unread),
        ),
        (
            Answer::relay_word("down", 503),
            ("down", 503, "the annex cannot be asked now"),
            None,
        ),
        (
            Answer::relay_word("down", 502),
            ("down", 502, "the annex cannot be reached"),
            Some(unsure),
        ),
        (
            Answer::relay_word("down", 504),
            ("down", 504, "the annex did not answer in time"),
            Some(late),
        ),
        (
            Answer::problem(500, "internal", "No.").odd(),
            ("down", 502, "the annex cannot be reached"),
            Some(unsure),
        ),
        (
            Answer::of_annex(200, JSON, "{").broken_off(),
            ("down", 502, "the annex cannot be reached"),
            Some(unsure),
        ),
        (
            large,
            ("failed", 502, "the annex's answer is too large"),
            Some(unread),
        ),
        (
            Answer::of_annex(101, JSON, ""),
            ("failed", 502, "the annex's answer is not a final one"),
            Some(unread),
        ),
    ];
    for (answer, (word, status, why), of_a_write) in rows {
        answers(&nasty(answer));
        let got = get(&run, "/relay/green/x", &own(&cookie)).await;
        said(&got, word, status, why);
        let got = ask(run.port, LANDING, "POST", "/relay/green/x", &post).await;
        said(&got, word, status, of_a_write.unwrap_or(why));
        assert!(!got.body.contains("industry's"), "{got:?}");
    }
    // The annex's own 401 has signed nobody out, and industry's does.
    assert!(run.is_in(LANDING, &cookie).await);
    answers(&signed_out());
    let got = get(&run, "/relay/green/x", &own(&cookie)).await;
    said(&got, "refused", 401, SIGN_IN);
    assert!(!run.is_in(LANDING, &cookie).await);
    run.stop().await;
}

/// A write that names nobody goes to no annex, whether there is such a one or not,
/// and the view hears that it was refused. A read and a stream that name nobody go
/// on, and so does the write that names its person.
#[tokio::test]
async fn a_write_that_names_nobody_goes_to_no_annex() {
    let (run, cookie) = started().await;
    let why = "This press does not say whose page it is from, so nothing was posted. \
               Load the page again.";
    let nameless = |more: &[(&'static str, &'static str)]| -> Vec<(String, String)> {
        let with = but(&cookie, "x-industry-login", more);
        let with = with.iter();
        with.map(|(n, v)| ((*n).to_owned(), (*v).to_owned()))
            .collect()
    };
    let asks = async |method: &str, path: &str, with: &[(String, String)]| {
        let with: Vec<_> = with.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
        ask(run.port, LANDING, method, path, &with).await
    };
    let before = run.fake().requests().len();
    for write in ["POST", "PUT", "PATCH", "DELETE"] {
        for path in ["/relay/green/x", "/relay/none/x"] {
            let got = asks("POST", path, &nameless(&[("x-industry-method", write)])).await;
            said(&got, "refused", 400, why);
            assert_eq!(got.header(OTHER_PERSON_HEADER), None, "{got:?}");
        }
    }
    assert_eq!(run.fake().requests().len(), before);
    let got = asks("GET", "/relay/green/x", &nameless(&[])).await;
    assert_eq!(got.status, 200, "{got:?}");
    let stream = Answer::of_annex(200, EVENTS, "data: 1\n\n");
    run.fake().record("GET", "/v1/relay/green/events", stream);
    let got = asks(
        "GET",
        "/relay/green/events",
        &nameless(&[("accept", EVENTS)]),
    )
    .await;
    assert_eq!(got.status, 200, "{got:?}");
    let with = but(&cookie, "", &[("x-industry-method", "POST")]);
    let got = ask(run.port, LANDING, "POST", "/relay/green/x", &with).await;
    assert_eq!(got.status, 200, "{got:?}");
    run.stop().await;
}

/// What industry or an annex refuses with a 409 says to no page that somebody else is
/// signed in, whatever its headers are: neither a read, nor a stream, nor a press.
#[tokio::test]
async fn a_409_of_industry_or_an_annex_is_of_nobody_else() {
    let (run, cookie) = started().await;
    let claims = |answer: Answer| answer.header(OTHER_PERSON_HEADER, "true");
    let industrys = claims(Answer::relay_word("reload", 409));
    let annexs = claims(Answer::of_annex(409, JSON, "{}"));
    for method in ["GET", "POST"] {
        run.fake()
            .record(method, "/v1/relay/green/x", industrys.clone());
        run.fake()
            .record(method, "/v1/relay/green/own", annexs.clone());
    }
    let read = own(&cookie);
    let mut stream = own(&cookie);
    stream.push(("accept", EVENTS));
    let why = "the annex does not serve this version";
    for with in [read, stream] {
        let got = get(&run, "/relay/green/x", &with).await;
        said(&got, "reload", 409, why);
        assert_eq!(got.header(OTHER_PERSON_HEADER), None);
    }
    let got = get(&run, "/relay/green/own", &own(&cookie)).await;
    assert_eq!(got.status, 409);
    assert_eq!(got.header(OTHER_PERSON_HEADER), None);
    let mut press = own(&cookie);
    press.push(("x-industry-method", "POST"));
    let got = ask(run.port, LANDING, "POST", "/relay/green/x", &press).await;
    said(&got, "reload", 409, why);
    assert_eq!(got.header(OTHER_PERSON_HEADER), None);
    let got = ask(run.port, LANDING, "POST", "/relay/green/own", &press).await;
    assert_eq!(got.status, 409);
    assert_eq!(got.header(OTHER_PERSON_HEADER), None);
    assert_eq!(relayed(&run).len(), 5);
    run.stop().await;
}

#[tokio::test]
async fn an_industry_that_has_gone_is_down() {
    let (mut run, cookie) = started().await;
    run.fake.take().expect("industry").stop();
    let got = get(&run, "/relay/green/x", &own(&cookie)).await;
    said(&got, "down", 503, "industry is not answering");
    run.stop().await;
}

#[tokio::test]
async fn a_body_is_json_and_no_longer_than_sixteen_mebibytes() {
    let (run, cookie) = started().await;
    let holds = |got: &str, status: u16, why: &str| {
        assert!(got.starts_with(&format!("HTTP/1.1 {status} ")), "{got}");
        assert!(got.contains("x-industry-relay: refused\r\n"), "{got}");
        assert!(got.contains(why), "{got}");
    };
    for body in ["{", "a=b", " ", "{} {}"] {
        let got = write(&run, &cookie, "POST", body).await;
        holds(&got, 400, "the call's body is not JSON");
    }
    let mut s = begin(&run, &cookie, "POST", "\"", 3).await;
    s.write_all(b"\xff\"").await.unwrap();
    holds(&rest(s).await, 400, "the call's body is not JSON");
    // What a page's `JSON.stringify` writes of a text cut in the middle of an
    // emoji, and what is nested deep: JSON, and it goes on byte for byte.
    let deep = format!("{}{}", "[".repeat(5000), "]".repeat(5000));
    for body in [
        r#"{"text":"ok \ud83d"}"#,
        r#"["\udc00"]"#,
        &deep,
        " [1e999] ",
    ] {
        let got = write(&run, &cookie, "POST", body).await;
        assert!(got.starts_with("HTTP/1.1 200 "), "{body}: {got}");
        let call = relayed(&run).pop().expect("a call");
        assert_eq!(&call.body[..], body.as_bytes());
    }
    let gone = relayed(&run).len();
    const MAX: usize = 16 << 20;
    // By what it says of itself, before a byte of it is there.
    let got = rest(begin(&run, &cookie, "POST", "", MAX + 1).await).await;
    holds(&got, 413, "the call is too big");
    // By what comes, when it says nothing.
    let with = [
        ("x-industry-method", "POST"),
        ("transfer-encoding", "chunked"),
    ];
    let mut s = TcpStream::connect(("127.0.0.1", run.port)).await.unwrap();
    let mut head = format!("POST /relay/green/x HTTP/1.1\r\nHost: {LANDING}\r\n");
    for (name, value) in but(&cookie, "", &with) {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    s.write_all(format!("{head}\r\n{:x}\r\n", MAX + 1).as_bytes())
        .await
        .unwrap();
    let (mut answer, mut body) = s.split();
    let sends = async {
        let piece = vec![b'1'; 1 << 16];
        for _ in 0..=(MAX >> 16) {
            if body.write_all(&piece).await.is_err() {
                return;
            }
        }
    };
    let reads = async {
        let mut some = vec![0u8; 4096];
        let n = answer.read(&mut some).await.expect("an answer");
        String::from_utf8_lossy(&some[..n]).into_owned()
    };
    let ((), got) = tokio::join!(sends, reads);
    holds(&got, 413, "the call is too big");
    assert_eq!(relayed(&run).len(), gone);

    let whole = format!("\"{}\"", "a".repeat(MAX - 2));
    let got = write(&run, &cookie, "PUT", &whole).await;
    assert!(got.starts_with("HTTP/1.1 200 "), "{got}");
    assert_eq!(relayed(&run)[gone].body.len(), MAX);
    run.stop().await;
}

/// Waits until `there` says so, by a clock that no test stops.
async fn until(there: impl Fn() -> bool) {
    let from = std::time::Instant::now();
    while !there() {
        assert!(from.elapsed().as_secs() < 30, "what is awaited never comes");
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
}

/// A call goes on, and a read is handed over, for a live session alone. A write
/// that was done is told as done.
#[tokio::test]
async fn a_call_wants_a_live_session() {
    let (run, cookie) = started().await;
    let mut s = begin(&run, &cookie, "POST", "{\"a\":", 8).await;
    // The first look.
    until(|| {
        run.fake()
            .requests()
            .iter()
            .any(|c| c.path == "/v1/annexes")
    })
    .await;
    run.sign_out(LANDING, &cookie).await;
    s.write_all(b" 1}").await.unwrap();
    let got = rest(s).await;
    assert!(got.starts_with("HTTP/1.1 401 "), "{got}");
    assert!(got.contains("x-industry-relay: refused\r\n"), "{got}");
    assert!(relayed(&run).is_empty());

    for (method, status) in [("GET", 401), ("POST", 200)] {
        let cookie = run.sign_in(LANDING).await;
        let late = Answer::of_annex(200, JSON, "{}").after(Duration::from_secs(2));
        run.fake().record(method, "/v1/relay/green/x", late);
        let before = relayed(&run).len();
        let with = but(&cookie, "", &[("x-industry-method", "POST")]);
        let asked = ask(run.port, LANDING, method, "/relay/green/x", &with);
        let leaves = async {
            until(|| relayed(&run).len() > before).await;
            run.sign_out(LANDING, &cookie).await;
        };
        let (got, ()) = tokio::join!(asked, leaves);
        assert_eq!(got.status, status, "{method}: {got:?}");
    }
    run.stop().await;
}

/// A write with a body asks once more whether the view opens, before it goes on.
#[tokio::test]
async fn a_write_with_a_body_asks_once_more() {
    let (run, cookie) = started().await;
    let reads = |word: &str| {
        let answer = Answer::json(&json!({"reads": word}));
        run.fake().record("GET", "/v1/people/reads/acme", answer);
    };
    let looks = || {
        let seen = run.fake().requests();
        seen.iter().filter(|c| c.path == "/v1/annexes").count()
    };
    let asks = || {
        let seen = run.fake().requests();
        let of_acme = |c: &&Seen| c.path == "/v1/people/reads/acme";
        seen.iter().filter(of_acme).count()
    };
    let known = |all: &[&str]| {
        let all = super::through_industry::known(all);
        run.fake().record("GET", "/v1/known", all);
    };
    let no_right = || {
        reads("no");
        known(&["beta"]);
    };
    let no_more: [&dyn Fn(); 2] = [&no_right, &|| run.fake().record_annexes("beta")];
    for change in no_more {
        run.fake().record_annexes("acme");
        reads("yes");
        known(&["acme", "beta"]);
        let (before, asked) = (looks(), asks());
        let mut s = begin(&run, &cookie, "POST", "{\"a\":", 8).await;
        // A call that was seen gets the answer that was recorded then.
        until(|| looks() > before && asks() > asked).await;
        change();
        s.write_all(b" 1}").await.unwrap();
        let got = rest(s).await;
        assert!(got.starts_with("HTTP/1.1 404 "), "{got}");
        assert!(got.contains("x-industry-relay: refused\r\n"), "{got}");
        assert_eq!(looks(), before + 2);
    }
    assert!(relayed(&run).is_empty());
    // A write with no body is looked at once.
    run.fake().record_annexes("acme");
    let before = looks();
    let got = write(&run, &cookie, "DELETE", "").await;
    assert!(got.starts_with("HTTP/1.1 200 "), "{got}");
    assert_eq!(looks(), before + 1);
    run.stop().await;
}

/// The log has a line of a call that failed, with the kind of the failure and
/// nothing of the call. This test runs itself once more, to read what the program
/// writes.
#[tokio::test]
async fn the_log_has_the_kind_of_a_failure_alone() {
    const INNER: &str = "TEHAS_INTERFACE_TEST_RELAY_LOG";
    if std::env::var_os(INNER).is_none() {
        let me = std::env::current_exe().expect("this test's program");
        let name = "relay::the_log_has_the_kind_of_a_failure_alone";
        let mut again = std::process::Command::new(me);
        again.args(["--exact", name, "--nocapture"]).env(INNER, "1");
        let out = again.output().expect("it does not run");
        let log = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{log}");
        let lines: Vec<&str> = log.lines().filter(|l| l.contains("framed view")).collect();
        let line = "industry-interface: a call of a framed view had no answer to pass on: \
                    33 relay: the annex's status ends no call";
        assert_eq!(lines, [line], "{log}");
        let person = handle('a');
        for hush in [
            "person-1",
            &person,
            "acme",
            "green",
            "drafts",
            "hush",
            "/v1/relay",
        ] {
            assert!(!log.contains(hush), "{hush} is in: {log}");
        }
        return;
    }
    let (run, cookie) = started().await;
    let odd = Answer::of_annex(199, JSON, "{\"title\":\"hush\"}");
    run.fake().record("PUT", "/v1/relay/green/hush/drafts", odd);
    let mut s = {
        let path = "/relay/green/hush/drafts?q=hush";
        let mut s = TcpStream::connect(("127.0.0.1", run.port)).await.unwrap();
        let mut head = format!("POST {path} HTTP/1.1\r\nHost: {LANDING}\r\n");
        for (name, value) in but(&cookie, "", &[("x-industry-method", "PUT")]) {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        head.push_str("content-length: 6\r\nconnection: close\r\n\r\n\"hush\"");
        s.write_all(head.as_bytes()).await.unwrap();
        s
    };
    let mut got = String::new();
    s.read_to_string(&mut got).await.unwrap();
    assert!(got.contains("x-industry-relay: failed\r\n"), "{got}");
    run.stop().await;
}

/// The clock runs ahead once `there` says so, until `call` ends.
async fn by_the_clock<T>(call: impl Future<Output = T>, there: impl Fn() -> bool) -> (T, u64) {
    let began = tokio::time::Instant::now();
    let ahead = async {
        until(there).await;
        tokio::time::pause();
    };
    let (got, ()) = tokio::join!(call, ahead);
    let took = began.elapsed().as_secs();
    tokio::time::resume();
    (got, took)
}

#[tokio::test]
async fn a_call_ends_by_the_clock_and_a_write_is_not_told_as_undone() {
    for (method, accept, why) in [
        ("GET", JSON, "the annex did not answer in time"),
        ("GET", EVENTS, "the annex did not answer in time"),
        (
            "POST",
            JSON,
            "The annex did not answer in time, so it is not known whether this was done.",
        ),
    ] {
        let (run, cookie) = started().await;
        run.fake()
            .record(method, "/v1/relay/green/x", Answer::never());
        let with = but(
            &cookie,
            "",
            &[("x-industry-method", "POST"), ("accept", accept)],
        );
        let asked = ask(run.port, LANDING, method, "/relay/green/x", &with);
        let (got, took) = by_the_clock(asked, || !relayed(&run).is_empty()).await;
        said(&got, "down", 504, why);
        assert!((45..50).contains(&took), "{method}: {took} s");
        assert_eq!(relayed(&run).len(), 1, "it is sent once");
        run.stop().await;
    }
    let (run, cookie) = started().await;
    let s = begin(&run, &cookie, "POST", "{", 8).await;
    let there = || {
        run.fake()
            .requests()
            .iter()
            .any(|c| c.path == "/v1/annexes")
    };
    let (got, took) = by_the_clock(rest(s), there).await;
    assert!(got.starts_with("HTTP/1.1 400 "), "{got}");
    assert!(
        got.contains("The call did not arrive in time. Nothing was done."),
        "{got}"
    );
    assert!((30..35).contains(&took), "{took} s");
    assert!(relayed(&run).is_empty());
    run.stop().await;
}

/// An open stream of a view for `factory`, its head read.
async fn stream(run: &Run, cookie: &str, factory: Option<&str>) -> (TcpStream, String) {
    let mut s = TcpStream::connect(("127.0.0.1", run.port)).await.unwrap();
    let mut head = format!("GET /relay/green/live HTTP/1.1\r\nHost: {LANDING}\r\n");
    let mut more = vec![("accept", EVENTS)];
    more.extend(factory.map(|f| ("x-industry-factory", f)));
    let mut with = but(cookie, "x-industry-factory", &more);
    // Whoever's cookie it is.
    with.retain(|(name, _)| *name != "x-industry-login");
    for (name, value) in with {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    s.write_all(format!("{head}\r\n").as_bytes()).await.unwrap();
    let mut got = Vec::new();
    while !got.ends_with(b"\r\n\r\n") {
        got.push(s.read_u8().await.expect("a head"));
    }
    (s, String::from_utf8(got).expect("text"))
}

async fn piece(s: &mut TcpStream) -> String {
    let mut some = [0u8; 256];
    let read = tokio::time::timeout(Duration::from_secs(5), s.read(&mut some));
    let n = read.await.expect("no piece came").expect("no read");
    String::from_utf8_lossy(&some[..n]).into_owned()
}

/// Whether the stream ends, on a slow host too.
async fn ended(s: &mut TcpStream) -> bool {
    for _ in 0..4 {
        if ends(s).await {
            return true;
        }
    }
    false
}

/// Waits until industry sends `streams` and no more.
async fn left(run: &Run, streams: usize) {
    let gone = until(|| run.fake().streams() == streams);
    let gone = tokio::time::timeout(Duration::from_secs(30), gone).await;
    gone.expect("industry's stream stayed open");
}

#[tokio::test]
async fn a_stream_passes_piece_by_piece_and_ends_with_the_annexs() {
    let (run, cookie) = started().await;
    let live = |answer: Answer| run.fake().record("GET", "/v1/relay/green/live", answer);
    let event = Answer::of_annex(200, EVENTS, "data: 1\n\n").header("set-cookie", "a=b");
    live(event.clone().again(Duration::from_millis(300)));
    let (mut s, head) = stream(&run, &cookie, Some("acme")).await;
    assert!(head.starts_with("HTTP/1.1 200 "), "{head}");
    assert!(
        head.contains("content-type: text/event-stream\r\n"),
        "{head}"
    );
    assert!(head.contains("cache-control: no-store\r\n"), "{head}");
    assert!(
        head.contains("x-content-type-options: nosniff\r\n"),
        "{head}"
    );
    assert!(head.contains("default-src 'none'; sandbox\r\n"), "{head}");
    assert!(
        !head.contains("set-cookie") && !head.contains("x-industry"),
        "{head}"
    );
    // Each while the stream is open, as it came.
    for _ in 0..3 {
        assert_eq!(piece(&mut s).await, "9\r\ndata: 1\n\n\r\n");
    }
    // The browser goes, and industry's side is let go.
    assert_eq!(run.fake().streams(), 1);
    drop(s);
    left(&run, 0).await;

    live(event);
    let (mut s, _) = stream(&run, &cookie, Some("acme")).await;
    assert!(ends(&mut s).await);
    run.stop().await;
}

/// The page of a view that is open closes its stream when the person signs out or
/// the view does not open for them, and industry's side of it goes with it.
#[tokio::test]
async fn an_open_stream_ends_with_the_session_and_the_right() {
    let (run, cookie) = started().await;
    let quiet = Answer::of_annex(200, EVENTS, ": hello\n\n").left_open();
    run.fake().record("GET", "/v1/relay/green/live", quiet);
    let reads = |word: &str| {
        let answer = Answer::json(&json!({"reads": word}));
        run.fake().record("GET", "/v1/people/reads/acme", answer);
    };
    let (mut of_acme, _) = stream(&run, &cookie, Some("acme")).await;
    let (mut of_none, _) = stream(&run, &cookie, None).await;
    for s in [&mut of_acme, &mut of_none] {
        assert_eq!(piece(s).await, "9\r\n: hello\n\n\r\n");
    }
    // An open page stays open.
    assert!(!ends(&mut of_acme).await);
    assert_eq!(run.fake().streams(), 2);
    reads("no");
    assert!(ended(&mut of_acme).await);
    left(&run, 1).await;
    // The annex is on for the factory no more, or its views are not served.
    reads("yes");
    let (mut of_acme, _) = stream(&run, &cookie, Some("acme")).await;
    run.fake().record_annexes("beta");
    assert!(ended(&mut of_acme).await);
    // Industry cannot say it just now. The view hears that the stream is lost,
    // and may ask again.
    let known = |all: Answer| run.fake().record("GET", "/v1/known", all);
    let doubt = || {
        reads("unsure");
        known(super::through_industry::known(&["beta"]).seen("waiting 00000000000000aa"));
    };
    let doubts: [&dyn Fn(); 2] = [&doubt, &|| {
        let quiet = Answer::problem(500, "internal", "No.").odd();
        run.fake().record("GET", "/v1/annexes", quiet);
    }];
    for doubt in doubts {
        run.fake().record_annexes("acme");
        reads("yes");
        let (mut of_acme, _) = stream(&run, &cookie, Some("acme")).await;
        doubt();
        assert!(ended(&mut of_acme).await);
        let with = but(&cookie, "", &[("accept", EVENTS)]);
        let got = get(&run, "/relay/green/live", &with).await;
        said(&got, "down", 503, "industry is not answering");
    }
    // One of no factory asks for no factory, and for the annexes as the others.
    assert!(ended(&mut of_none).await);
    run.fake().record_annexes("acme");
    let (mut of_none, _) = stream(&run, &cookie, None).await;
    reads("no");
    run.sign_out(LANDING, &cookie).await;
    assert!(ended(&mut of_none).await);
    left(&run, 0).await;
    run.stop().await;
}

/// A stream that talks ends with the sign-out. A run that was held up proves
/// nothing, so it is tried again.
#[tokio::test]
async fn a_stream_that_talks_ends_with_the_sign_out() {
    let (run, _) = started().await;
    run.fake().record_annexes("acme");
    let talks = Answer::of_annex(200, EVENTS, "data: 1\n\n").again(Duration::from_millis(5));
    run.fake().record("GET", "/v1/relay/green/live", talks);
    let mut at_once = false;
    for _ in 0..5 {
        let cookie = run.sign_in(LANDING).await;
        let from = std::time::Instant::now();
        let (mut s, _) = stream(&run, &cookie, Some("acme")).await;
        // Past the first look, which is made at once.
        piece(&mut s).await;
        tokio::time::sleep(Duration::from_millis(500)).await;
        run.sign_out(LANDING, &cookie).await;
        assert!(ended(&mut s).await);
        at_once = from.elapsed() < Duration::from_secs(4);
        if at_once {
            break;
        }
    }
    assert!(at_once, "it ended late");
    run.stop().await;
}

/// How often industry was asked for `path`.
fn heard(run: &Run, path: &str) -> usize {
    let calls = run.fake().requests().into_iter();
    calls.filter(|call| call.path == path).count()
}

/// The page of a view stays open for who may read.
#[tokio::test]
async fn an_open_view_stays_open_for_its_reader() {
    let (run, cookie) = started().await;
    let quiet = Answer::of_annex(200, EVENTS, ": hello\n\n").left_open();
    run.fake().record("GET", "/v1/relay/green/live", quiet);
    let reads = |word: &str| {
        let answer = Answer::json(&json!({"reads": word}));
        run.fake().record("GET", "/v1/people/reads/acme", answer);
    };
    let gone = || {
        let gone = Answer::problem(500, "internal", "No.").odd();
        run.fake().record("GET", "/v1/annexes", gone);
    };
    let doubts: [(&str, &dyn Fn()); 2] = [
        ("/v1/people/reads/acme", &|| reads("unsure")),
        ("/v1/annexes", &gone),
    ];
    let (mut s, _) = stream(&run, &cookie, Some("acme")).await;
    for (path, doubt) in doubts {
        // One answer is lost, and the next is not, two times.
        for _ in 0..2 {
            let before = heard(&run, path);
            doubt();
            until(|| heard(&run, path) > before).await;
            reads("yes");
            run.fake().record_annexes("acme");
            until(|| heard(&run, path) > before + 1).await;
        }
    }
    assert!(!ends(&mut s).await);
    let before = heard(&run, "/v1/people/reads/acme");
    reads("unsure");
    assert!(ended(&mut s).await);
    assert_eq!(heard(&run, "/v1/people/reads/acme"), before + 2);
    run.stop().await;
}

/// A connection that asks the relay for `path` and hears nothing yet.
async fn asks(run: &Run, cookie: &str, path: &str) -> TcpStream {
    let mut s = TcpStream::connect(("127.0.0.1", run.port)).await.unwrap();
    let mut head = format!("GET {path} HTTP/1.1\r\nHost: {LANDING}\r\n");
    for (name, value) in own(cookie) {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    s.write_all(format!("{head}\r\n").as_bytes()).await.unwrap();
    s
}

/// Four writes of a login are under way at once, two of them with a large body,
/// and the next is told that nothing was done, before its body is there. Its
/// reads have places of their own, and so has everybody else.
#[tokio::test]
async fn a_login_has_four_writes_under_way_and_two_large_ones() {
    let (run, cookie) = started().await;
    let refused = async |length: (&str, &str)| {
        let s = begin_with(&run, &cookie, "POST", "", length).await;
        let got = tokio::time::timeout(Duration::from_secs(5), rest(s)).await;
        let got = got.expect("it waits for the body");
        assert!(got.starts_with("HTTP/1.1 429 "), "{got}");
        assert!(got.contains("x-industry-relay: refused"), "{got}");
        let why = "Too many of your presses are still under way. Nothing was done.";
        assert!(got.contains(why), "{got}");
    };
    let small = 64 << 10;
    let asked = || run.fake().requests().len();
    let mut under = Vec::new();
    for len in [small + 1, small + 1, small, small] {
        if under.len() == 2 {
            refused(("content-length", "65537")).await;
            // A body that names no length may be a large one.
            refused(("transfer-encoding", "chunked")).await;
        }
        let before = asked();
        under.push(begin(&run, &cookie, "POST", "", len).await);
        // Its look at the view, so it has its place.
        until(|| asked() == before + 2).await;
    }
    let before = asked();
    refused(("content-length", "65536")).await;
    refused(("content-length", "2")).await;
    assert_eq!(asked(), before, "industry was asked for it");
    assert_eq!(get(&run, "/relay/green/x", &own(&cookie)).await.status, 200);
    run.signs_in("person-2", &handle('b'));
    let other = run.sign_in(LANDING).await;
    let method = [
        ("x-industry-method", "POST"),
        ("x-industry-login", "person-2"),
    ];
    let with = but(&other, "x-industry-login", &method);
    let got = ask(run.port, LANDING, "POST", "/relay/green/x", &with).await;
    assert_eq!(got.status, 200, "{got:?}");
    // One that goes leaves its place.
    under.pop();
    let mut got = String::new();
    for _ in 0..200 {
        got = write(&run, &cookie, "POST", "{}").await;
        if got.starts_with("HTTP/1.1 200 ") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(got.starts_with("HTTP/1.1 200 "), "{got}");
    run.stop().await;
}

/// Thirty-two reads of a login are under way at once. The next is `down`, which
/// a view asks for again, and so is a stream that finds no place.
#[tokio::test]
async fn a_login_has_a_number_of_reads_and_of_streams() {
    let (run, cookie) = started().await;
    let never = Answer::never();
    run.fake().record("GET", "/v1/relay/green/never", never);
    let mut under = Vec::new();
    for n in 1..=32 {
        under.push(asks(&run, &cookie, "/relay/green/never").await);
        until(|| relayed(&run).len() == n).await;
    }
    let got = get(&run, "/relay/green/x", &own(&cookie)).await;
    said(&got, "down", 429, "too many of your calls are under way");
    let got = write(&run, &cookie, "POST", "{}").await;
    assert!(got.starts_with("HTTP/1.1 200 "), "{got}");
    let quiet = Answer::of_annex(200, EVENTS, ": hello\n\n").left_open();
    run.fake().record("GET", "/v1/relay/green/live", quiet);
    let mut open = Vec::new();
    for _ in 0..24 {
        let (s, head) = stream(&run, &cookie, Some("acme")).await;
        assert!(head.starts_with("HTTP/1.1 200 "), "{head}");
        open.push(s);
    }
    let with = but(&cookie, "", &[("accept", EVENTS)]);
    let got = get(&run, "/relay/green/live", &with);
    let got = tokio::time::timeout(Duration::from_secs(5), got).await;
    let got = got.expect("one more was opened");
    said(&got, "down", 429, "too many of your live streams are open");
    drop(under);
    open.pop();
    for _ in 0..200 {
        let (_, head) = stream(&run, &cookie, Some("acme")).await;
        let read = get(&run, "/relay/green/x", &own(&cookie)).await.status;
        if head.starts_with("HTTP/1.1 200 ") && read == 200 {
            drop(open);
            return run.stop().await;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("no place came free");
}

/// A call has its place until its answer has left, also when nobody reads it.
#[tokio::test]
async fn an_answer_that_nobody_reads_keeps_the_place_of_its_call() {
    let (run, cookie) = started().await;
    let large = format!("\"{}\"", "x".repeat((1 << 20) - 2));
    let large = Answer::of_annex(200, "application/json", large);
    run.fake().record("GET", "/v1/relay/green/large", large);
    let mut held = Vec::new();
    for _ in 0..32 {
        let mut s = asks(&run, &cookie, "/relay/green/large").await;
        let mut head = [0u8; 12];
        s.read_exact(&mut head).await.unwrap();
        assert_eq!(&head, b"HTTP/1.1 200");
        held.push(s);
    }
    let got = get(&run, "/relay/green/x", &own(&cookie)).await;
    said(&got, "down", 429, "too many of your calls are under way");
    drop(held);
    run.stop().await;
}

/// Many open streams ask industry as one does: once for each person and factory,
/// and once for each person about the annexes, at each look.
#[tokio::test]
async fn open_streams_share_their_looks() {
    let (run, cookie) = started().await;
    let quiet = Answer::of_annex(200, EVENTS, ": hello\n\n").left_open();
    run.fake().record("GET", "/v1/relay/green/live", quiet);
    run.signs_in("person-2", &handle('b'));
    let other = run.sign_in(LANDING).await;
    let mut open = Vec::new();
    for n in 0..20 {
        let who = if n % 2 == 0 { &cookie } else { &other };
        let factory = (n < 16).then_some("acme");
        open.push(stream(&run, who, factory).await.0);
    }
    let paths = ["/v1/people/reads/acme", "/v1/annexes"];
    let before = paths.map(|path| heard(&run, path));
    tokio::time::sleep(Duration::from_secs(11)).await;
    let asked = paths.map(|path| heard(&run, path));
    let looks = [0, 1].map(|n| asked[n] - before[n]);
    // Two or three looks in eleven seconds, for two people.
    assert!((4..=6).contains(&looks[0]), "{looks:?}");
    assert!((4..=6).contains(&looks[1]), "{looks:?}");
    for s in &mut open {
        assert_eq!(piece(s).await, "9\r\n: hello\n\n\r\n");
    }
    drop(open);
    run.stop().await;
}

/// `shell-relay.wire.js` and `page-press.wire.js` as the pages load them, in
/// Node, against the running program: what two framed views hear, and what the
/// page around them says.
#[tokio::test]
async fn the_pages_own_script_hears_each_answer() {
    let (run, cookie) = started().await;
    let of_green = |path: &str, answer: Answer| {
        for method in ["GET", "POST"] {
            let path = format!("/v1/relay/green/{path}");
            run.fake().record(method, &path, answer.clone());
        }
    };
    of_green(
        "conflict",
        Answer::of_annex(409, "application/problem+json", "{\"title\":\"Taken.\"}"),
    );
    of_green("text", Answer::of_annex(200, "text/plain", "words"));
    of_green("empty", Answer::of_annex(204, "", ""));
    for (word, status) in [
        ("refused", 404),
        ("down", 503),
        ("reload", 409),
        ("failed", 502),
    ] {
        of_green(word, Answer::relay_word(word, status));
    }
    of_green("odd", Answer::of_annex(200, "text/html", "<b>"));
    of_green("slow", Answer::relay_word("down", 504));
    of_green(
        "ends",
        Answer::of_annex(200, EVENTS, "event: a\ndata: 1\n\ndata: 2\n\n"),
    );
    let open = Answer::of_annex(200, EVENTS, "data: 1\n\n").left_open();
    run.fake().record("GET", "/v1/relay/blue/open", open);

    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/relay_page.mjs");
    let (port, sent) = (run.port.to_string(), cookie.clone());
    let out = tokio::task::spawn_blocking(move || {
        let args = [script.as_os_str(), OsStr::new(&port), OsStr::new(&sent)];
        node::run(Path::new("."), &args, "the page's relay over the program")
    });
    let Some(out) = out.await.expect("the runner died") else {
        run.stop().await;
        return;
    };
    let errors = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{errors}");
    let heard: Value = serde_json::from_slice(&out.stdout).expect("what was heard");

    let mut want = Vec::new();
    for annex in ANNEXES {
        for call in ["GET of?x=1", "PATCH of"] {
            want.push(
                json!([format!("{annex} {call}"), {"status": 200, "body": {"of": annex}}, ""]),
            );
        }
    }
    let late = "The annex did not answer in time, so it is not known whether this was done.";
    let unread =
        "The annex's answer cannot be passed on, so it is not known whether this was done.";
    let rows = [
        (
            "conflict",
            json!({"status": 409, "body": {"title": "Taken."}}),
            "",
        ),
        ("text", json!({"status": 200, "body": "words"}), ""),
        ("empty", json!({"status": 204, "body": null}), ""),
        ("refused", json!({"why": "refused"}), ""),
        ("down", json!({"why": "down"}), ""),
        ("reload", json!({"why": "reload"}), ""),
        ("failed", json!({"why": "failed"}), unread),
        ("odd", json!({"why": "failed"}), unread),
        ("slow", json!({"why": "down"}), late),
    ];
    let mut kept = "";
    for (path, got, of_a_write) in rows {
        want.push(json!([format!("green GET {path}"), got, kept]));
        if !of_a_write.is_empty() {
            kept = of_a_write;
        }
        want.push(json!([format!("green POST {path}"), got, kept]));
    }
    let named = "You are signed in as person-1 now, so nothing was posted. \
                 Load the page again to go on as person-1.";
    // What is not known stays on the page, before the words on a later write.
    let named = format!("{late} {named}");
    want.push(json!(["green POST of", {"why": "refused"}, named]));
    let both = json!([["a", "1"], ["message", "2"]]);
    want.push(json!(["green watch ends", {"events": both, "why": "lost"}, ""]));
    want.push(json!(["green watch refused", {"events": [], "why": "refused"}, ""]));
    want.push(json!(["green watch conflict", {"events": [], "why": "refused"}, ""]));
    want.push(json!(["blue watch open", {"events": [["message", "1"]], "why": "lost"}, ""]));
    // Signed out by now. The line on the page is the writes'.
    // The streams that were lost are not open again five seconds later.
    let stale = "A view on this page gets no more updates, so what it shows may be out of date. \
                 Load the page again.";
    let all = format!("{named} {stale}");
    want.push(json!(["green GET of", {"why": "refused"}, all]));
    let heard = heard.as_array().expect("a list");
    for (got, want) in heard.iter().zip(&want) {
        assert_eq!(got, want);
    }
    assert_eq!(heard.len(), want.len());
    let calls = relayed(&run);
    let for_acme = |c: &Seen| c.header("x-industry-factory") == Some("acme");
    assert!(calls.iter().all(for_acme), "{calls:?}");
    run.stop().await;
}
