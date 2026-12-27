//! The law ticket #105 was made for: each endpoint round-trips its model
//! over the fake. A value goes in as the JSON industry will answer it and
//! comes back on the client as the same `crates/model` value — the wire,
//! the paths, the framing and the codecs all proven together, the way
//! both sides will meet them (the design's 2.2: no schema file, one crate
//! compiled by both).

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use tehas_interface_fake_industry::{Answer, FakeIndustry, Frame, SEEN};
use tehas_interface_inside::Error;
use tehas_interface_model::Endpoint;
use tehas_interface_model::Known;
use tehas_interface_model::LineRows;
use tehas_interface_model::activity::Act;
use tehas_interface_model::annexes::{Annex, Annexes, MenuView};
use tehas_interface_model::hello::{Adapter, Hello, Origin, OriginSite, Proxied, Proxy, Word};
use tehas_interface_model::reading::{Failure, FailureKind, Reading};
use tehas_interface_model::status;
use tehas_interface_model::usage::{self, Usage};

use crate::caller;

/// The model as the wire holds it.
fn on_the_wire<T: Serialize>(model: &T) -> serde_json::Value {
    serde_json::to_value(model).expect("the model writes")
}

fn hello_value() -> Hello {
    Hello {
        industry: "2.3.0-alpha.3".to_owned(),
        interface: "v2.3.0-alpha.5".to_owned(),
        api: 1,
        listen: "0.0.0.0:8080".to_owned(),
        origins: vec![
            Origin {
                host: "industry.example.org".to_owned(),
                origin: "https://industry.example.org".to_owned(),
                site: OriginSite::Landing,
            },
            Origin {
                host: "chat.example.org".to_owned(),
                origin: "https://chat.example.org".to_owned(),
                site: OriginSite::Chat,
            },
            Origin {
                host: "acme-host.example.org".to_owned(),
                origin: "https://acme-host.example.org".to_owned(),
                site: OriginSite::Host {
                    factory: "acme".to_owned(),
                },
            },
            Origin {
                host: "acme.example.org".to_owned(),
                origin: "https://acme.example.org".to_owned(),
                site: OriginSite::Factory {
                    factory: "acme".to_owned(),
                },
            },
            Origin {
                host: "obeya-view.example.org".to_owned(),
                origin: "https://obeya-view.example.org".to_owned(),
                site: OriginSite::AnnexView {
                    annex: "obeya".to_owned(),
                },
            },
        ],
        factories: vec!["acme".to_owned()],
        milestones: vec!["acme".to_owned()],
        adapter: Adapter {
            label: "Example Forge".to_owned(),
            web_host: "forge.example.org".to_owned(),
        },
        proxy: Proxied::By(Proxy {
            address: "192.0.2.1".parse().expect("an address"),
            word: Word::new("5ec2e7").expect("a word"),
        }),
    }
}

fn known_value() -> Known {
    Known {
        factories: BTreeSet::from(["acme".to_owned()]),
        repos: BTreeMap::from([("acme".to_owned(), "tehas-app/acme".to_owned())]),
        endpoints: vec![Endpoint {
            pool: "fast".to_owned(),
            url: "http://gateway.example.org:8787".to_owned(),
            models: vec!["claude".to_owned()],
        }],
    }
}

