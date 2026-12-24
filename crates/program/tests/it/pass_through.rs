//! N8: what is under `/host/` of a factory's own site is carried by the
//! program to endpoint 32 and back as it stands (the design's 2.5, 2.3), and
//! the calls that a program makes with a key of its own are refused. The
//! recording fake industry of N2a stands at `ui.sock` — it answers what it has
//! been shown and remembers every call — and the people come to the listener as
//! Caddy writes it. The words that came are the words that left, and the ones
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

/// What is asked under `/host/` goes on with its site, its query and the
/// caller's own headers, and with neither the program's headers nor a body.
#[tokio::test]
async fn a_call_under_host_reaches_industry_as_it_came() {
    let running = Running::start().await;
    running.fake.record(
        "GET",
        "/v1/public/host/bridge.json",
        Answer::json(&json!({"bridge": 1, "chat": null})).header("x-of-the-host", "word"),
    );
    let with: [(&str, &[u8]); 4] = [
        ("x-industry-person", b"person-1"),
        ("x-industry-viewer", b"window-1"),
        ("x-industry-obeya", b"key-of-the-caller"),
        // 0xE9 is é in Latin-1 and no start of a UTF-8 sequence.
        ("x-industry-note", b"caf\xe9"),
    ];
    let path = "/host/bridge.json?v=1";
    let got = ask(running.port, "acme.example", "GET", path, &with, b"a body").await;
    assert_eq!(got.status, 200);
    assert_eq!(got.body, Bytes::from(r#"{"bridge":1,"chat":null}"#));
    assert_eq!(got.header("x-of-the-host").as_deref(), Some("word"));
    let calls = running.public_calls();
    let [seen] = calls.as_slice() else {
        panic!("one call: {calls:?}");
    };
    assert_eq!(seen.method, "GET");
    assert_eq!(seen.path, "/v1/public/host/bridge.json");
    assert_eq!(seen.query.as_deref(), Some("v=1"));
    assert_eq!(seen.header("host"), Some("acme.example"));
    assert_eq!(seen.header("x-industry-obeya"), Some("key-of-the-caller"));
    assert_eq!(seen.header_bytes("x-industry-note"), Some(&b"caf\xe9"[..]));
    assert_eq!(seen.header("x-industry-person"), None);
    assert_eq!(seen.header("x-industry-viewer"), None);
    assert!(seen.header("x-request-id").is_some());
    assert!(seen.body.is_empty(), "{:?}", seen.body);
    running.stop().await;
}

/// The sites of the people, where no program is answered.
const SITES: [&str; 3] = ["industry.example", "chat.example", "acme-host.example"];

/// The calls of an annex and of a sender are refused on each of the people's
/// sites, in whatever way the path is written and by whatever method. The answer
/// comes before the body, says the same to everybody, and industry hears of
/// nothing.
#[tokio::test]
async fn an_annex_and_a_sender_are_refused_unread() {
    let running = Running::start().await;
    let methods = ["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"];
    for method in methods {
        let any = format!("{method} /v1/public");
        running.fake.record_prefix(&any, Answer::json(&json!({})));
    }
    let paths = [
        "/annex",
        "/annex/",
        "/annex/green",
        "/annex/green/",
        "/annex/green/take",
        "/annex/obeya/f/acme/ticket/3/act?room=1",
        "/ANNEX/green/take",
        "/Annex/Green/take/",
        "//annex/green/take",
        "/annex//green/take",
        "/annex/me%20mo/take",
        "/api/acme/messages",
        "/api/acme/messages/",
        "/api/acme/messages?wait=1",
        "/api/acme/messages/7",
        "/api/acme/messages/7/more",
        "/api/nobody/messages",
        "/api/%61cme/messages",
        "/API/acme/Messages",
        "//api//acme/messages",
    ];
    let mut first = None;
    for site in SITES {
        for method in methods {
            for path in paths {
                let at = format!("{method} {site}{path}");
                let mut stream = TcpStream::connect(("127.0.0.1", running.port))
                    .await
                    .expect("up");
                // The body that it names never comes.
                let head = format!(
                    "{method} {path} HTTP/1.1\r\nHost: {site}\r\n\
                     authorization: Bearer made-up-key\r\n\
                     x-industry-annex-key: made-up-key\r\n\
                     x-industry-session: made-up-session\r\n\
                     content-length: 5000\r\n\r\n"
                );
                stream.write_all(head.as_bytes()).await.expect("the head");
                let mut got = Vec::new();
                let end = stream.read_to_end(&mut got);
                let end = tokio::time::timeout(std::time::Duration::from_secs(5), end);
                end.await.expect("at once").expect("an answer");
                let got = String::from_utf8_lossy(&got).into_owned();
                let (head, body) = got.split_once("\r\n\r\n").expect("an answer");
                assert!(head.starts_with("HTTP/1.1 404 "), "{at}: {head}");
                if method == "HEAD" {
                    assert_eq!(body, "", "{at}");
                    continue;
                }
                assert_eq!(body, first.get_or_insert_with(|| body.to_owned()), "{at}");
            }
        }
    }
    let said: Value = serde_json::from_str(&first.expect("an answer")).expect("a problem");
    assert_eq!(
        said,
        json!({
            "type": "https://interface.tehas/problems/not-for-programs",
            "title": "Annexes and senders are not answered here. The proxy in front has to \
                      send their calls to industry itself. Nothing was done.",
            "status": 404,
        })
    );
    let asked = running.fake.requests();
    let asked: Vec<&str> = asked.iter().map(|call| call.path.as_str()).collect();
    assert_eq!(asked, ["/v1/hello"], "industry heard of a refused call");
    running.stop().await;
}

/// A path that only looks like one of those is a path of the site, and so is
/// what is under `/host/` where the site is no factory's own. Nothing goes on.
#[tokio::test]
async fn nothing_else_of_the_people_s_sites_goes_on() {
    let running = Running::start().await;
    let any = Answer::json(&json!({}));
    for method in ["GET", "POST"] {
        let prefix = format!("{method} /v1/public");
        running.fake.record_prefix(&prefix, any.clone());
    }
    for site in SITES {
        for path in [
            "/host",
            "/host/",
            "/host/bridge.json",
            "/host/ticket/5",
            "/annexes/green",
            "/annex-green/take",
            "/%61nnex/green/take",
            "/api/annex/green",
            "/api/messages",
            "/api/acme/message",
            "/api/acme/mess%61ges",
            "/factory/acme/messages",
            "/f/annex/t/5",
        ] {
            for method in ["GET", "POST"] {
                let got = ask(running.port, site, method, path, &[], &[]).await;
                hold_problem(
                    &got.line(),
                    501,
                    "not-implemented",
                    "the site's pages are not served yet",
                );
            }
        }
    }
    for path in ["/annex/%2e%2e/x", "/annex/../x", "/api/acme%2fmessages"] {
        let got = ask(running.port, "industry.example", "GET", path, &[], &[]).await;
        assert_eq!(got.status, 400, "{path}");
    }
    assert!(running.public_calls().is_empty());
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

/// A 404 of the route itself is the route's answer, not the program's:
/// 4xx pass to the person as they do everywhere (the design's 2.6). The
/// fake answers what it was not shown with exactly that.
#[tokio::test]
async fn a_404_of_the_route_passes_to_the_person() {
    let running = Running::start().await;
    let got = ask(
        running.port,
        "acme.example",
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
        "acme.example",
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

/// An `/api/<factory>/…` path that is not the senders' is no call of a
/// program, and it waits for the site's pages like any other path of it.
#[tokio::test]
async fn an_api_path_that_is_not_the_senders_waits_for_the_pages() {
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
        "the chat's lines are the pages' to bring"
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
        "/v1/public/host/stream",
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
        "acme.example",
        "GET",
        "/host/stream",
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

/// A `x-request-id` the caller brought rides as it came: the client
/// makes one when none came and never overwrites the caller's (the
/// design's 2.3).
#[tokio::test]
async fn a_brought_request_id_rides_as_it_came() {
    let running = Running::start().await;
    running.fake.record(
        "GET",
        "/v1/public/host/bridge.json",
        Answer::json(&json!({"bridge": 1})),
    );
    ask(
        running.port,
        "acme.example",
        "GET",
        "/host/bridge.json",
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
        "GET",
        "/v1/public/host/bridge.json",
        Answer::json(&json!({"bridge": 1})),
    );
    ask(
        running.port,
        "acme.example",
        "GET",
        "/host/bridge.json",
        &[
            ("x-industry-person", b"person-1"),
            ("x-industry-person", b"person-2"),
            ("x-industry-viewer", b"window-1"),
            ("x-industry-viewer", b"window-2"),
        ],
        &[],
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
        "GET",
        "/v1/public/host/bridge.json",
        Answer::json(&json!({"bridge": 1})),
    );
    ask(
        running.port,
        "acme.example",
        "GET",
        "/host/bridge.json",
        &[("X-Industry-Person", b"person-1")],
        &[],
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
