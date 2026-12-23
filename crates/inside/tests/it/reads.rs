//! The reads whose answers are for a page's own script, 9 to 17 (ticket
//! #106): what each asks industry, that its answer comes back byte for
//! byte, how a refusal reaches the caller, and how the two streams go on.

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use bytes::Bytes;
use tehas_interface_fake_industry::{Answer, FakeIndustry, Frame};
use tehas_interface_inside::{Call, Error, Inside, PersonHandle, PublicRequest, Start};

use crate::caller;

const HANDLE: &str = "made-up-handle";
const WINDOW: &str = "w0123456789abcdef01234567";

/// Spaces and an order of keys that no writer of ours would give.
const WRITTEN: &str = "{ \"view\": 1.50,\n \"at\":null }";

/// A call with everything a call can carry.
fn full() -> Call {
    Call::with_request_id("r-1")
        .person(PersonHandle::new(HANDLE))
        .window(WINDOW)
}

/// One call: its label, its path, its query, and the call itself.
type Read<'a> = (
    &'static str,
    &'static str,
    Option<&'static str>,
    Pin<Box<dyn Future<Output = Result<Bytes, Error>> + Send + 'a>>,
);

/// Every call that answers JSON.
fn json_reads<'a>(inside: &'a Inside, call: &'a Call) -> Vec<Read<'a>> {
    let f = "acme-web";
    vec![
        (
            "9 factories",
            "/v1/factories",
            None,
            Box::pin(inside.factories(call)),
        ),
        (
            "10 milestones",
            "/v1/f/acme-web/milestones",
            None,
            Box::pin(inside.milestones(f, call)),
        ),
        (
            "11 releases",
            "/v1/f/acme-web/releases",
            None,
            Box::pin(inside.releases(f, call)),
        ),
        (
            "12 ticket",
            "/v1/f/acme-web/ticket/9",
            None,
            Box::pin(inside.ticket(f, 9, call)),
        ),
        (
            "14 lines",
            "/v1/f/acme-web/lines",
            Some("since=41"),
            Box::pin(inside.lines(f, Some(41), call)),
        ),
        (
            "14 lines",
            "/v1/f/acme-web/lines",
            None,
            Box::pin(inside.lines(f, None, call)),
        ),
        (
            "16 queue",
            "/v1/f/acme-web/queue",
            None,
            Box::pin(inside.queue(f, call)),
        ),
        (
            "17 waits",
            "/v1/f/acme-web/waits",
            None,
            Box::pin(inside.waits(f, call)),
        ),
    ]
}

#[tokio::test]
async fn each_read_asks_its_path_and_hands_on_what_industry_wrote() {
    for call in [full(), Call::none()] {
        let fake = FakeIndustry::start().await.expect("the fake binds");
        let inside = caller(&fake);
        for (label, path, query, asked) in json_reads(&inside, &call) {
            fake.record("GET", path, Answer::bytes(200, "application/json", WRITTEN));
            assert_eq!(asked.await.expect(label), WRITTEN, "{label}");
            let seen = fake.requests().pop().expect("the call was seen");
            assert_eq!((seen.method.as_str(), seen.path.as_str()), ("GET", path));
            assert_eq!(seen.query.as_deref(), query, "{label}");
            assert!(seen.body.is_empty(), "{label}");
            let person = call.person.is_some().then_some(HANDLE);
            assert_eq!(seen.header("x-industry-person"), person, "{label}");
            assert_eq!(seen.header("x-industry-viewer"), None, "{label}");
        }
    }
}

/// The reads that are for nobody in particular say nothing of a person,
/// whoever's call they are made with.
#[tokio::test]
async fn a_call_for_no_person_sends_none() {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    let _ = caller(&fake).status(&full()).await;
    let _ = caller(&fake).live(None, None, &full()).await;
    for seen in fake.requests() {
        assert_eq!(seen.header("x-industry-person"), None, "{}", seen.path);
        assert_eq!(seen.header("x-industry-viewer"), None, "{}", seen.path);
        assert_eq!(seen.header("x-request-id"), Some("r-1"));
    }
}

