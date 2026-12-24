//! `proxy-status` is the word of industry's proxy about an answer of its own.
//! So no answer of the program has it, whether the program passes the answer on
//! or makes it.

use serde_json::json;
use tehas_interface_fake_industry::Answer;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::sessions::{Got, ask_with};
use super::through_industry::{CHAT, HOST, LANDING, Run, handle};
use super::{FakeIndustry, Started, hello};

const NAME: &str = "proxy-status";
const WORD: &str = "industry; error=http_request_denied";

/// Every way by which the program passes an answer on.
const PASSED: [(&str, &str, &str); 7] = [
    ("GET", LANDING, "/annex/memo/board"),
    ("POST", LANDING, "/annex/memo/take"),
    ("GET", LANDING, "/host/bridge.json"),
    ("GET", HOST, "/host/bridge.json"),
    ("GET", "acme.example", "/host/bridge.json"),
    ("POST", CHAT, "/api/acme/messages"),
    ("GET", CHAT, "/api/acme/messages/7"),
];

/// An answer with the header in three spellings, twice in one of them.
const HEADERS: &str = "HTTP/1.1 403 Forbidden\r\n\
    proxy-status: industry; error=http_request_denied\r\n\
    content-type: text/plain\r\n\
    Proxy-Status: industry; error=http_request_denied\r\n\
    Proxy-Status: another\r\n\
    PROXY-STATUS:\r\n\
    x-of-the-annex: proxy-status\r\n\
    content-length: 3\r\n\
    connection: close\r\n\r\nNo.";

/// An answer whose only one names somebody else.
const OF_ANOTHER: &str = "HTTP/1.1 403 Forbidden\r\n\
    Proxy-Status: proxy.example; error=http_request_denied\r\n\
    x-of-the-annex: proxy-status\r\n\
    content-length: 3\r\n\
    connection: close\r\n\r\nNo.";

/// A stream with the header before it, and after it beside another.
const TRAILERS: &str = "HTTP/1.1 200 OK\r\n\
    Proxy-Status: industry\r\n\
    content-type: text/event-stream\r\n\
    trailer: x-of-the-annex, Proxy-Status\r\n\
    transfer-encoding: chunked\r\n\
    connection: close\r\n\r\n\
    9\r\ndata: 1\n\n\r\n9\r\ndata: 2\n\n\r\n0\r\n\
    Proxy-Status: industry\r\n\
    x-of-the-annex: the end\r\n\
    PROXY-STATUS: another\r\n\r\n";

/// The same with nothing beside it there.
const TRAILER_ALONE: &str = "HTTP/1.1 200 OK\r\n\
    content-type: text/event-stream\r\n\
    trailer: Proxy-Status\r\n\
    transfer-encoding: chunked\r\n\
    connection: close\r\n\r\n\
    9\r\ndata: 1\n\n\r\n0\r\n\
    Proxy-Status: industry\r\n\r\n";

/// The same, and the one there names somebody else.
const TRAILER_OF_ANOTHER: &str = "HTTP/1.1 200 OK\r\n\
    content-type: text/event-stream\r\n\
    trailer: Proxy-Status\r\n\
    transfer-encoding: chunked\r\n\
    connection: close\r\n\r\n\
    9\r\ndata: 1\n\n\r\n0\r\n\
    Proxy-Status: proxy.example\r\n\r\n";

/// The program over an industry that writes `answer` for whatever is asked.
async fn over(answer: &'static str) -> Started {
    let hello = |port| hello(&format!("127.0.0.1:{port}"));
    Started::over(async |port| FakeIndustry::writing(hello(port), answer).await).await
}

/// The whole answer as it comes over the wire, to a caller that takes headers
/// after a body.
async fn wire(port: u16, (method, host, path): (&str, &str, &str)) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let call = format!(
        "{method} {path} HTTP/1.1\r\nHost: {host}\r\nTE: trailers\r\nContent-Length: 0\r\n\
         Connection: close\r\n\r\n"
    );
    stream.write_all(call.as_bytes()).await.unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.unwrap();
    answer
}

/// The names of the headers in `lines`, in small letters.
fn names(lines: &str) -> Vec<String> {
    let names = lines.lines().filter_map(|line| line.split_once(':'));
    names.map(|(name, _)| name.to_ascii_lowercase()).collect()
}

