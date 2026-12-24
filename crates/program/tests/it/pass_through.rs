//! N8: the public routes industry keeps on the people's sites are
//! carried by the program to endpoint 32 and back as they stand (the
//! design's 2.5, 2.3): the senders' messages, everything under `/host/`
//! and everything under `/annex/<name>/`. The recording fake industry of
//! N2a stands at `ui.sock` — it answers what it has been shown and
//! remembers every call — and the people come to the listener as Caddy
//! writes it. The words that came are the words that left, and the ones
//! the program owns are gone from the way out.

use bytes::Bytes;
use serde_json::{Value, json};
use tehas_interface_fake_industry::{Answer, FakeIndustry, Frame, Seen};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpSocket, TcpStream};
use tokio::sync::oneshot;

use tehas_interface_program::{Error, run_from};

use super::{Answer as Line, hello, hold_problem, own_port, wait_for};

/// The `hello` of a whole release at `port`, as `hello` must name the
/// address and the program binds exactly what it says.
fn hello_at(port: u16) -> Value {
    hello(&format!("127.0.0.1:{port}"))
}

/// The program, run against a recording fake: the fake has been shown
/// its `hello` before the start, because on this socket the fake answers
/// what it was shown and nothing else.
struct Running {
    port: u16,
    _held: TcpSocket,
    fake: FakeIndustry,
    stop: Option<oneshot::Sender<()>>,
    life: Option<tokio::task::JoinHandle<Result<(), Error>>>,
}

impl Running {
    async fn start() -> Running {
        for _ in 0..3 {
            let (port, held) = own_port();
            let fake = FakeIndustry::start().await.expect("no fake ui.sock");
            fake.record("GET", "/v1/hello", Answer::json(&hello_at(port)));
            let (stop, stopped) = oneshot::channel();
            let path = fake.path().to_owned();
            let life = tokio::spawn(async move {
                run_from(&path, async move {
                    let _ = stopped.await;
                })
                .await
            });
            // The port opens after the `hello` round and the bind, and
            // the word on `/health` says the one who opened it is our
            // program.
            if wait_for(port).await && super::answers_our_health(port).await {
                return Running {
                    port,
                    _held: held,
                    fake,
                    stop: Some(stop),
                    life: Some(life),
                };
            }
            let _ = stop.send(());
            let _ = life.await;
        }
        panic!("the people's listener never opened");
    }

    /// The public calls the fake saw, in their order: the `hello` one is
    /// the start's, not the test's.
    fn public_calls(&self) -> Vec<Seen> {
        self.fake
            .requests()
            .into_iter()
            .filter(|seen| seen.path.starts_with("/v1/public"))
            .collect()
    }

    async fn stop(mut self) {
        let _ = self.stop.take().expect("already stopped").send(());
        let life = self.life.take().expect("already stopped");
        life.await
            .expect("the program died")
            .expect("the program stopped badly");
        self.fake.stop();
    }
}

/// One answer read whole: the status, the headers as the listener wrote
/// them, and the body as bytes — a public answer may be anything, and
/// this test reads what arrived rather than trusting its shape.
struct Answered {
    status: u16,
    headers: Vec<(String, String)>,
    body: Bytes,
}

impl Answered {
    fn header(&self, name: &str) -> Option<String> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.clone())
    }

    /// The answer as `hold_problem` reads one.
    fn line(&self) -> Line {
        Line {
            status: self.status,
            content_type: self.header("content-type").unwrap_or_default(),
            body: String::from_utf8_lossy(&self.body).into_owned(),
        }
    }
}