/// Each refusal the design's 2.6 names, with its body as it was written.
#[tokio::test]
async fn a_refusal_reaches_the_caller_with_its_body() {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    let inside = caller(&fake);
    let call = full();
    let written = |status: u16| {
        format!("{{\"type\": \"https://x/problems/why-{status}\",  \"title\": \"No.\"}}")
    };
    for status in [401, 403, 404, 409, 423, 429, 500, 501, 502, 503, 504] {
        let answer = Answer::bytes(status, "application/problem+json", written(status));
        fake.record_prefix("GET /v1/", answer);
        let mut refused: Vec<(&str, Error)> = Vec::new();
        for (label, _, _, asked) in json_reads(&inside, &call) {
            refused.push((label, asked.await.expect_err(label)));
        }
        let ticket = inside.ticket_events("acme-web", 9, None, &call).await;
        refused.push(("13 ticket events", ticket.expect_err("refused")));
        let events = inside.events("acme-web", None, None, &call).await;
        refused.push(("15 events", events.expect_err("refused")));
        for (label, refusal) in refused {
            let Error::Problem {
                status: got,
                kind,
                body,
                ..
            } = refusal
            else {
                panic!("{label}, {status}: {refusal:?}");
            };
            assert_eq!(got.as_u16(), status, "{label}");
            assert_eq!(kind, Some(format!("why-{status}")), "{label}");
            assert_eq!(body, written(status), "{label}");
        }
        fake.forget();
    }

    let gone = Answer::problem(401, "signed-out", "Sign in again.");
    fake.record_prefix("GET /v1/", gone);
    match inside.queue("acme-web", &call).await {
        Err(Error::SignedOut { body }) => {
            assert!(String::from_utf8_lossy(&body).contains("Sign in again."));
        }
        other => panic!("signed-out is its own answer, not {other:?}"),
    }
    fake.forget();

    // A 5xx that says nothing to a person is industry not answering.
    let untitled = r#"{"type":"https://x/problems/broke","title":" "}"#;
    let mut silent = vec![Answer::bytes(503, "text/plain", "down")];
    for status in [500, 502, 504] {
        silent.push(Answer::bytes(status, "text/plain", "down"));
        silent.push(Answer::bytes(status, "application/json", written(status)));
        silent.push(Answer::bytes(status, "application/problem+json", untitled));
    }
    for answer in silent {
        let said = format!("{answer:?}");
        fake.record("GET", "/v1/f/acme-web/queue", answer);
        let got = inside.queue("acme-web", &call).await;
        assert!(matches!(got, Err(Error::Quiet(_))), "{said}: {got:?}");
    }
}

/// Every call says its own number and name when its answer is not what the
/// endpoint answers, which is how the log tells one from another.
#[tokio::test]
async fn each_call_names_itself_in_its_error() {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    fake.record_prefix("GET /v1/", Answer::bytes(200, "text/plain", "no json"));
    let inside = caller(&fake);
    let call = Call::none();
    let odd = PublicRequest::new(hyper::Method::GET, "", "/host/x");
    let mut got = vec![
        ("1 hello", inside.hello(&call).await.err()),
        ("2 status", inside.status(&call).await.err()),
        ("3 usage", inside.usage(&call).await.err()),
        ("4 live", inside.live(None, None, &call).await.err()),
        ("5 known", inside.known(&call).await.err()),
        ("6 activity", inside.activity(&call).await.err()),
        ("8 line", inside.line(&call).await.err()),
        (
            "13 ticket events",
            inside.ticket_events("acme", 1, None, &call).await.err(),
        ),
        (
            "15 events",
            inside.events("acme", None, None, &call).await.err(),
        ),
        ("30 annexes", inside.annexes(&call).await.err()),
        ("32 public", inside.public(odd).await.err()),
    ];
    for (label, _, _, asked) in json_reads(&inside, &call) {
        got.push((label, asked.await.err()));
    }
    for (label, error) in got {
        match error {
            Some(Error::Answer { endpoint, .. }) => assert_eq!(endpoint, label),
            other => panic!("{label}: {other:?}"),
        }
    }
}

/// What is no plain name or number, or no header, never leaves, and a
/// person's handle is in no word about it.
#[tokio::test]
async fn what_a_path_or_a_header_cannot_carry_never_leaves() {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    let inside = caller(&fake);
    let call = Call::none();
    for name in ["", "..", "a/b", "acme?x=1", "acme%2f", "Acme", "-acme"] {
        assert!(inside.queue(name, &call).await.is_err(), "{name}");
        assert!(inside.ticket(name, 1, &call).await.is_err(), "{name}");
        assert!(
            inside.ticket_events(name, 1, None, &call).await.is_err(),
            "{name}"
        );
        assert!(
            inside.events(name, None, None, &call).await.is_err(),
            "{name}"
        );
    }
    assert!(inside.ticket("acme", 0, &call).await.is_err());
    assert!(inside.ticket_events("acme", 0, None, &call).await.is_err());
    for handle in ["", "secret-words\r\nx-more: 1"] {
        let call = Call::none().person(PersonHandle::new(handle));
        let refused = inside.queue("acme", &call).await.expect_err("no header");
        assert!(!format!("{refused} {refused:?}").contains("secret-words"));
    }
    assert!(fake.requests().is_empty(), "{:?}", fake.requests());
    assert_eq!(
        format!("{:?}", full().person),
        "Some(PersonHandle(..))",
        "a handle is not printed"
    );
}