fn usage_answer() -> usage::Answer {
    usage::Answer {
        at: "2026-12-16T09:00:00Z".to_owned(),
        live_at: Some("2026-12-16T08:59:59Z".to_owned()),
        behind_bytes: 0,
        in_flight: Some(vec![usage::Flight {
            factory: "acme".to_owned(),
            person: usage::NO_PERSON.to_owned(),
            pool: "fast".to_owned(),
            model: "claude".to_owned(),
            requests: 2,
        }]),
        last_5m: vec![usage::Flow {
            factory: "acme".to_owned(),
            person: usage::NO_PERSON.to_owned(),
            pool: "fast".to_owned(),
            model: "claude".to_owned(),
            requests: 3,
            unknown: 0,
            input: 10,
            output: 5,
            cached: 2,
            timed: 3,
            rate_sum: 4_000,
        }],
        last_60m: Vec::new(),
        minutes: vec![usage::Group {
            at: "2026-12-16T08:59".to_owned(),
            factory: "acme".to_owned(),
            person: usage::NO_PERSON.to_owned(),
            issue: Some(101),
            pool: "fast".to_owned(),
            model: "claude".to_owned(),
            requests: 3,
            unknown: 0,
            input: 10,
            output: 5,
            cached: 2,
            timed: 3,
            rate_sum: 4_000,
        }],
        hours: vec![usage::Group {
            at: "2026-12-16T08".to_owned(),
            factory: "acme".to_owned(),
            person: "-".to_owned(),
            issue: None,
            pool: "fast".to_owned(),
            model: "claude".to_owned(),
            requests: 3,
            unknown: 0,
            input: 10,
            output: 5,
            cached: 2,
            timed: 3,
            rate_sum: 4_000,
        }],
        days: vec![usage::Group {
            at: "2026-12-16".to_owned(),
            factory: "acme".to_owned(),
            person: "-".to_owned(),
            issue: None,
            pool: "fast".to_owned(),
            model: "claude".to_owned(),
            requests: 3,
            unknown: 0,
            input: 10,
            output: 5,
            cached: 2,
            timed: 3,
            rate_sum: 4_000,
        }],
        by_issue: BTreeMap::from([(
            "acme".to_owned(),
            BTreeMap::from([(
                101_u64,
                usage::IssueTokens {
                    input: 1_200,
                    output: 300,
                },
            )]),
        )]),
        unreadable: 0,
        first_error: None,
    }
}

fn live_line(at: &str, requests: u64) -> usage::LiveLine {
    usage::LiveLine {
        at: at.to_owned(),
        live_at: Some("2026-12-16T09:00:00Z".to_owned()),
        in_flight: Some(vec![usage::Flight {
            factory: "acme".to_owned(),
            person: "-".to_owned(),
            pool: "fast".to_owned(),
            model: "claude".to_owned(),
            requests,
        }]),
        seconds: None,
    }
}

#[tokio::test]
async fn the_start_round_trips_over_the_fake() {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    let wanted = hello_value();
    fake.record("GET", "/v1/hello", Answer::json(&on_the_wire(&wanted)));
    let got = caller(&fake)
        .hello(&tehas_interface_inside::Call::none())
        .await;
    assert_eq!(got.expect("hello reads"), wanted);
    // The call went where endpoint 1 is.
    let seen = fake.requests();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].path, "/v1/hello");
}

/// A call for a person, who is told all that industry says.
fn for_someone() -> tehas_interface_inside::Call {
    let who = tehas_interface_inside::PersonHandle::new("made-up-handle");
    tehas_interface_inside::Call::none().person(who)
}

#[tokio::test]
async fn the_status_document_round_trips_as_the_public_one() {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    // The copy of industry's own sample, as the model's tests read it: the
    // design's 2.2 answers this document as it is.
    let sample: serde_json::Value =
        serde_json::from_str(include_str!("../../../../api/status.sample.json"))
            .expect("the sample reads");
    let wanted: status::View = serde_json::from_value(sample.clone()).expect("the view reads");
    // The public one has more than the program's call is given.
    fake.record("GET", "/v1/status", Answer::json(&sample).odd());
    let got = caller(&fake).status(&for_someone()).await;
    assert_eq!(got.expect("the status reads").0, wanted);
}

#[tokio::test]
async fn the_usage_answer_round_trips_through_its_reader() {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    let wanted = Usage::try_from(usage_answer()).expect("the answer reads as usage");
    fake.record(
        "GET",
        "/v1/usage",
        Answer::json(&on_the_wire(&wanted)).says_no_age(),
    );
    let got = caller(&fake)
        .usage(&tehas_interface_inside::Call::none())
        .await;
    let (got, seen) = got.expect("the usage reads");
    assert_eq!(seen.expect("the rights").to_string(), SEEN);
    assert_eq!((got.age, got.failed), (None, None), "no header, no word");
    let last = got.last.expect("a good read");
    assert_eq!(last.usage.at, wanted.at);
    assert_eq!(last.usage.answer(), wanted.answer());
    assert_eq!((last.live, last.colours), (None, None));
    for (header, want) in [
        ("20", Some(20)),
        ("0", Some(0)),
        ("-3", None),
        ("soon", None),
    ] {
        let answer = Answer::json(&on_the_wire(&wanted)).header("age", header);
        let answer = if want.is_none() { answer.odd() } else { answer };
        fake.record("GET", "/v1/usage", answer);
        let got = caller(&fake)
            .usage(&tehas_interface_inside::Call::none())
            .await;
        assert_eq!(got.expect("the usage reads").0.age, want, "Age: {header}");
    }
}

