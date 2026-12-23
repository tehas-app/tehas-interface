//! What a person presses, 18 and 20 to 24 (ticket #106): what each asks and
//! answers, that each goes out once, and that an error says truly whether
//! anything can have been done.

use std::time::Duration;

use bytes::Bytes;
use serde_json::{Value, json};
use tehas_interface_fake_industry::{Answer, FakeIndustry, SAY_KEY, people as made_up};
use tehas_interface_inside::{
    ACT_BODY_MAX, Call, Inside, PRESS_BODY_MAX, PersonHandle, PressAnswer, PressError,
};

use crate::caller;

/// The six: the name, the path, and whether the window goes with it.
const MILESTONE: Kind = ("18 milestone press", "/v1/f/acme/milestones", false);
const ACT: Kind = ("20 ticket act", "/v1/f/acme/ticket/7/act", false);
const SAY: Kind = ("21 say", "/v1/f/acme/say", true);
const WAIT: Kind = ("22 wait press", "/v1/f/acme/waits", true);
const MOVE: Kind = ("23 queue move", "/v1/f/acme/queue", true);
const CONTROL: Kind = ("24 control", "/v1/f/acme/control", true);
type Kind = (&'static str, &'static str, bool);

const SIX: [Kind; 6] = [MILESTONE, ACT, SAY, WAIT, MOVE, CONTROL];

const WINDOW: &str = "hush-window";
/// What a page sends: with odd spacing, and a field nobody here knows.
const BODY: &str = r#"{ "text":"hush-text",  "later": [1] }"#;
/// How long the client waits.
const LIMIT: Duration = Duration::from_secs(150);

fn signed_in() -> Call {
    Call::with_request_id("r-1")
        .person(PersonHandle::new(made_up::HANDLE))
        .window(WINDOW)
}

/// One of the six, with `body` where it has one.
async fn send(
    inside: &Inside,
    kind: Kind,
    factory: &str,
    body: &str,
    call: &Call,
) -> Result<Bytes, PressError> {
    let body = Bytes::from(body.to_owned());
    match kind {
        MILESTONE => inside.press_milestone(factory, body, call).await,
        ACT => inside.act_on_ticket(factory, 7, body, call).await,
        SAY => inside.say(factory, body, call).await,
        WAIT => inside.press_wait(factory, body, call).await,
        MOVE => inside.move_queue(factory, body, call).await,
        CONTROL => inside.take_control(factory, call).await,
        other => panic!("{other:?} is none of them"),
    }
}

async fn press(inside: &Inside, kind: Kind) -> Result<Bytes, PressError> {
    send(inside, kind, "acme", BODY, &signed_in()).await
}

async fn fake() -> FakeIndustry {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    fake.record_presses("acme", 7);
    fake
}

/// `error` when its texts say which call it was and nothing that was sent or
/// answered.
fn unspoken(kind: Kind, error: PressError) -> PressError {
    let text = format!("{error} {error:?} {error:#?}");
    assert!(error.to_string().starts_with(kind.0), "{text}");
    for secret in ["hush", made_up::HANDLE] {
        assert!(!text.contains(secret), "{secret} is in: {text}");
    }
    error
}

/// The press arrived once, over the one connection there was.
fn once(industry: &FakeIndustry, kind: Kind) {
    assert_eq!(industry.arrived("POST", kind.1), 1, "{}", kind.0);
    assert_eq!(industry.requests().len(), 1, "{}", kind.0);
    assert_eq!(industry.connections(), 1, "{}", kind.0);
}

#[tokio::test]
async fn each_press_goes_and_comes_back_whole() {
    for kind in SIX {
        let industry = fake().await;
        let answer = "{ \"ok\":true,\n \"later\": 1.50 }";
        let json = "application/json; charset=utf-8";
        industry.record("POST", kind.1, Answer::bytes(200, json, answer));
        let got = press(&caller(&industry), kind).await.expect(kind.0);
        assert_eq!(got, answer, "{}", kind.0);
        once(&industry, kind);
        let seen = &industry.requests()[0];
        assert_eq!(seen.query, None);
        let sent = |name: &str| seen.header(name);
        assert_eq!(sent("x-industry-person"), Some(made_up::HANDLE));
        assert_eq!(sent("x-industry-viewer"), kind.2.then_some(WINDOW));
        assert_eq!(sent("x-request-id"), Some("r-1"));
        let body = if kind == CONTROL { "" } else { BODY };
        assert_eq!(seen.body, body, "{}", kind.0);
        let json = (kind != CONTROL).then_some("application/json");
        assert_eq!(sent("content-type"), json, "{}", kind.0);
    }
}

