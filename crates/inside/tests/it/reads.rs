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

/// Spaces and an order of keys that no writer of ours would give, and good lines of
/// a chat too.
const WRITTEN: &str = "[ { \"view\": 1.50,\n \"seq\":42 }]";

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
            Box::pin(async { Ok(inside.factories(call).await?.0) }),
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
            Some("after=41"),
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
            let got = asked.await.expect(label);
            // Of the milestones nobody gets what `nobody` holds.
            if call.person.is_some() || label != "10 milestones" {
                assert_eq!(got, WRITTEN, "{label}");
            }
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

/// One call of [`of_all`]: its number and name, its path, and whether it had an
/// answer.
type OfAll<'a> = (
    &'static str,
    &'static str,
    Pin<Box<dyn Future<Output = Result<(), Error>> + Send + 'a>>,
);

/// Every call whose answer is made of all factories.
fn of_all<'a>(inside: &'a Inside, call: &'a Call) -> Vec<OfAll<'a>> {
    macro_rules! row {
        ($label:literal, $path:literal, $name:ident($($with:expr),*)) => {{
            let asked = async move { inside.$name($($with),*).await.map(drop) };
            ($label, $path, Box::pin(asked) as Pin<Box<dyn Future<Output = _> + Send>>)
        }};
    }
    vec![
        row!("2 status", "/v1/status", status(call)),
        row!("3 usage", "/v1/usage", usage(call)),
        row!("4 live", "/v1/live", live(None, None, call)),
        row!("5 known", "/v1/known", known(call)),
        row!("6 activity", "/v1/activity", activity(call)),
        row!("8 line", "/v1/line", line(call)),
        row!("9 factories", "/v1/factories", factories(call)),
        row!("30 annexes", "/v1/annexes", annexes(call)),
        row!("30 annexes", "/v1/annexes", annexes_at_once(call)),
    ]
}

