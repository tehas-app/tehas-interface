//! Call 33, the relay of a framed view's call (the design's 3.5), over the fake
//! industry and its two annexes: what goes out, each answer that can come back,
//! and that a call is sent once, whatever becomes of it.

use std::time::Duration;

use bytes::Bytes;
use hyper::{Method, StatusCode};
use tehas_interface_fake_industry::{ANNEXES, Answer, FakeIndustry, people};
use tehas_interface_inside::{
    Ask, Call, FACTORY_HEADER, FRAMED_HEADER, Inside, PersonHandle, PublicBody, RELAY_HEADER,
    RELAY_LIMIT, Relay, RelayError, Relayed, Word,
};

use crate::caller;

/// The header and the limit as the design has them (2.4), not as the client does.
const ANNEX_STATUS: &str = "x-industry-annex-status";
const RELAY_ANSWER_MAX: usize = 1 << 20;
const JSON: &str = "application/json";
const EVENTS: &str = "text/event-stream";

async fn fake() -> FakeIndustry {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    fake.record_annexes("acme");
    fake
}

fn signed_in() -> Call {
    Call::none().person(PersonHandle::new(people::HANDLE))
}

fn read(annex: &str) -> Relay<'_> {
    Relay {
        annex,
        path: "f/acme/hush",
        query: Some("q=hush"),
        factory: Some("acme"),
        framed: None,
        ask: Ask::Read,
    }
}

fn write<'a>() -> Relay<'a> {
    let body = Some(Bytes::from_static(b"{}"));
    let method = Method::PATCH;
    Relay {
        ask: Ask::Write { method, body },
        ..read("green")
    }
}

fn events<'a>() -> Relay<'a> {
    Relay {
        ask: Ask::Stream,
        ..read("green")
    }
}

/// What comes of `relay` when industry answers `answer`. A failure says nothing
/// of the call, and no call is made twice.
async fn come(relay: Relay<'_>, answer: Answer) -> Result<Relayed, RelayError> {
    let industry = fake().await;
    for method in ["GET", "PATCH"] {
        let path = "/v1/relay/green/f/acme/hush";
        industry.record(method, path, answer.clone());
    }
    let got = caller(&industry).relay(relay, &signed_in()).await;
    if let Err(error) = &got {
        let text = format!("{error} {error:?}");
        for secret in ["hush", "green", "acme", people::HANDLE] {
            assert!(!text.contains(secret), "{secret} is in: {text}");
        }
    }
    assert_eq!(industry.requests().len(), 1);
    got
}

/// The stream `answer`, open, and the industry that sends it.
async fn open(answer: Answer) -> (PublicBody, FakeIndustry) {
    let industry = fake().await;
    industry.record("GET", "/v1/relay/green/f/acme/hush", answer);
    let got = caller(&industry).relay(events(), &signed_in()).await;
    let Ok(Relayed::Stream(body)) = got else {
        panic!("no stream: {got:?}");
    };
    (body, industry)
}