/// The good answers of the made-up industry.
#[tokio::test]
async fn the_made_up_industry_answers_all_six() {
    let industry = fake().await;
    let inside = caller(&industry);
    for (kind, field) in [
        (MILESTONE, "said"),
        (ACT, "parts"),
        (SAY, "ok"),
        (WAIT, "ok"),
        (MOVE, "order"),
        (CONTROL, "holder"),
    ] {
        let got = press(&inside, kind).await.expect(kind.0);
        let got: Value = serde_json::from_slice(&got).expect("JSON");
        assert!(got.get(field).is_some(), "{}: {got}", kind.0);
    }
}

/// The one thing that must hold: a press whose answer is lost was sent once,
/// and nobody says that it was not done.
#[tokio::test]
async fn a_press_whose_answer_is_lost_is_sent_once() {
    let done = || Answer::json(&json!({"ok": true}));
    let (ended, broke, odd, status) = (
        "the connection ended with no answer",
        "the answer broke off",
        "the answer does not read",
        "the status is none a press is answered with",
    );
    let json = "application/json";
    let problem = "application/problem+json";
    for kind in SIX {
        for (answer, reason) in [
            // The connection goes once the whole press is there.
            (done().cut_off(), ended),
            // It goes in the middle of the answer.
            (Answer::bytes(200, json, "{\"hush").broken_off(), broke),
            (Answer::bytes(409, problem, "{\"hush").broken_off(), broke),
            // The answer is none that reads, or none of a press.
            (Answer::bytes(200, json, "{\"hush"), odd),
            (Answer::bytes(200, json, ""), odd),
            (Answer::bytes(200, "text/html", "{\"hush\": 1}"), odd),
            (Answer::bytes(202, json, "{}"), status),
            (Answer::bytes(204, json, ""), status),
            (Answer::bytes(302, "text/plain", "hush"), status),
        ] {
            let said = format!("{} {answer:?}", kind.0);
            let industry = fake().await;
            industry.record("POST", kind.1, answer);
            let got = press(&caller(&industry), kind).await.expect_err(&said);
            let got = unspoken(kind, got);
            assert!(
                matches!(got, PressError::NotKnown { why, answer: None, .. } if why == reason),
                "{said}: {got:?}"
            );
            // Whatever would try again has had its time.
            tokio::time::sleep(Duration::from_millis(20)).await;
            once(&industry, kind);
        }

        let garbled = FakeIndustry::garbled().await.expect("the fake binds");
        let got = press(&caller(&garbled), kind).await.expect_err(kind.0);
        let got = unspoken(kind, got);
        assert!(matches!(got, PressError::NotKnown { .. }), "{got:?}");
        assert_eq!(garbled.connections(), 1, "{}", kind.0);
    }
}

/// The limit, by the clock of the tests: before the first byte, and in the
/// middle of the answer.
#[tokio::test]
async fn a_press_that_is_held_back_ends_by_itself_and_is_sent_once() {
    for kind in SIX {
        let done = Answer::json(&json!({"ok": true}));
        for (answer, in_time) in [
            (Answer::never(), false),
            (done.clone().left_open(), false),
            (done.clone().after(LIMIT + Duration::from_secs(5)), false),
            (done.after(LIMIT - Duration::from_secs(5)), true),
        ] {
            let industry = fake().await;
            industry.record("POST", kind.1, answer);
            let inside = caller(&industry);
            // Once the fake has the press, the clock runs ahead.
            let heard = async {
                while industry.requests().is_empty() {
                    tokio::time::sleep(Duration::from_millis(1)).await;
                }
                tokio::time::pause();
            };
            let began = tokio::time::Instant::now();
            let asked = tokio::time::timeout(LIMIT * 2, press(&inside, kind));
            let (got, ()) = tokio::join!(asked, heard);
            let took = began.elapsed();
            tokio::time::resume();
            let got = got.unwrap_or_else(|_| panic!("{} has no limit", kind.0));
            if in_time {
                got.expect(kind.0);
            } else {
                let got = unspoken(kind, got.expect_err(kind.0));
                let late = "the time limit passed";
                assert!(
                    matches!(got, PressError::NotKnown { why, .. } if why == late),
                    "{got:?}"
                );
                assert!(
                    took >= LIMIT && took < LIMIT + Duration::from_secs(5),
                    "{}: {took:?}",
                    kind.0
                );
            }
            once(&industry, kind);
        }
    }
}