fn line(id: &str, data: &str) -> Frame {
    Frame::Event {
        id: Some(id.to_owned()),
        event: Some("line".to_owned()),
        data: data.to_owned(),
    }
}

/// Both streams ask their path, with the person, the last id and, for the
/// chat's, the window and where to start.
#[tokio::test]
async fn each_stream_asks_its_path() {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    fake.record_prefix("GET /v1/", Answer::sse(&[]));
    let inside = caller(&fake);
    let (all, none) = (full(), Call::none());
    let f = "acme-web";
    for call in [&all, &none] {
        inside
            .ticket_events(f, 9, Some("7"), call)
            .await
            .expect("13");
        let seen = fake.requests().pop().expect("seen");
        assert_eq!(seen.path, "/v1/f/acme-web/ticket/9/events");
        assert_eq!(seen.query, None);
        assert_eq!(seen.header("accept"), Some("text/event-stream"));
        assert_eq!(seen.header("last-event-id"), Some("7"));
        let person = call.person.is_some().then_some(HANDLE);
        assert_eq!(seen.header("x-industry-person"), person);
        assert_eq!(seen.header("x-industry-viewer"), None, "13 has no window");

        for (start, query) in [
            (None, None),
            (Some(Start::Tail(500)), Some("tail=500")),
            (Some(Start::After(41)), Some("after=41")),
        ] {
            inside.events(f, start, None, call).await.expect("15");
            let seen = fake.requests().pop().expect("seen");
            assert_eq!(seen.path, "/v1/f/acme-web/events");
            assert_eq!(seen.query.as_deref(), query);
            assert_eq!(seen.header("accept"), Some("text/event-stream"));
            assert_eq!(seen.header("last-event-id"), None);
            assert_eq!(seen.header("x-industry-person"), person);
            let window = call.window.is_some().then_some(WINDOW);
            assert_eq!(seen.header("x-industry-viewer"), window);
        }
    }
}

/// An event is handed on while the stream is still open.
#[tokio::test]
async fn an_event_does_not_wait_for_the_next() {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    let open = Answer::sse(&[line("8", "{\"text\":\"one\"}")]).left_open();
    fake.record_prefix("GET /v1/", open);
    let inside = caller(&fake);
    let call = full();
    let chat = inside.events("acme", None, None, &call).await;
    let ticket = inside.ticket_events("acme", 9, None, &call).await;
    for mut stream in [chat.expect("15"), ticket.expect("13")] {
        let first = tokio::time::timeout(Duration::from_secs(10), stream.next()).await;
        let event = first.expect("in time").expect("no break").expect("one");
        assert_eq!(event.id.as_deref(), Some("8"));
        assert_eq!(event.event, "line");
        assert_eq!(event.data, "{\"text\":\"one\"}");
        let second = tokio::time::timeout(Duration::from_millis(50), stream.next()).await;
        assert!(second.is_err(), "the stream has nothing more yet");
    }
}

/// A stream that broke in the middle of an event goes on with that event:
/// it was not handed on, so the last id is the one before it.
#[tokio::test]
async fn a_broken_stream_goes_on_from_the_last_id() {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    let queue = Frame::Event {
        id: None,
        event: Some("queue".to_owned()),
        data: "{}".to_owned(),
    };
    let said = Answer::sse(&[line("8", "one"), queue]);
    let half = "id: 9\nevent: line\ndata: tw";
    let path = "/v1/f/acme/events";
    fake.record("GET", path, said.and_then_bytes(half).broken_off());
    let inside = caller(&fake);
    let call = full();
    let mut stream = inside
        .events("acme", None, Some("7"), &call)
        .await
        .expect("the stream opens");
    assert_eq!(stream.last_id(), Some("7"), "nothing came yet");
    let first = stream.next().await.expect("no break").expect("one");
    assert_eq!(
        (first.id.as_deref(), first.data.as_str()),
        (Some("8"), "one")
    );
    let second = stream.next().await.expect("no break").expect("two");
    assert_eq!((second.id, second.event.as_str()), (None, "queue"));
    let broke = stream.next().await;
    assert!(matches!(broke, Err(Error::Quiet(_))), "{broke:?}");
    assert_eq!(stream.next().await, Ok(None), "half an event is none");
    assert_eq!(stream.last_id(), Some("8"));

    fake.record("GET", path, Answer::sse(&[line("9", "two")]));
    let last = stream.last_id();
    let mut stream = inside
        .events("acme", None, last, &call)
        .await
        .expect("the stream opens again");
    let seen = fake.requests().pop().expect("seen");
    assert_eq!(seen.header("last-event-id"), Some("8"));
    let next = stream.next().await.expect("no break").expect("the rest");
    assert_eq!((next.id.as_deref(), next.data.as_str()), (Some("9"), "two"));
    assert_eq!(stream.next().await, Ok(None));
    assert_eq!(stream.last_id(), Some("9"));
}
