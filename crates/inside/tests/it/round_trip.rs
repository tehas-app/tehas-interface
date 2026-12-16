//! The law ticket #105 was made for: each endpoint round-trips its model
//! over the fake. A value goes in as the JSON industry will answer it and
//! comes back on the client as the same `crates/model` value — the wire,
//! the paths, the framing and the codecs all proven together, the way
//! both sides will meet them (the design's 2.2: no schema file, one crate
//! compiled by both).

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use tehas_interface_fake_industry::{Answer, FakeIndustry, Frame};
use tehas_interface_model::Endpoint;
use tehas_interface_model::Known;
use tehas_interface_model::LineRows;
use tehas_interface_model::achievements::{Cards, Head, Mark, Tokens};
use tehas_interface_model::activity::Act;
use tehas_interface_model::annexes::{Annex, Annexes};
use tehas_interface_model::hello::{Hello, Limits, Origin, OriginSite};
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
                site: OriginSite::Landing,
            },
            Origin {
                host: "chat.example.org".to_owned(),
                site: OriginSite::Chat,
            },
            Origin {
                host: "acme-host.example.org".to_owned(),
                site: OriginSite::Host {
                    factory: "acme".to_owned(),
                },
            },
            Origin {
                host: "obeya-view.example.org".to_owned(),
                site: OriginSite::AnnexView {
                    annex: "obeya".to_owned(),
                },
            },
        ],
        factories: vec!["acme".to_owned()],
        limits: Limits {
            say_body_max: 27_962_976,
        },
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

fn card_value() -> tehas_interface_model::achievements::Card {
    tehas_interface_model::achievements::Card {
        factory: "acme".to_owned(),
        issue: 101,
        title: "The Interface as its own program".to_owned(),
        description: "People meet one program.".to_owned(),
        closed_at: 1_797_000_000,
        epic: false,
        parts: Vec::new(),
        parts_done: 0,
        hours: Some(3.4),
        seconds: Some(12_240),
        throughput: Some(420.0),
        lines: Some(1_428),
        parts_per_day: None,
        success: Some(66),
        mark: Mark::Silver,
        tokens: Some(Tokens {
            input: 1_200,
            output: 300,
        }),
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

#[tokio::test]
async fn the_status_document_round_trips_as_the_public_one() {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    // The copy of industry's own sample, as the model's tests read it: the
    // design's 2.2 answers this document as it is.
    let sample: serde_json::Value =
        serde_json::from_str(include_str!("../../../../api/status.sample.json"))
            .expect("the sample reads");
    let wanted: status::View = serde_json::from_value(sample.clone()).expect("the view reads");
    fake.record("GET", "/v1/status", Answer::json(&sample));
    let got = caller(&fake)
        .status(&tehas_interface_inside::Call::none())
        .await;
    assert_eq!(got.expect("the status reads"), wanted);
}

#[tokio::test]
async fn the_usage_answer_round_trips_through_its_reader() {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    let wanted = Usage::try_from(usage_answer()).expect("the answer reads as usage");
    fake.record("GET", "/v1/usage", Answer::json(&on_the_wire(&wanted)));
    let got = caller(&fake)
        .usage(&tehas_interface_inside::Call::none())
        .await;
    let got = got.expect("the usage reads");
    assert_eq!(got.at, wanted.at);
    assert_eq!(got.answer(), wanted.answer());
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
        ]),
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
    assert_eq!(got.expect("known reads"), wanted);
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
    fake.record("GET", "/v1/activity", Answer::json(&on_the_wire(&wanted)));
    let got = caller(&fake)
        .activity(&tehas_interface_inside::Call::none())
        .await;
    assert_eq!(got.expect("the acts read"), wanted);
}

#[tokio::test]
async fn the_achievements_round_trips() {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    let wanted = Cards {
        epics: Vec::new(),
        tickets: vec![card_value()],
        heads: vec![Head {
            factory: Some("acme".to_owned()),
            epics: 1,
            tickets: 2,
            uncredited: Some(1),
            hours: Some(3.4),
            tokens: Some(Tokens {
                input: 1_200,
                output: 300,
            }),
            success: Some(66),
            unreadable: None,
        }],
    };
    fake.record(
        "GET",
        "/v1/achievements",
        Answer::json(&on_the_wire(&wanted)),
    );
    let got = caller(&fake)
        .achievements(&tehas_interface_inside::Call::none())
        .await;
    assert_eq!(got.expect("the cards read"), wanted);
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
    assert_eq!(got.expect("the line reads"), wanted);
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
            },
            Annex {
                name: "grizzly".to_owned(),
                origin: "http://127.0.0.1:8321".to_owned(),
                view_origin: None,
                served: false,
                pinned: None,
            },
        ],
    };
    fake.record("GET", "/v1/annexes", Answer::json(&on_the_wire(&wanted)));
    let got = caller(&fake)
        .annexes(&tehas_interface_inside::Call::none())
        .await;
    assert_eq!(got.expect("the annexes read"), wanted);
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
            // The two the program owns: a caller cannot push them through a
            // public route (the design's 2.3)…
            ("x-industry-person".to_owned(), "person-1".to_owned()),
            ("x-industry-viewer".to_owned(), "window-1".to_owned()),
            // …and one that belongs to its caller, and goes on whole.
            ("x-industry-door".to_owned(), "sig-3".to_owned()),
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
    // two (the design's 2.3, 2.5).
    let seen = fake.requests();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].method, "GET");
    assert_eq!(seen[0].path, "/v1/public/host/message/7");
    assert_eq!(seen[0].query.as_deref(), Some("seen=1"));
    assert_eq!(seen[0].header("host"), Some("chat.example.org"));
    assert_eq!(seen[0].header("x-industry-door"), Some("sig-3"));
    assert_eq!(seen[0].header("x-industry-person"), None);
    assert_eq!(seen[0].header("x-industry-viewer"), None);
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
async fn the_public_family_carries_the_method_and_the_body() {
    use hyper::Method;
    use tehas_interface_inside::PublicRequest;

    let fake = FakeIndustry::start().await.expect("the fake binds");
    fake.record_prefix(
        "POST /v1/public",
        Answer::bytes(200, "application/json", "{}"),
    );
    let said = b"{\"word\":\"the operator spoke\"}";
    let request = PublicRequest::new(Method::POST, "industry.example.org", "/host/say")
        .bytes_body(bytes::Bytes::from_static(&said[..]));
    let answer = caller(&fake)
        .public(request)
        .await
        .expect("the press answers");
    assert_eq!(answer.status, hyper::StatusCode::OK);
    let seen = fake.requests();
    assert_eq!(seen[0].method, "POST");
    assert_eq!(seen[0].path, "/v1/public/host/say");
    assert_eq!(&seen[0].body[..], &said[..], "the body left whole");
}