/// The good answers of those calls.
fn answers_of_all() -> Vec<(&'static str, Answer)> {
    let json = |text: &str| Answer::bytes(200, "application/json", text.to_owned());
    let usage = r#"{"at":"2026-11-01T10:00:00Z","live_at":null,"behind_bytes":0,
        "in_flight":null,"last_5m":[],"hours":[],"days":[],"unreadable":0,"first_error":null}"#;
    vec![
        ("/v1/status", json(r#"{"api":2,"at":0,"pools":[]}"#)),
        ("/v1/usage", json(usage)),
        ("/v1/live", Answer::sse(&[])),
        (
            "/v1/known",
            json(r#"{"factories":[],"repos":{},"endpoints":[]}"#),
        ),
        ("/v1/activity", json("[]")),
        ("/v1/line", json(r#"{"head":"","columns":[],"rows":[]}"#)),
        ("/v1/factories", json("[]")),
        ("/v1/annexes", json(r#"{"annexes":[]}"#)),
    ]
}

/// What is made of all factories is asked for the person of the call, and for
/// nobody when it has none.
#[tokio::test]
async fn what_is_of_all_factories_is_asked_for_the_person() {
    for call in [full(), Call::none()] {
        let fake = FakeIndustry::start().await.expect("the fake binds");
        for (path, answer) in answers_of_all() {
            fake.record("GET", path, answer);
        }
        let inside = caller(&fake);
        for (label, path, asked) in of_all(&inside, &call) {
            asked.await.expect(label);
            let seen = fake.requests().pop().expect("the call was seen");
            assert_eq!(seen.path, path);
            let person = call.person.is_some().then_some(HANDLE);
            assert_eq!(seen.header("x-industry-person"), person, "{label}");
            assert_eq!(seen.header("x-industry-viewer"), None, "{label}");
        }
        // The first call of all is for nobody, whoever's call it is made with.
        let _ = inside.hello(&call).await;
        let seen = fake.requests().pop().expect("the call was seen");
        assert_eq!(seen.header("x-industry-person"), None);
    }
}

/// An answer that does not say by which rights it was made is none.
#[tokio::test]
async fn an_answer_of_all_factories_that_names_no_rights_is_none() {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    let inside = caller(&fake);
    let call = full();
    let says: [fn(Answer) -> Answer; 4] = [
        Answer::says_no_rights,
        |a| a.seen("whole"),
        |a| a.seen("some 3f2a9c01d4e5b677"),
        |a| {
            a.seen("whole 3f2a9c01d4e5b677")
                .seen("whole 3f2a9c01d4e5b678")
        },
    ];
    for says in says {
        for (path, answer) in answers_of_all() {
            fake.record("GET", path, says(answer).odd());
        }
        for (label, _, asked) in of_all(&inside, &call) {
            let got = asked.await;
            let is = matches!(&got, Err(Error::Answer { endpoint, .. }) if *endpoint == label);
            assert!(is, "{label}: {got:?}");
        }
    }
    // Of a refusal nothing is asked, and what was not read yet is none.
    fake.record("GET", "/v1/usage", Answer::not_read_yet());
    let (read, seen) = inside.usage(&call).await.expect("it says so");
    assert!(read.last.is_none() && seen.is_none());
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

    // That there is no such call says nothing of what was asked for.
    for (status, kind) in [(404, "no-such-call"), (405, "no-such-call"), (405, "x")] {
        let answer = Answer::problem(status, kind, "There is no such call.");
        fake.record_prefix("GET /v1/", answer);
        let mut wrong: Vec<(&str, Error)> = Vec::new();
        for (label, _, _, asked) in json_reads(&inside, &call) {
            wrong.push((label, asked.await.expect_err(label)));
        }
        let ticket = inside.ticket_events("acme-web", 9, None, &call).await;
        wrong.push(("13 ticket events", ticket.expect_err("refused")));
        let events = inside.events("acme-web", None, None, &call).await;
        wrong.push(("15 events", events.expect_err("refused")));
        for (label, why) in wrong {
            let is = matches!(&why, Error::Answer { endpoint, .. } if *endpoint == label);
            assert!(is, "{label}, {status} {kind}: {why:?}");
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
        fake.record("GET", "/v1/f/acme-web/queue", answer.odd());
        let got = inside.queue("acme-web", &call).await;
        assert!(matches!(got, Err(Error::Quiet(_))), "{said}: {got:?}");
    }
}

/// An answer with a line that does not come after the one named, or whose number
/// does not read, is none, whichever of its lines that is. Any other goes on as it
/// was written.
#[tokio::test]
async fn lines_that_do_not_come_after_the_one_named_are_no_answer() {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    let inside = caller(&fake);
    let call = full();
    for (after, body, good) in [
        (Some(41), r#"[{"seq":1,"line":{}},{"seq":42}]"#, false),
        (Some(41), r#"[{"seq":41}]"#, false),
        (Some(41), r#"[{"seq":42},{"seq":7}]"#, false),
        (Some(41), r#"[{"seq":1},{"seq":42.5}]"#, false),
        (Some(41), r#"[{"seq":42},{"seq":"43"}]"#, false),
        (Some(41), r#"[{"seq":42},{"seq":-1}]"#, false),
        (Some(41), r#"[{"seq":42},{"seq":null}]"#, false),
        (Some(41), r#"[{"seq":42},{"line":{}}]"#, false),
        (Some(41), r#"{"lines":[]}"#, false),
        (Some(41), r#"[ {"seq":42,"later":1.50}]"#, true),
        (Some(41), "[]", true),
        (Some(0), r#"[{"seq":1}]"#, true),
        (None, r#"[{"seq":1}]"#, true),
    ] {
        let answer = Answer::bytes(200, "application/json", body);
        fake.record("GET", "/v1/f/acme-web/lines", answer);
        match inside.lines("acme-web", after, &call).await {
            Ok(got) => assert!(good && got == body, "{after:?} {body}"),
            Err(Error::Answer { endpoint, .. }) => {
                assert!(!good && endpoint == "14 lines", "{after:?} {body}");
            }
            other => panic!("{after:?} {body}: {other:?}"),
        }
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

/// What the fake sends later comes to every stream of that path that is open, in
/// its order, and to no other.
#[tokio::test]
async fn an_event_that_comes_later_reaches_each_open_stream() {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    let open = Answer::sse(&[line("8", "one")]).left_open();
    fake.record_prefix("GET /v1/", open);
    let inside = caller(&fake);
    let call = full();
    let chat = async |factory: &str| {
        let stream = inside.events(factory, None, None, &call).await;
        stream.expect("a stream")
    };
    let mut streams = [chat("acme").await, chat("acme").await];
    let mut other = chat("beta").await;
    let path = "/v1/f/acme/events";
    assert_eq!(fake.send(path, &[line("9", "two"), line("10", "three")]), 2);
    for stream in &mut streams {
        for id in ["8", "9", "10"] {
            let next = tokio::time::timeout(Duration::from_secs(10), stream.next()).await;
            let event = next.expect("in time").expect("no break").expect("one");
            assert_eq!(event.id.as_deref(), Some(id));
        }
    }
    let first = other.next().await.expect("no break").expect("one");
    assert_eq!(first.id.as_deref(), Some("8"));
    let more = tokio::time::timeout(Duration::from_millis(50), other.next()).await;
    assert!(more.is_err(), "beta has nothing more");
    assert_eq!(fake.send("/v1/f/none/events", &[line("9", "two")]), 0);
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