#[tokio::test]
async fn a_call_goes_as_the_view_made_it_to_its_own_annex() {
    let industry = fake().await;
    let inside = caller(&industry);
    for annex in ANNEXES {
        for method in [Method::POST, Method::PUT, Method::PATCH, Method::DELETE] {
            for body in [Some(Bytes::from_static(b"{\"a\":1}")), None] {
                let relay = Relay {
                    annex,
                    path: "f/a%2Fb/drafts/",
                    query: Some("p=a%2Fb&at=10:30"),
                    factory: Some("acme"),
                    framed: Some("1.2.0-beta.1+x"),
                    ask: Ask::Write {
                        method: method.clone(),
                        body: body.clone(),
                    },
                };
                let got = inside.relay(relay, &signed_in()).await.expect("an answer");
                let Relayed::Answer {
                    status,
                    kind,
                    body: b,
                } = got
                else {
                    panic!("no answer of an annex: {got:?}");
                };
                assert_eq!(status, StatusCode::OK);
                assert_eq!(kind.expect("a type"), JSON);
                assert_eq!(b, format!("{{\"of\":\"{annex}\"}}"));
                let seen = industry.requests().pop().expect("a call");
                assert_eq!(seen.method, method.as_str());
                assert_eq!(seen.path, format!("/v1/relay/{annex}/f/a%2Fb/drafts/"));
                assert_eq!(seen.query.as_deref(), Some("p=a%2Fb&at=10:30"));
                assert_eq!(seen.header("x-industry-person"), Some(people::HANDLE));
                assert_eq!(seen.header(FACTORY_HEADER), Some("acme"));
                assert_eq!(seen.header(FRAMED_HEADER), Some("1.2.0-beta.1+x"));
                assert_eq!(seen.header("accept"), Some(JSON));
                assert!(seen.header("x-request-id").is_some());
                assert_eq!(seen.header("content-type"), body.as_ref().map(|_| JSON));
                assert_eq!(seen.body, body.unwrap_or_default());
            }
        }
    }
    for (ask, accept) in [(Ask::Read, JSON), (Ask::Stream, EVENTS)] {
        let relay = Relay {
            query: None,
            factory: None,
            ask,
            ..read("blue")
        };
        inside.relay(relay, &signed_in()).await.expect("an answer");
        let seen = industry.requests().pop().expect("a call");
        assert_eq!((seen.method.as_str(), seen.query), ("GET", None));
        assert_eq!(
            seen.headers.iter().filter(|(n, _)| n == "accept").count(),
            1
        );
        let accepts = seen.headers.iter().find(|(n, _)| n == "accept");
        assert_eq!(accepts.expect("it").1, accept.as_bytes());
        let ours = |(n, _): &&(String, Vec<u8>)| n.starts_with("x-industry-");
        assert_eq!(seen.headers.iter().filter(ours).count(), 1, "the person");
    }
}

/// Every answer industry can give, and what is none of them.
#[tokio::test]
async fn each_answer_is_read_as_what_it_is() {
    for status in [200, 201, 204, 302, 401, 404, 409, 500, 599] {
        let answer = Answer::of_annex(status, JSON, "{}");
        match come(read("green"), answer).await {
            Ok(Relayed::Answer { status: got, .. }) => assert_eq!(got.as_u16(), status),
            other => panic!("{status}: {other:?}"),
        }
    }
    for status in [100, 101, 103, 199, 600, 999] {
        let got = come(read("green"), Answer::of_annex(status, JSON, "{}")).await;
        assert_eq!(got.err(), Some(RelayError::Status), "{status}");
    }
    let words = [
        ("refused", Word::Refused, 404),
        ("down", Word::Down, 503),
        ("reload", Word::Reload, 409),
        ("failed", Word::Failed, 502),
    ];
    for (word, want, status) in words {
        match come(read("green"), Answer::relay_word(word, status)).await {
            Ok(Relayed::Said(got, s)) => assert_eq!((got, s.as_u16()), (want, status)),
            other => panic!("{word}: {other:?}"),
        }
    }
    // An annex that says `signed-out` speaks of nobody's sign-in here.
    let problem = Answer::problem(401, "signed-out", "Sign in again.");
    let got = come(read("green"), problem.clone()).await;
    assert_eq!(got.err(), Some(RelayError::SignedOut));
    let body = r#"{"type":"signed-out","title":"x","status":401}"#;
    let annexs = Answer::of_annex(401, "application/problem+json", body);
    let got = come(read("green"), annexs).await;
    assert!(matches!(got, Ok(Relayed::Answer { .. })), "{got:?}");

    let ok = || Answer::of_annex(200, JSON, "{}");
    let lost = [
        // Neither header, and both; one of them twice; a word that is none.
        Answer::bytes(200, JSON, "{}"),
        Answer::problem(404, "not-found", "No."),
        Answer::problem(401, "sign-in", "No."),
        ok().header(RELAY_HEADER, "down"),
        problem.clone().header(ANNEX_STATUS, "200"),
        problem
            .header(ANNEX_STATUS, "200")
            .header(RELAY_HEADER, "down"),
        ok().header(ANNEX_STATUS, "200"),
        Answer::relay_word("down", 502).header(RELAY_HEADER, "refused"),
        Answer::relay_word("call", 502),
        Answer::bytes(502, JSON, "{}").header(ANNEX_STATUS, "200"),
        ok().broken_off(),
    ];
    for answer in lost {
        let got = come(write(), answer.clone().odd()).await;
        assert_eq!(got.err(), Some(RelayError::Lost), "{answer:?}");
    }
    for (len, fits) in [(RELAY_ANSWER_MAX, true), (RELAY_ANSWER_MAX + 1, false)] {
        let answer = Answer::of_annex(200, "text/plain", "a".repeat(len));
        let got = come(read("green"), answer).await;
        assert_eq!(got.err(), (!fits).then_some(RelayError::TooLarge), "{len}");
    }
}