#[tokio::test]
async fn the_live_stream_round_trips_its_lines_event_by_event() {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    let first = live_line("2026-12-16T09:00:01Z", 1);
    let second = live_line("2026-12-16T09:00:02Z", 2);
    fake.record(
        "GET",
        "/v1/live",
        Answer::sse(&[
            // A keep-alive between the lines: words for the idle, and no
            // event (the design's 2.2, event by event).
            Frame::Comment(" still here".to_owned()),
            Frame::Event {
                id: Some("1".to_owned()),
                event: None,
                data: on_the_wire(&first).to_string(),
            },
            Frame::Event {
                id: Some("2".to_owned()),
                event: Some("tick".to_owned()),
                data: on_the_wire(&second).to_string(),
            },
        ])
        .odd(),
    );
    let mut stream = caller(&fake)
        .live(
            Some("acme"),
            Some("7"),
            &tehas_interface_inside::Call::none(),
        )
        .await
        .expect("the stream is a stream");
    let first_event = stream.next().await.expect("no break").expect("one event");
    assert_eq!(first_event.id.as_deref(), Some("1"));
    assert_eq!(first_event.event, "message"); // the name the rules give an unnamed one
    assert_eq!(first_event.line().expect("a live line"), first);
    let second_event = stream.next().await.expect("no break").expect("two events");
    assert_eq!(second_event.id.as_deref(), Some("2"));
    assert_eq!(second_event.event, "tick");
    assert_eq!(second_event.line().expect("a live line"), second);
    assert!(
        stream.next().await.expect("no break").is_none(),
        "and then it ended"
    );
    // The query and the replay id rode along (the design's 2.2, 2.4).
    let seen = fake.requests();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].path, "/v1/live");
    assert_eq!(seen[0].query.as_deref(), Some("factory=acme"));
    assert_eq!(seen[0].header("last-event-id"), Some("7"));
    assert_eq!(seen[0].header("accept"), Some("text/event-stream"));
}

#[tokio::test]
async fn the_known_page_model_round_trips() {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    let wanted = known_value();
    fake.record("GET", "/v1/known", Answer::json(&on_the_wire(&wanted)));
    let got = caller(&fake)
        .known(&tehas_interface_inside::Call::none())
        .await;
    assert_eq!(got.expect("known reads").0, wanted);
}

#[tokio::test]
async fn the_activity_round_trips() {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    let wanted = vec![
        Act {
            seq: 2,
            at: 1_797_000_001,
            factory: "acme".to_owned(),
            issue: 7,
            verb: "close".to_owned(),
            detail: "done on the second cycle".to_owned(),
        },
        Act {
            seq: 1,
            at: 1_797_000_000,
            factory: "acme".to_owned(),
            issue: 0,
            verb: "start".to_owned(),
            detail: "the interface".to_owned(),
        },
    ];
    fake.record(
        "GET",
        "/v1/activity",
        Answer::json(&on_the_wire(&wanted)).says_no_age(),
    );
    let got = caller(&fake).activity(&for_someone()).await;
    let (got, _) = got.expect("the acts read");
    let before = Reading {
        last: Some(wanted),
        age: None,
        failed: None,
    };
    assert_eq!(got, before, "no header, no word");
}