/// No press takes a connection an earlier call left: one that industry closed
/// meanwhile would fail it, or have it sent again.
#[tokio::test]
async fn each_press_has_a_connection_of_its_own() {
    let industry = fake().await;
    let inside = caller(&industry);
    for (n, kind) in SIX.into_iter().chain(SIX).enumerate() {
        press(&inside, kind).await.expect(kind.0);
        assert_eq!(industry.connections(), n + 1, "{}", kind.0);
    }
}

/// No socket, and a socket nobody listens at: nothing was sent.
#[tokio::test]
async fn a_press_that_reached_nobody_says_so() {
    let gone = fake().await;
    let inside = caller(&gone);
    let left = std::env::temp_dir().join(format!("tehas-left-{}.sock", std::process::id()));
    let _ = std::fs::remove_file(&left);
    drop(std::os::unix::net::UnixListener::bind(&left).expect("it binds"));
    gone.stop();
    for kind in SIX {
        for inside in [&inside, &Inside::new(&left)] {
            let got = unspoken(kind, press(inside, kind).await.expect_err(kind.0));
            assert!(matches!(got, PressError::NotReached { .. }), "{got:?}");
        }
    }
    let _ = std::fs::remove_file(&left);
}

/// What industry wrote, as it wrote it.
fn is_whole(answer: &PressAnswer, status: u16, title: &str, body: &str) {
    assert_eq!(answer.status().as_u16(), status);
    assert_eq!(answer.title(), Some(title));
    assert_eq!(answer.body(), body);
    let kind = answer.content_type().map(|k| k.as_bytes());
    assert_eq!(kind, Some(&b"application/problem+json"[..]));
}

/// A refusal is one, whatever call it is of, and its words go on as written.
/// Of a server error it is not known what was done, and its words go on too.
/// Neither is a reason to send the press again.
#[tokio::test]
async fn a_refusal_and_a_server_error_are_kept_apart() {
    let title = "Not now:  \u{201c}hush\u{201d}. Look at the ticket.";
    let body = format!("{{ \"title\": {}, \"hush\": 1.50 }}", json!(title));
    for kind in SIX {
        let industry = fake().await;
        let inside = caller(&industry);
        for status in [400, 401, 403, 404, 409, 413, 423, 429, 503] {
            let answer = Answer::bytes(status, "application/problem+json", body.clone());
            industry.record("POST", kind.1, answer);
            let got = unspoken(kind, press(&inside, kind).await.expect_err(kind.0));
            assert!(got.to_string().contains(&status.to_string()), "{got}");
            let PressError::Refused(answer) = got else {
                panic!("{} {status}: {got:?}", kind.0);
            };
            is_whole(&answer, status, title, &body);
            assert_eq!(answer.holder(), None);
        }
        for status in [500, 502, 504] {
            let answer = Answer::bytes(status, "application/problem+json", body.clone());
            industry.record("POST", kind.1, answer);
            let got = unspoken(kind, press(&inside, kind).await.expect_err(kind.0));
            assert!(got.to_string().contains(&status.to_string()), "{got}");
            let PressError::NotKnown {
                answer: Some(answer),
                ..
            } = got
            else {
                panic!("{} {status}: {got:?}", kind.0);
            };
            is_whole(&answer, status, title, &body);
        }
        // A 503 that gives no reason does not say that nothing was done. A 4xx
        // says it without a word.
        industry.record("POST", kind.1, Answer::bytes(503, "text/plain", "hush"));
        let got = unspoken(kind, press(&inside, kind).await.expect_err(kind.0));
        assert!(matches!(got, PressError::NotKnown { .. }), "{got:?}");
        industry.record("POST", kind.1, Answer::bytes(404, "text/plain", "hush"));
        let got = unspoken(kind, press(&inside, kind).await.expect_err(kind.0));
        assert!(
            matches!(&got, PressError::Refused(a) if a.title().is_none()),
            "{got:?}"
        );
        // Nine refusals, three server errors, and the two without a word.
        assert_eq!(industry.arrived("POST", kind.1), 14, "{}", kind.0);
    }
}