/// One request of the people's listener as Caddy writes it: raw
/// HTTP/1.1, its `Host` of the test's choosing, the named headers, a
/// body when the method brings one, closed at the answer.
async fn ask(
    port: u16,
    host: &str,
    method: &str,
    path: &str,
    with: &[(&str, &[u8])],
    body: &[u8],
) -> Answered {
    let mut stream = TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("no people's listener");
    // Bytes all the way down: a header value is bytes on the wire, and
    // the test writes the hard case too (a value that is no UTF-8).
    let mut request = format!("{method} {path} HTTP/1.1\r\nHost: {host}\r\n").into_bytes();
    for (name, value) in with {
        request.extend_from_slice(name.as_bytes());
        request.extend_from_slice(b": ");
        request.extend_from_slice(value);
        request.extend_from_slice(b"\r\n");
    }
    if !body.is_empty() {
        request.extend_from_slice(format!("content-length: {}\r\n", body.len()).as_bytes());
    }
    request.extend_from_slice(b"Connection: close\r\n\r\n");
    stream.write_all(&request).await.expect("no write");
    stream.write_all(body).await.expect("no body write");
    let mut bytes = Vec::new();
    stream.read_to_end(&mut bytes).await.expect("no read");
    let at = bytes
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("no end of headers");
    let head = String::from_utf8_lossy(&bytes[..at]).into_owned();
    let status: u16 = head
        .split_whitespace()
        .nth(1)
        .expect("no status line")
        .parse()
        .expect("no status code");
    let headers = head
        .lines()
        .skip(1)
        .filter_map(|line| {
            let (name, value) = line.split_once(':')?;
            Some((name.trim().to_ascii_lowercase(), value.trim().to_owned()))
        })
        .collect();
    Answered {
        status,
        headers,
        body: Bytes::from(bytes[at + 4..].to_vec()),
    }
}