/// What industry says of a read it repeats, for both calls alike.
#[tokio::test]
async fn how_old_a_read_is_and_what_failed_since_reach_the_caller() {
    let failed = |kind, at| Some(Failure { kind, at });
    let good = |body: &serde_json::Value| Answer::json(body).header("age", "600");
    type Said = Option<(bool, Option<u64>, Option<Failure>)>;
    type Case = (&'static str, fn(Answer) -> Answer, Said);
    let cases: [Case; 9] = [
        ("just read", |good| good, Some((true, Some(600), None))),
        (
            "failed since",
            |good| good.failed_since("no-answer", 7),
            Some((true, Some(600), failed(FailureKind::NoAnswer, Some(7)))),
        ),
        (
            "a kind of a later version",
            |good| good.failed_since("on-strike", 7),
            Some((true, Some(600), failed(FailureKind::Other, Some(7)))),
        ),
        (
            "a failure that does not read",
            |good| good.header("x-industry-read-failed", &b"\xff"[..]).odd(),
            Some((true, Some(600), failed(FailureKind::Other, None))),
        ),
        (
            "not read yet",
            |_| Answer::not_read_yet(),
            Some((false, None, None)),
        ),
        (
            "asked, no answer",
            |_| Answer::not_read_yet().failed_since("locked", 7),
            Some((false, None, failed(FailureKind::Locked, Some(7)))),
        ),
        (
            "an older industry's refusal",
            |_| Answer::problem(503, "unavailable", "It has not been read yet.").odd(),
            None,
        ),
        (
            "a refusal that is no problem",
            |_| Answer::bytes(503, "text/plain", "not-read-yet").odd(),
            None,
        ),
        (
            "broken",
            |_| Answer::problem(500, "not-read-yet", "No.").odd(),
            None,
        ),
    ];
    let fake = FakeIndustry::start().await.expect("the fake binds");
    let call = tehas_interface_inside::Call::none();
    for (name, says, want) in cases {
        let usage = serde_json::json!(usage_answer());
        fake.record("GET", "/v1/usage", says(good(&usage)));
        fake.record("GET", "/v1/activity", says(good(&serde_json::json!([]))));
        let usage = caller(&fake).usage(&call).await;
        let activity = caller(&fake).activity(&call).await;
        if want.is_none() {
            assert!(matches!(usage, Err(Error::Quiet(_))), "{name}: {usage:?}");
            assert!(matches!(activity, Err(Error::Quiet(_))), "{name}");
        }
        let usage = usage.ok().map(|(r, _)| (r.last.is_some(), r.age, r.failed));
        let activity = activity
            .ok()
            .map(|(r, _)| (r.last.is_some(), r.age, r.failed));
        assert_eq!((usage, activity), (want, want), "{name}");
    }
}

#[tokio::test]
async fn the_line_round_trips() {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    let wanted = LineRows {
        head: "1 record is stale".to_owned(),
        columns: vec!["acme".to_owned()],
        rows: vec![(
            "last pass".to_owned(),
            vec![("3 min ago".to_owned(), false), ("stale".to_owned(), true)],
        )],
    };
    fake.record("GET", "/v1/line", Answer::json(&on_the_wire(&wanted)));
    let got = caller(&fake)
        .line(&tehas_interface_inside::Call::none())
        .await;
    assert_eq!(got.expect("the line reads").0, wanted);
}

#[tokio::test]
async fn the_annexes_round_trip() {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    let wanted = Annexes {
        annexes: vec![
            Annex {
                name: "obeya".to_owned(),
                origin: "https://obeya.example.org".to_owned(),
                view_origin: Some("https://obeya-view.example.org".to_owned()),
                served: true,
                pinned: Some("v1.4.2".to_owned()),
                factories: vec!["acme-web".to_owned(), "acme-api".to_owned()],
                menu: vec![MenuView {
                    id: "memos".to_owned(),
                    title: "Memos".to_owned(),
                    order: 350,
                    path: "/memo/{factory}".to_owned(),
                }],
                page: Some("/f/{factory}/".to_owned()),
            },
            Annex {
                name: "green".to_owned(),
                origin: "http://127.0.0.1:8321".to_owned(),
                view_origin: None,
                served: false,
                pinned: None,
                factories: Vec::new(),
                menu: Vec::new(),
                page: None,
            },
        ],
    };
    fake.record("GET", "/v1/annexes", Answer::json(&on_the_wire(&wanted)));
    let got = caller(&fake)
        .annexes(&tehas_interface_inside::Call::none())
        .await;
    assert_eq!(got.expect("the annexes read").0, wanted);
}

#[tokio::test]
async fn the_public_family_passes_bytes_both_ways() {
    use hyper::Method;
    use tehas_interface_inside::PublicRequest;

    let fake = FakeIndustry::start().await.expect("the fake binds");
    let page = b"<p>the sender's word, as it was written</p>";
    fake.record_prefix(
        "GET /v1/public",
        Answer::bytes(200, "text/html; charset=utf-8", page.as_slice()),
    );
    let request = PublicRequest::new(Method::GET, "chat.example.org", "/host/message/7?seen=1")
        .headers(vec![
            // Those the program owns: a caller cannot push them through a
            // public route (the design's 2.3)…
            ("x-industry-person".to_owned(), b"person-1".to_vec()),
            ("x-industry-viewer".to_owned(), b"window-1".to_vec()),
            ("X-Industry-Login".to_owned(), b"person-1".to_vec()),
            ("X-Industry-Account".to_owned(), b"4711".to_vec()),
            ("X-Industry-Factory".to_owned(), b"acme".to_vec()),
            ("X-Industry-Press".to_owned(), b"an-id".to_vec()),
            ("X-Industry-Caller".to_owned(), b"192.0.2.7".to_vec()),
            ("X-Industry-Caller-Word".to_owned(), b"5ec2e7".to_vec()),
            ("X-Forwarded-For".to_owned(), b"192.0.2.7".to_vec()),
            // …and one that belongs to its caller, and goes on whole.
            ("x-industry-door".to_owned(), b"sig-3".to_vec()),
        ]);
    let answer = caller(&fake)
        .public(request)
        .await
        .expect("the route answers");
    assert_eq!(answer.status, hyper::StatusCode::OK);
    assert_eq!(
        answer
            .headers
            .iter()
            .find(|(n, _)| n == "content-type")
            .map(|(_, v)| v.as_bytes()),
        Some("text/html; charset=utf-8".as_bytes()),
        "the answer's own header, as it came (the design's 2.5)"
    );
    assert_eq!(
        &answer.body.bytes().await.expect("the body ends")[..],
        &page[..]
    );
    // What left the client: the route under the family's head, the
    // people's Host, the caller's own header, and none of the program's
    // own (the design's 2.3, 2.5).
    let seen = fake.requests();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].method, "GET");
    assert_eq!(seen[0].path, "/v1/public/host/message/7");
    assert_eq!(seen[0].query.as_deref(), Some("seen=1"));
    assert_eq!(seen[0].header("host"), Some("chat.example.org"));
    assert_eq!(seen[0].header("x-industry-door"), Some("sig-3"));
    assert_eq!(seen[0].header("x-industry-person"), None);
    assert_eq!(seen[0].header("x-industry-viewer"), None);
    assert_eq!(seen[0].header("x-industry-login"), None);
    assert_eq!(seen[0].header("x-industry-account"), None);
    assert_eq!(seen[0].header("x-industry-factory"), None);
    assert_eq!(seen[0].header("x-industry-press"), None);
    assert_eq!(seen[0].header("x-industry-caller"), None);
    assert_eq!(seen[0].header("x-industry-caller-word"), None);
    assert_eq!(seen[0].header("x-forwarded-for"), None);
    assert!(seen[0].header("x-request-id").is_some(), "made when absent");
}