/// A write that has begun is not known to be done or not, and the person gets
/// industry's sentence on it.
#[tokio::test]
async fn a_press_that_has_begun_keeps_its_sentence() {
    let title = "GitHub took a part of it. Press it again: it is finished, and not done twice.";
    for kind in SIX {
        let industry = fake().await;
        industry.record("POST", kind.1, Answer::begun(title));
        let got = press(&caller(&industry), kind).await.expect_err(kind.0);
        let got = unspoken(kind, got);
        let PressError::NotKnown {
            answer: Some(answer),
            ..
        } = got
        else {
            panic!("{}: {got:?}", kind.0);
        };
        assert_eq!(answer.status().as_u16(), 502);
        assert_eq!(answer.title(), Some(title));
        once(&industry, kind);
    }
}

/// What is none to show is in no `title` and no `holder`, and the answer is not
/// `shown`. What the press came to is told all the same.
#[tokio::test]
async fn words_that_are_none_to_show_are_kept_back() {
    let industry = fake().await;
    let inside = caller(&industry);
    let problem = |status: u16, more: Value| {
        let mut body = json!({"title": "Hush now.", "status": status});
        body.as_object_mut()
            .expect("an object")
            .extend(more.as_object().expect("an object").clone());
        Answer::bytes(status, "application/problem+json", body.to_string())
    };
    let long = |n: usize| "\u{e9}".repeat(n);
    let named = format!("Not with {}.", made_up::HANDLE);
    for (more, title, holder, shown) in [
        (json!({}), true, None, true),
        (json!({"title": long(1000)}), true, None, true),
        (json!({"title": long(1001)}), false, None, false),
        (json!({"title": "one\ntwo"}), false, None, false),
        (json!({"title": "\u{1b}[2J"}), false, None, false),
        (json!({"title": named}), false, None, false),
        (json!({"detail": named}), false, None, false),
        (json!({"title": " "}), false, None, false),
        (json!({"title": 5}), false, None, false),
        (json!({"holder": null}), true, None, true),
        (json!({"holder": "Viewer 2"}), true, Some("Viewer 2"), true),
        (json!({"holder": "Viewer\t2"}), true, None, false),
        (json!({"holder": long(1001)}), true, None, false),
        (json!({"holder": {"name": "x"}}), true, None, false),
    ] {
        for status in [423, 409, 503, 502] {
            let answer = problem(status, more.clone());
            industry.record("POST", SAY.1, answer);
            let got = unspoken(SAY, press(&inside, SAY).await.expect_err(SAY.0));
            // Any title says that a 503 did nothing, but for one that is none.
            let titled = !matches!(&more["title"], Value::Number(_)) && more["title"] != " ";
            let refused = status < 500 || (status == 503 && titled);
            let answer = match got {
                PressError::Refused(answer) if refused => answer,
                PressError::NotKnown {
                    answer: Some(answer),
                    ..
                } if !refused => answer,
                got => panic!("{more} {status}: {got:?}"),
            };
            assert_eq!(answer.title().is_some(), title, "{more} {status}");
            let locks = holder.filter(|_| status == 423);
            assert_eq!(answer.holder(), locks, "{more} {status}");
            assert_eq!(answer.shown().is_some(), shown, "{more} {status}");
            assert!(answer.shown().is_none_or(|body| body == answer.body()));
        }
    }
}

#[tokio::test]
async fn a_lock_names_its_holder() {
    let industry = fake().await;
    let inside = caller(&industry);
    for kind in [SAY, WAIT, MOVE] {
        industry.record("POST", kind.1, Answer::locked("Viewer hush"));
        let got = unspoken(kind, press(&inside, kind).await.expect_err(kind.0));
        let PressError::Refused(answer) = got else {
            panic!("{got:?}");
        };
        assert_eq!(answer.status().as_u16(), 423);
        assert_eq!(answer.holder(), Some("Viewer hush"));
    }
}