/// Pieces come as they are sent, for as long as the stream is open, whatever
/// its length. Only a call that asked for a stream gets one.
#[tokio::test]
async fn a_stream_passes_as_it_comes() {
    let piece = format!("data: {}\n\n", "a".repeat(RELAY_ANSWER_MAX / 2));
    let stream = Answer::of_annex(200, "text/event-stream; charset=utf-8", piece.clone());
    let stream = stream.again(Duration::from_millis(5));
    let (mut body, _industry) = open(stream.clone()).await;
    let mut read_so_far = 0;
    while read_so_far < 3 * piece.len() {
        let piece = body.next_chunk().await.expect("a piece").expect("more");
        read_so_far += piece.len();
    }
    let got = come(read("green"), stream).await;
    assert_eq!(got.err(), Some(RelayError::TooLarge));
    // A refusal of the annex, or what is no stream, is a whole answer.
    for (status, kind) in [(403, EVENTS), (200, JSON)] {
        let got = come(events(), Answer::of_annex(status, kind, "{}")).await;
        assert!(matches!(got, Ok(Relayed::Answer { .. })), "{got:?}");
    }
}

/// The whole answer has its limit, and so has the head of a stream. The
/// stream itself has no end by the clock.
#[tokio::test]
async fn a_call_that_is_not_answered_ends_by_itself() {
    let half = Answer::of_annex(200, JSON, "{").left_open();
    let cases = [
        (write(), Answer::never()),
        (write(), half),
        (events(), Answer::never()),
    ];
    for (relay, answer) in cases {
        let industry = fake().await;
        industry.forget();
        for method in ["GET", "PATCH"] {
            industry.record_prefix(&format!("{method} /v1/relay/"), answer.clone());
        }
        let inside = caller(&industry);
        let heard = async {
            while industry.requests().is_empty() {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
            tokio::time::pause();
        };
        let began = tokio::time::Instant::now();
        let call = signed_in();
        let (got, ()) = tokio::join!(inside.relay(relay, &call), heard);
        let took = began.elapsed();
        tokio::time::resume();
        assert_eq!(got.err(), Some(RelayError::TimedOut), "{answer:?}");
        assert!(took >= RELAY_LIMIT && took < RELAY_LIMIT + Duration::from_secs(5));
        assert_eq!(industry.connections(), 1);
    }
    let quiet = Answer::of_annex(200, EVENTS, ": hello\n\n").left_open();
    let (mut body, _industry) = open(quiet).await;
    assert!(body.next_chunk().await.expect("a piece").is_some());
    tokio::time::pause();
    let more = tokio::time::timeout(20 * RELAY_LIMIT, body.next_chunk()).await;
    tokio::time::resume();
    assert!(more.is_err(), "the stream ended: {more:?}");
}

#[tokio::test]
async fn what_no_call_can_carry_is_not_sent() {
    let industry = fake().await;
    let inside = caller(&industry);
    let odd = [
        Relay {
            annex: "../people",
            ..read("green")
        },
        Relay {
            annex: "",
            ..read("green")
        },
        Relay {
            path: "a?b",
            ..read("green")
        },
        Relay {
            path: "a#b",
            ..read("green")
        },
        Relay {
            path: "a b",
            ..read("green")
        },
        Relay {
            factory: Some("a\r\nx: 1"),
            ..read("green")
        },
        Relay {
            framed: Some("a\nb"),
            ..read("green")
        },
    ];
    for relay in odd {
        let got = inside.relay(relay, &signed_in()).await;
        assert_eq!(got.err(), Some(RelayError::NotSent));
    }
    let got = inside.relay(read("green"), &Call::none()).await;
    assert_eq!(got.err(), Some(RelayError::NotSent), "for nobody");
    assert!(industry.requests().is_empty());

    let path = format!("/tmp/tehas-no-such-relay-{}.sock", std::process::id());
    let got = Inside::new(&path).relay(write(), &signed_in()).await;
    assert_eq!(got.err(), Some(RelayError::NotReached));
}