#[tokio::test]
async fn the_public_answer_keeps_a_header_that_is_no_utf_8() {
    // Byte for byte means the hard case too (the design's 2.5): a value
    // that is no UTF-8 at all — a Latin-1 filename in a disposition —
    // reaches the caller's hands unchanged, and is not dropped for being
    // unreadable.
    use hyper::Method;
    use tehas_interface_inside::PublicRequest;

    let fake = FakeIndustry::start().await.expect("the fake binds");
    // 0xE9 is é in Latin-1 and no start of a UTF-8 sequence.
    let disposition: &[u8] = b"attachment; filename=\"caf\xe9.pdf\"";
    fake.record_prefix(
        "GET /v1/public",
        Answer::bytes(200, "application/octet-stream", "").header(
            "content-disposition",
            bytes::Bytes::from_static(disposition),
        ),
    );
    let answer = caller(&fake)
        .public(PublicRequest::new(
            Method::GET,
            "industry.example.org",
            "/host/file/3",
        ))
        .await
        .expect("the route answers");
    let kept = answer
        .headers
        .iter()
        .find(|(n, _)| n == "content-disposition")
        .expect("the header of unreadable bytes is kept, not dropped");
    assert_eq!(kept.1.as_bytes(), disposition, "the bytes stand");
}

#[tokio::test]
async fn the_public_family_carries_the_method_and_no_body() {
    use hyper::Method;
    use tehas_interface_inside::PublicRequest;

    let fake = FakeIndustry::start().await.expect("the fake binds");
    fake.record_prefix(
        "POST /v1/public",
        Answer::bytes(200, "application/json", "{}"),
    );
    let request = PublicRequest::new(Method::POST, "industry.example.org", "/host/say");
    let answer = caller(&fake)
        .public(request)
        .await
        .expect("the press answers");
    assert_eq!(answer.status, hyper::StatusCode::OK);
    let seen = fake.requests();
    assert_eq!(seen[0].method, "POST");
    assert_eq!(seen[0].path, "/v1/public/host/say");
    assert!(seen[0].body.is_empty());
}