/// Only the one exact refusal ends the person's sign-in.
#[tokio::test]
async fn signed_out_is_told_apart() {
    let industry = fake().await;
    let inside = caller(&industry);
    let urn = r#"{"type":"urn:tehas:industry:signed-out","title":"Sign in again."}"#;
    let problem = "application/problem+json";
    for kind in SIX {
        for (answer, ends) in [
            (Answer::bytes(401, problem, urn), true),
            (Answer::bytes(401, "application/json", urn), false),
            (Answer::bytes(403, problem, urn), false),
            (Answer::problem(401, "sign-in", "Sign in first."), false),
        ] {
            industry.record("POST", kind.1, answer);
            let got = unspoken(kind, press(&inside, kind).await.expect_err(kind.0));
            match got {
                PressError::SignedOut(answer) if ends => {
                    is_whole(&answer, 401, "Sign in again.", urn);
                }
                PressError::Refused(_) if !ends => {}
                other => panic!("{}, {ends}: {other:?}", kind.0),
            }
        }
    }
}

/// What is none to send is not sent, and not sent in some other shape.
#[tokio::test]
async fn a_press_that_is_none_is_not_sent() {
    let industry = fake().await;
    let inside = caller(&industry);
    let person = || Call::none().person(PersonHandle::new(made_up::HANDLE));
    let hush = "hush\r\nx: 1";
    let mut refused = Vec::new();
    for kind in SIX {
        for call in [
            Call::none().window(WINDOW),
            person().window(hush),
            person().window(""),
            person(),
            Call::none().window(WINDOW).person(PersonHandle::new(hush)),
            Call::none().window(WINDOW).person(PersonHandle::new("")),
            Call {
                request_id: Some(hush.to_owned()),
                ..signed_in()
            },
        ] {
            // 18 and 20 name no window, so theirs does not matter.
            let odd_window = call.window.as_deref() != Some(WINDOW);
            if kind.2 || !odd_window {
                refused.push((kind, send(&inside, kind, "acme", BODY, &call).await));
            }
        }
        for factory in ["", "..", "a/b", "acme?hush=1", "Acme", "{n}"] {
            let got = send(&inside, kind, factory, BODY, &signed_in()).await;
            refused.push((kind, got));
        }
    }
    let call = signed_in();
    let nought = inside.act_on_ticket("acme", 0, Bytes::from_static(b"{}"), &call);
    refused.push((ACT, nought.await));
    for (kind, got) in refused {
        let got = unspoken(kind, got.expect_err("not sent"));
        assert!(matches!(got, PressError::NotSent { .. }), "{got:?}");
    }
    assert_eq!(industry.connections(), 0);
}

/// The longest body goes, and one byte more does not. The numbers are
/// industry's.
#[tokio::test]
async fn a_body_has_a_limit() {
    assert_eq!((PRESS_BODY_MAX, ACT_BODY_MAX), (65_536, 785_536));
    for (kind, max) in [
        (MILESTONE, PRESS_BODY_MAX),
        (ACT, ACT_BODY_MAX),
        (SAY, PRESS_BODY_MAX),
        (WAIT, PRESS_BODY_MAX),
        (MOVE, PRESS_BODY_MAX),
    ] {
        let industry = fake().await;
        let inside = caller(&industry);
        let long = "h".repeat(max + 1);
        let got = send(&inside, kind, "acme", &long, &signed_in()).await;
        let got = unspoken(kind, got.expect_err(kind.0));
        assert!(matches!(got, PressError::NotSent { .. }), "{got:?}");
        assert_eq!(industry.connections(), 0);
        let got = send(&inside, kind, "acme", &long[1..], &signed_in()).await;
        got.expect(kind.0);
        assert_eq!(industry.requests()[0].body.len(), max, "{}", kind.0);
    }
}