/// The senders' message: the method, the path, the body and the caller's
/// own header ride to endpoint 32 whole, the headers the program
/// owns never pass, the request id is made, and the answer of the route
/// comes back as industry wrote it (the design's 2.3, 2.5, 2.6).
#[tokio::test]
async fn the_senders_message_reaches_industry_as_it_came() {
    let running = Running::start().await;
    running.fake.record(
        "POST",
        "/v1/public/api/acme/messages",
        Answer::bytes(201, "application/json", r#"{"id":"line-7"}"#),
    );
    let said = ask(
        running.port,
        "chat.example",
        "POST",
        "/api/acme/messages",
        &[
            ("content-type", b"application/json"),
            ("x-industry-person", b"person-1"),
            ("x-industry-viewer", b"window-1"),
            ("x-industry-obeya", b"key-of-the-caller"),
            // 0xE9 is é in Latin-1 and no start of a UTF-8 sequence:
            // a sender's bytes are the sender's, and ride whole.
            ("x-industry-note", b"caf\xe9"),
        ],
        br#"{"text":"the word"}"#,
    )
    .await;
    assert_eq!(said.status, 201, "the answer of the route is its own");
    assert_eq!(&said.body[..], &br#"{"id":"line-7"}"#[..]);
    assert_eq!(
        said.header("content-type").as_deref(),
        Some("application/json")
    );
    let seen = running
        .public_calls()
        .pop()
        .expect("the fake saw no public call");
    assert_eq!(seen.method, "POST");
    assert_eq!(seen.path, "/v1/public/api/acme/messages");
    assert_eq!(
        seen.header("host"),
        Some("chat.example"),
        "the route must read the origin it was written for"
    );
    assert_eq!(
        seen.header("x-industry-obeya"),
        Some("key-of-the-caller"),
        "the caller's own headers belong to the caller"
    );
    assert_eq!(
        seen.header("x-industry-person"),
        None,
        "the person is the program's to say"
    );
    assert_eq!(
        seen.header("x-industry-viewer"),
        None,
        "the window is the program's to say"
    );
    assert!(
        seen.header("x-request-id").is_some(),
        "every call comes with a request id"
    );
    assert_eq!(
        seen.header_bytes("x-industry-note"),
        Some(&b"caf\xe9"[..]),
        "a value that is no UTF-8 rides as its bytes and is not dropped"
    );
    assert_eq!(&seen.body[..], &br#"{"text":"the word"}"#[..]);
    running.stop().await;
}

/// The answer a sender takes away over `GET /api/<factory>/messages/<id>`
/// passes back as it came.
#[tokio::test]
async fn the_senders_own_answer_passes_back() {
    let running = Running::start().await;
    running.fake.record(
        "GET",
        "/v1/public/api/acme/messages/7",
        Answer::json(&json!({"line": 7, "says": "the word"})),
    );
    let got = ask(
        running.port,
        "chat.example",
        "GET",
        "/api/acme/messages/7",
        &[],
        &[],
    )
    .await;
    assert_eq!(got.status, 200);
    assert_eq!(got.body, Bytes::from(r#"{"line":7,"says":"the word"}"#));
    let seen = running.public_calls().pop().expect("no public call");
    assert_eq!(seen.path, "/v1/public/api/acme/messages/7");
    assert_eq!(seen.header("host"), Some("chat.example"));
    running.stop().await;
}

/// The bridge of the host: what is under `/host/` reaches industry with
/// its path and its origin whole (the design's 2.5).
#[tokio::test]
async fn the_host_bridge_reaches_industry() {
    let running = Running::start().await;
    running.fake.record(
        "GET",
        "/v1/public/host/bridge.json",
        Answer::json(&json!({"bridge": 1, "chat": null})),
    );
    let got = ask(
        running.port,
        "acme-host.example",
        "GET",
        "/host/bridge.json",
        &[],
        &[],
    )
    .await;
    assert_eq!(got.status, 200);
    assert_eq!(got.body, Bytes::from(r#"{"bridge":1,"chat":null}"#));
    let seen = running.public_calls().pop().expect("no public call");
    assert_eq!(seen.path, "/v1/public/host/bridge.json");
    assert_eq!(seen.header("host"), Some("acme-host.example"));
    running.stop().await;
}

/// A factory's own site has industry's `/host/` and nothing else: what a
/// `GET` under it asks goes there and comes back as it was written, and any
/// other request is a 404 that industry does not hear of.
#[tokio::test]
async fn a_factory_s_own_site_is_the_host_bridge_alone() {
    let running = Running::start().await;
    let site = "acme.example";
    let to = "http://industry.example/f/acme/t/5";
    let bridge = "{ \"version\":1,\n \"menu\": [] }";
    let answer = Answer::bytes(200, "application/json", bridge);
    let answer = answer.header("cache-control", "no-store");
    running
        .fake
        .record("GET", "/v1/public/host/bridge.json", answer);
    for path in ["/host/ticket/5", "/host/obeya/ticket/5"] {
        let answer = Answer::bytes(303, "text/plain", "").header("location", to);
        running
            .fake
            .record("GET", &format!("/v1/public{path}"), answer);
    }
    let get = async |path: &str| ask(running.port, site, "GET", path, &[], &[]).await;

    let got = get("/host/bridge.json").await;
    assert_eq!((got.status, &got.body[..]), (200, bridge.as_bytes()));
    assert_eq!(got.header("cache-control").as_deref(), Some("no-store"));
    for path in ["/host/ticket/5", "/host/obeya/ticket/5"] {
        let got = get(path).await;
        assert_eq!(got.status, 303, "{path}");
        assert_eq!(got.header("location").as_deref(), Some(to), "{path}");
    }
    let calls = running.public_calls();
    assert_eq!(calls.len(), 3);
    assert!(calls.iter().all(|c| c.header("host") == Some(site)));

    for (method, path) in [
        ("GET", "/"),
        ("GET", "/host"),
        ("GET", "/host/"),
        ("GET", "/health"),
        ("POST", "/health"),
        ("OPTIONS", "/health"),
        ("GET", "/chat.css"),
        ("GET", "/auth/signin"),
        ("GET", "/usage.json"),
        ("GET", "/annex/obeya/board"),
        ("GET", "/api/acme/messages/7"),
        ("POST", "/api/acme/messages"),
        ("POST", "/host/bridge.json"),
        ("HEAD", "/host/bridge.json"),
    ] {
        let got = ask(running.port, site, method, path, &[], &[]).await;
        assert_eq!(got.status, 404, "{method} {path}");
        assert_eq!(got.header("set-cookie"), None, "{method} {path}");
    }
    assert_eq!(running.public_calls().len(), 3, "no other request went on");
    // Elsewhere `/health` still names its methods.
    let got = ask(
        running.port,
        "industry.example",
        "POST",
        "/health",
        &[],
        &[],
    )
    .await;
    assert_eq!(got.status, 405);
    assert_eq!(got.header("allow").as_deref(), Some("GET,HEAD"));
    running.stop().await;
}

/// Obeya's words: method, path, query and body all ride, and a header
/// the route puts on its answer rides back (the design's 2.5).
#[tokio::test]
async fn the_obeya_words_reach_industry_with_their_query() {
    let running = Running::start().await;
    running.fake.record(
        "POST",
        "/v1/public/annex/obeya/f/acme/ticket/3/act",
        Answer::json(&json!({"state": "done"})).header("x-obeya-kind", "board"),
    );
    let got = ask(
        running.port,
        "industry.example",
        "POST",
        "/annex/obeya/f/acme/ticket/3/act?room=1",
        &[("content-type", b"application/json")],
        br#"{"close":true}"#,
    )
    .await;
    assert_eq!(got.status, 200);
    assert_eq!(got.body, Bytes::from(r#"{"state":"done"}"#));
    assert_eq!(got.header("x-obeya-kind").as_deref(), Some("board"));
    let seen = running.public_calls().pop().expect("no public call");
    assert_eq!(seen.method, "POST");
    assert_eq!(seen.path, "/v1/public/annex/obeya/f/acme/ticket/3/act");
    assert_eq!(seen.query.as_deref(), Some("room=1"));
    assert_eq!(&seen.body[..], &br#"{"close":true}"#[..]);
    running.stop().await;
}

/// A 404 of the route itself is the route's answer, not the program's:
/// 4xx pass to the person as they do everywhere (the design's 2.6). The
/// fake answers what it was not shown with exactly that.
#[tokio::test]
async fn a_404_of_the_route_passes_to_the_person() {
    let running = Running::start().await;
    let got = ask(
        running.port,
        "acme-host.example",
        "GET",
        "/host/nowhere.json",
        &[],
        &[],
    )
    .await;
    assert_eq!(got.status, 404);
    assert_eq!(
        got.header("content-type").as_deref(),
        Some("application/problem+json"),
        "the route's own problem, the one shape"
    );
    running.stop().await;
}

/// Industry answering 5xx is the quiet, and the quiet is the 503 line:
/// no half answer of industry reaches a person (the design's 2.6).
#[tokio::test]
async fn a_quiet_industry_answers_the_503_line() {
    let running = Running::start().await;
    running.fake.record(
        "GET",
        "/v1/public/host/sick.json",
        Answer::bytes(500, "text/plain", "industry is ill"),
    );
    let got = ask(
        running.port,
        "acme-host.example",
        "GET",
        "/host/sick.json",
        &[],
        &[],
    )
    .await;
    hold_problem(
        &got.line(),
        503,
        "not-answering",
        "industry is not answering",
    );
    running.stop().await;
}

/// `/health` is not passed: the program answers it of its own while
/// `hello` answered, whatever the route table says about the way (the
/// design's 2.5).
#[tokio::test]
async fn health_is_answered_by_the_program_itself() {
    let running = Running::start().await;
    running.fake.record_prefix(
        "GET /v1/public/health",
        Answer::json(&json!({"from": "industry"})),
    );
    let got = ask(running.port, "chat.example", "GET", "/health", &[], &[]).await;
    assert_eq!(got.status, 200);
    assert_eq!(
        got.header("content-type").as_deref(),
        Some("text/plain; charset=utf-8")
    );
    assert_eq!(&got.body[..], &b"ok"[..]);
    assert!(
        running.public_calls().is_empty(),
        "the health word never rides to industry"
    );
    running.stop().await;
}

/// The `Host` is judged first, as always: a public path under a Host
/// that is nobody's origin is no route, and nothing of a site rides
/// along (the design's 1).
#[tokio::test]
async fn no_public_route_rides_a_stranger_s_host() {
    let running = Running::start().await;
    let got = ask(
        running.port,
        "nobody.example",
        "GET",
        "/host/bridge.json",
        &[],
        &[],
    )
    .await;
    hold_problem(
        &got.line(),
        404,
        "no-site",
        "no site of this listener answers that Host",
    );
    assert!(
        running.public_calls().is_empty(),
        "a stranger's call never reaches industry"
    );
    running.stop().await;
}

/// The family is the family: an `/api/<factory>/…` path that is not one
/// of the senders' two is none of the pass-through's, and it waits for
/// the site's pages like any other path of it.
#[tokio::test]
async fn an_api_path_outside_the_family_still_waits() {
    let running = Running::start().await;
    let got = ask(
        running.port,
        "chat.example",
        "GET",
        "/api/acme/lines",
        &[],
        &[],
    )
    .await;
    hold_problem(
        &got.line(),
        501,
        "not-implemented",
        "the site's pages are not served yet",
    );
    assert!(
        running.public_calls().is_empty(),
        "the chat's lines are the pages' to bring, not the family's"
    );
    running.stop().await;
}

/// A streamed answer of the route arrives whole: the person reads the
/// same bytes (the design's 2.5). What this test cannot see is the
/// manner: the fake answers from one buffered `Full`, so chunk-by-chunk
/// versus buffered is not distinguished here — the streaming is the
/// code's own (the answer body forwards frames as they are polled) and
/// the pin waits for a chunked answer in the fake (pile, N2b).
#[tokio::test]
async fn a_streamed_answer_arrives_whole() {
    let running = Running::start().await;
    running.fake.record(
        "GET",
        "/v1/public/annex/obeya/board/stream",
        Answer::sse(&[
            Frame::Event {
                id: None,
                event: Some("board".to_owned()),
                data: "tick 1".to_owned(),
            },
            Frame::Comment("keep-alive".to_owned()),
            Frame::Event {
                id: None,
                event: Some("board".to_owned()),
                data: "tick 2".to_owned(),
            },
        ]),
    );
    let got = ask(
        running.port,
        "industry.example",
        "GET",
        "/annex/obeya/board/stream",
        &[],
        &[],
    )
    .await;
    assert_eq!(got.status, 200);
    assert_eq!(
        got.header("content-type").as_deref(),
        Some("text/event-stream")
    );
    let text = String::from_utf8_lossy(&got.body).into_owned();
    assert!(text.contains("event: board\ndata: tick 1"), "{text}");
    assert!(text.contains(":keep-alive"), "{text}");
    assert!(text.contains("event: board\ndata: tick 2"), "{text}");
    running.stop().await;
}

/// Every annex's calls pass on under its own name, with its key and its
/// session. The program knows no annex: whose key it is, industry says.
#[tokio::test]
async fn each_annex_s_calls_pass_on_by_its_name() {
    let running = Running::start().await;
    let longest = "a".repeat(63);
    for name in ["obeya", "memo", "memo-2", "7", &longest] {
        let path = format!("/annex/{name}/take");
        let answer = Answer::json(&json!({"session": name})).header("x-industry-apis", "door=2.0");
        running
            .fake
            .record("POST", &format!("/v1/public{path}"), answer);
        let with: [(&str, &[u8]); 4] = [
            ("x-industry-annex", name.as_bytes()),
            ("x-industry-annex-key", b"made-up-key"),
            ("x-industry-session", b"made-up-session"),
            ("x-industry-person", b"made-up-handle"),
        ];
        let body = br#"{"code":"c","verifier":"v"}"#;
        let got = ask(running.port, "industry.example", "POST", &path, &with, body).await;
        assert_eq!(got.status, 200, "{name}");
        assert_eq!(got.body, Bytes::from(json!({"session": name}).to_string()));
        assert_eq!(got.header("x-industry-apis").as_deref(), Some("door=2.0"));
        let seen = running.public_calls().pop().expect("no public call");
        assert_eq!(seen.path, format!("/v1/public{path}"));
        assert_eq!(&seen.body[..], &body[..]);
        for (header, value) in &with[..3] {
            assert_eq!(seen.header_bytes(header), Some(*value), "{name}");
        }
        assert_eq!(seen.header("x-industry-person"), None);
    }
    running.stop().await;
}

/// A name of another shape than an annex's is no public route, and industry is not asked.
#[tokio::test]
async fn an_annex_s_name_of_another_shape_passes_nothing_on() {
    let running = Running::start().await;
    let long = "a".repeat(64);
    for name in [
        "", "Memo", "me_mo", "me.mo", "-memo", "memo-", "me%20mo", "me;mo", &long,
    ] {
        let path = format!("/annex/{name}/take");
        let got = ask(running.port, "industry.example", "POST", &path, &[], b"{}").await;
        hold_problem(
            &got.line(),
            501,
            "not-implemented",
            "the site's pages are not served yet",
        );
    }
    assert!(running.public_calls().is_empty());
    running.stop().await;
}

/// Industry answers an annex's calls on the landing site alone, so no other
/// site passes them on, whoever asks and by whatever method.
#[tokio::test]
async fn another_site_passes_no_annex_s_call_on() {
    let running = Running::start().await;
    let path = "/annex/memo/who";
    let answer = Answer::json(&json!({"login": "person-1"}));
    for method in ["GET", "POST"] {
        running
            .fake
            .record(method, &format!("/v1/public{path}"), answer.clone());
        for (host, status) in [
            ("chat.example", 501),
            ("acme-host.example", 501),
            ("acme.example", 404),
            ("green-view.example", 404),
        ] {
            let got = ask(running.port, host, method, path, &[], &[]).await;
            assert_eq!(got.status, status, "{method} {host}");
        }
        assert!(running.public_calls().is_empty(), "{method}");
    }
    let got = ask(running.port, "industry.example", "GET", path, &[], &[]).await;
    assert_eq!(got.status, 200);
    running.stop().await;
}

/// The bare prefixes carry no route: `/host/` and `/annex/<name>/` are
/// nobody's words, and stand with the site's pages, which are not served
/// yet — the 501, and no public call (the design's 2.5: the family is
/// `/host/*` and `/annex/<name>/*`, below the head).
#[tokio::test]
async fn the_bare_prefixes_stand_with_the_site() {
    let running = Running::start().await;
    for (host, path) in [
        ("acme-host.example", "/host/"),
        ("industry.example", "/annex/obeya/"),
        ("industry.example", "/annex/memo/"),
        ("industry.example", "/annex/memo"),
    ] {
        let got = ask(running.port, host, "GET", path, &[], &[]).await;
        hold_problem(
            &got.line(),
            501,
            "not-implemented",
            "the site's pages are not served yet",
        );
    }
    assert!(
        running.public_calls().is_empty(),
        "the bare head of a prefix is no route to carry"
    );
    running.stop().await;
}

/// A `x-request-id` the caller brought rides as it came: the client
/// makes one when none came and never overwrites the caller's (the
/// design's 2.3).
#[tokio::test]
async fn a_brought_request_id_rides_as_it_came() {
    let running = Running::start().await;
    running.fake.record(
        "GET",
        "/v1/public/api/acme/messages/7",
        Answer::json(&json!({"line": 7})),
    );
    ask(
        running.port,
        "chat.example",
        "GET",
        "/api/acme/messages/7",
        &[("x-request-id", b"r-7")],
        &[],
    )
    .await;
    let seen = running
        .public_calls()
        .pop()
        .expect("the fake saw no public call");
    assert_eq!(
        seen.header("x-request-id"),
        Some("r-7"),
        "the caller's own id, word for word"
    );
    let n = seen
        .headers
        .iter()
        .filter(|(name, _)| name == "x-request-id")
        .count();
    assert_eq!(n, 1, "brought once, sent once");
    running.stop().await;
}

/// Every line of a repeated owned header is dropped, not the first
/// alone: the map hands each occurrence to the rule, and a second line
/// cannot smuggle the person past the first (the design's 2.3). The
/// fake sees neither name, in any count.
#[tokio::test]
async fn every_line_of_a_repeated_owned_header_is_dropped() {
    let running = Running::start().await;
    running.fake.record(
        "POST",
        "/v1/public/api/acme/messages",
        Answer::bytes(201, "application/json", "{}"),
    );
    ask(
        running.port,
        "chat.example",
        "POST",
        "/api/acme/messages",
        &[
            ("x-industry-person", b"person-1"),
            ("x-industry-person", b"person-2"),
            ("x-industry-viewer", b"window-1"),
            ("x-industry-viewer", b"window-2"),
        ],
        b"{}",
    )
    .await;
    let seen = running
        .public_calls()
        .pop()
        .expect("the fake saw no public call");
    assert_eq!(
        seen.headers
            .iter()
            .filter(|(name, _)| name == "x-industry-person")
            .count(),
        0,
        "two lines of the person are two lines dropped"
    );
    assert_eq!(
        seen.headers
            .iter()
            .filter(|(name, _)| name == "x-industry-viewer")
            .count(),
        0,
        "two lines of the window are two lines dropped"
    );
    running.stop().await;
}

/// The rule of the two owned headers reads names without regard to
/// case: `X-Industry-Person` is as owned as its lowercase self (the
/// design's 2.3). At this edge hyper lowercases what arrived, and the
/// client's own check is case-blind twice over.
#[tokio::test]
async fn an_owned_header_named_in_another_casing_never_passes() {
    let running = Running::start().await;
    running.fake.record(
        "POST",
        "/v1/public/api/acme/messages",
        Answer::bytes(201, "application/json", "{}"),
    );
    ask(
        running.port,
        "chat.example",
        "POST",
        "/api/acme/messages",
        &[("X-Industry-Person", b"person-1")],
        b"{}",
    )
    .await;
    let seen = running
        .public_calls()
        .pop()
        .expect("the fake saw no public call");
    assert_eq!(
        seen.header("x-industry-person"),
        None,
        "the casing a caller writes is not a door"
    );
    running.stop().await;
}