/// Before the body: in any letters, as often as it stands there and whatever it
/// says. The rest of the answer is industry's own.
#[tokio::test]
async fn an_answer_that_is_passed_on_has_it_in_no_header() {
    for written in [HEADERS, OF_ANOTHER] {
        let program = over(written).await;
        for at in PASSED {
            let answer = wire(program.port, at).await;
            let (head, body) = answer.split_once("\r\n\r\n").expect("a head");
            assert!(head.starts_with("HTTP/1.1 403 "), "{at:?}: {head}");
            assert!(
                !names(head).iter().any(|name| name == NAME),
                "{at:?}: {head}"
            );
            assert!(
                head.contains("x-of-the-annex: proxy-status"),
                "{at:?}: {head}"
            );
            assert_eq!(body, "No.", "{at:?}");
        }
        program.stop().await;
    }
}

/// After the body, of a stream as of any answer in pieces. What else stands
/// there goes on, and the body ends as it should when nothing does.
#[tokio::test]
async fn an_answer_that_is_passed_on_has_it_not_after_its_body() {
    for (written, body, after) in [
        (
            TRAILERS,
            "data: 1\n\ndata: 2\n\n",
            "x-of-the-annex: the end\r\n",
        ),
        (TRAILER_ALONE, "data: 1\n\n", ""),
        (TRAILER_OF_ANOTHER, "data: 1\n\n", ""),
    ] {
        let program = over(written).await;
        for at in PASSED {
            let answer = wire(program.port, at).await;
            let (head, rest) = answer.split_once("\r\n\r\n").expect("a head");
            assert!(
                !names(head).iter().any(|name| name == NAME),
                "{at:?}: {head}"
            );
            let (pieces, end) = rest.split_once("\r\n0\r\n").expect("an end");
            assert_eq!(end, format!("{after}\r\n"), "{at:?}");
            let said: String = pieces
                .split("\r\n")
                .filter(|p| p.contains("data"))
                .collect();
            assert_eq!(said, body, "{at:?}: {rest}");
        }
        program.stop().await;
    }
}

/// `answer` with the header, as industry might write it to any call.
fn marked(answer: Answer) -> Answer {
    answer.header(NAME, WORD).header("Proxy-Status", "another")
}

fn hold(got: &Got, status: u16, what: &str) {
    assert_eq!(got.status, status, "{what}: {}", got.body);
    assert_eq!(got.header(NAME), None, "{what}");
}

/// A signed-in person's 401 is read before it is passed on, and what the
/// program answers itself has headers of its own alone, whatever industry's
/// answer to it had.
#[tokio::test]
async fn no_answer_of_the_program_s_own_has_it() {
    let run = Run::with_milestones(&["acme"], &["acme"]).await;
    run.signs_in("person-1", &handle('a'));
    let cookie = run.sign_in(LANDING).await;
    let known = json!({
        "factories": ["acme"], "repos": {"acme": "example/acme"}, "endpoints": [],
    });
    let sentence = |status| marked(Answer::problem(status, "refused", "Not this one."));
    let get = async |path: &str| run.get(LANDING, path, Some(&cookie)).await;
    let put = |method: &str, path: &str, answer| run.fake().record(method, path, answer);
    put("GET", "/v1/known", marked(Answer::json(&known)));

    put("GET", "/v1/public/annex/memo/who", sentence(401));
    hold(&get("/annex/memo/who").await, 401, "a person's 401");
    put("GET", "/v1/public/annex/memo/who", sentence(502));
    hold(&get("/annex/memo/who").await, 503, "a failure");

    let data = "/v1/f/acme/milestones";
    put("GET", data, marked(Answer::json(&json!({}))));
    hold(&get("/factory/acme/milestones.json").await, 200, "data");
    put("GET", data, sentence(409));
    hold(
        &get("/factory/acme/milestones.json").await,
        409,
        "a refusal",
    );
    let events = marked(Answer::bytes(200, "text/event-stream", ": hello\n\n"));
    put("GET", "/v1/f/acme/ticket/42/events", events);
    hold(&get("/api/acme/ticket/42/events").await, 200, "events");

    let act = "/v1/f/acme/ticket/42/act";
    let with = [
        ("cookie", cookie.as_str()),
        ("origin", "http://industry.example"),
        ("content-type", "application/json"),
    ];
    let to = (LANDING, "POST", "/api/acme/ticket/42/act");
    for (answer, status) in [
        (marked(Answer::json(&json!({}))), 200),
        (sentence(403), 403),
        (sentence(502), 502),
    ] {
        put("POST", act, answer);
        let got = ask_with(run.port, to, &with, r#"{"kind":"start"}"#).await;
        hold(&got, status, "a press");
    }

    hold(&get("/health").await, 200, "the program's word");
    hold(&get("/").await, 200, "a page");
    hold(&get("/nowhere").await, 404, "no page");
    hold(&run.get(LANDING, "/", None).await, 200, "nobody");
    hold(&run.get("nobody.example", "/", None).await, 404, "no site");
    run.stop().await;
}