/// A word that is pressed again with its key is answered as the first was, and
/// posted once. The client sends each press.
#[tokio::test]
async fn a_word_pressed_again_with_its_key_is_posted_once() {
    let industry = fake().await;
    let inside = caller(&industry);
    let word = |key: Option<&str>| {
        let mut body = json!({"text": "hush-text"});
        if let Some(key) = key {
            body[SAY_KEY] = json!(key);
        }
        body.to_string()
    };
    let call = signed_in();
    let first = json!({"ok": true, "first": 1});
    industry.record("POST", SAY.1, Answer::json(&first).cut_off());
    let got = send(&inside, SAY, "acme", &word(Some("k-1")), &call).await;
    let got = unspoken(SAY, got.expect_err("the answer is lost"));
    assert!(matches!(got, PressError::NotKnown { .. }), "{got:?}");
    assert_eq!(
        (industry.arrived("POST", SAY.1), industry.messages("acme")),
        (1, 1)
    );

    industry.record("POST", SAY.1, Answer::json(&json!({"ok": true})));
    let got = send(&inside, SAY, "acme", &word(Some("k-1")), &call).await;
    assert_eq!(got.expect("as the first"), first.to_string());
    assert_eq!(
        (industry.arrived("POST", SAY.1), industry.messages("acme")),
        (2, 1)
    );

    // Another key, no key, another person's, another text: each is a message of
    // its own.
    let other = signed_in().person(PersonHandle::new("another"));
    let changed = word(Some("k-1")).replace("hush-text", "hush-more");
    let more = [
        (word(Some("k-2")), &call),
        (word(None), &call),
        (word(None), &call),
        (word(Some("k-1")), &other),
        (changed, &call),
    ];
    for (n, (body, call)) in more.into_iter().enumerate() {
        let got = send(&inside, SAY, "acme", &body, call).await;
        got.expect("a new message");
        assert_eq!(industry.messages("acme"), n + 2);
    }

    // A word that was refused was not posted, and its key is still good.
    industry.record("POST", SAY.1, Answer::locked("Viewer 2"));
    let got = send(&inside, SAY, "acme", &word(Some("k-3")), &call).await;
    assert!(matches!(got, Err(PressError::Refused(_))));
    assert_eq!(industry.messages("acme"), 6);
    industry.record("POST", SAY.1, Answer::json(&json!({"ok": true})));
    let got = send(&inside, SAY, "acme", &word(Some("k-3")), &call).await;
    got.expect("a new message");
    assert_eq!(industry.messages("acme"), 7);
}

/// A key is 200 bytes at the most, by industry's own count. What else stands in
/// the body is industry's to read.
#[tokio::test]
async fn a_key_that_is_too_long_is_not_sent() {
    let industry = fake().await;
    let inside = caller(&industry);
    let body = |key: Value| json!({"text": "hush-text", SAY_KEY: key}).to_string();
    for long in ["k".repeat(201), "\u{e9}".repeat(101)] {
        let got = send(&inside, SAY, "acme", &body(json!(long)), &signed_in()).await;
        let got = unspoken(SAY, got.expect_err("too long"));
        assert!(matches!(got, PressError::NotSent { .. }), "{got:?}");
    }
    assert_eq!(industry.connections(), 0);
    let long = "k".repeat(200);
    for (n, body) in [
        body(json!(long)),
        body(json!("\u{e9}".repeat(100))),
        body(json!(format!(" {long} "))),
        body(json!(null)),
        body(json!([long, long])),
        "hush".to_owned(),
    ]
    .iter()
    .enumerate()
    {
        let got = send(&inside, SAY, "acme", body, &signed_in()).await;
        got.expect("it goes on");
        assert_eq!(industry.requests()[n].body, *body);
    }
}

/// The longest answer is read, and of a longer one it is not known what was
/// done: the press was sent.
#[tokio::test]
async fn an_answer_has_a_limit() {
    let industry = fake().await;
    let inside = caller(&industry);
    let max = 64 << 20;
    let mut long = vec![b' '; max + 1];
    long[..2].copy_from_slice(b"{}");
    let long = Bytes::from(long);
    let json = "application/json";
    industry.record("POST", ACT.1, Answer::bytes(200, json, long.slice(..max)));
    let got = press(&inside, ACT).await.expect("the longest");
    assert_eq!(got.len(), max);
    for status in [200, 409] {
        industry.record("POST", ACT.1, Answer::bytes(status, json, long.clone()));
        let got = unspoken(ACT, press(&inside, ACT).await.expect_err("too long"));
        let too_long = "the answer is too long";
        assert!(
            matches!(got, PressError::NotKnown { why, answer: None, .. } if why == too_long),
            "{got:?}"
        );
    }
    assert_eq!(industry.arrived("POST", ACT.1), 3);
}
