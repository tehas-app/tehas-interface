//! The client's own laws, as the design's 2.6 splits the answers: what
//! is quiet, what passes with its problem shape, what ends the sessions,
//! and what is industry answering wrong — plus std5 R6's three ways of
//! meeting a fake: it answers, refuses to answer, and answers oddly.

use std::time::Duration;

use http_body_util::BodyExt;
use serde_json::json;
use tehas_interface_fake_industry::{Answer, FakeIndustry};
use tehas_interface_inside::{Call, Error, Inside};

use crate::{caller, has_a_call};

#[tokio::test]
async fn a_socket_that_takes_no_connection_is_quiet() {
    // The ordinary answer of an early boot: no industry, no socket. The
    // page draws plain and sign-in is never blocked by it (rule 4).
    let path = format!("/tmp/tehas-no-such-ui-{}.sock", std::process::id());
    let inside = Inside::new(&path);
    match inside.known(&Call::none()).await {
        Err(Error::Quiet(why)) => assert!(
            why.contains("tehas-no-such-ui"),
            "the quiet names the socket it tried: {why}"
        ),
        other => panic!("no socket is quiet, not {other:?}"),
    }
}

/// std5 R6, the timeout way: industry takes a read and does not answer it, or
/// stops in the middle of the answer. The read ends by itself, and says so.
#[tokio::test]
async fn a_read_that_is_not_answered_ends_by_itself() {
    for n in 0..17 {
        for begins in [false, true] {
            // A stream may stay open once it has begun.
            if begins && [3, 11, 14].contains(&n) {
                continue;
            }
            let answer = match begins {
                true => Answer::json(&json!({})).left_open(),
                false => Answer::never(),
            };
            let fake = FakeIndustry::start().await.expect("the fake binds");
            fake.record_prefix("GET /v1/", answer);
            let inside = caller(&fake);
            // Once the fake has the call, the clock runs ahead.
            let heard = async {
                has_a_call(&fake).await;
                tokio::time::pause();
            };
            let began = tokio::time::Instant::now();
            // Without a limit of its own a read would hang here.
            let asked = tokio::time::timeout(Duration::from_secs(60), read(&inside, n));
            let (got, ()) = tokio::join!(asked, heard);
            let took = began.elapsed().as_secs();
            tokio::time::resume();
            let path = &fake.requests()[0].path;
            let got = got.unwrap_or_else(|_| panic!("{path} has no limit"));
            assert!(
                matches!(&got, Err(Error::Quiet(why)) if why.ends_with("within 10 seconds")),
                "{path}: {got:?}"
            );
            assert!((10..15).contains(&took), "{path}: {took} s");
        }
    }
}

/// Each of the reads by its place, 17 with the annexes.
async fn read(inside: &Inside, n: usize) -> Result<(), Error> {
    let call = &Call::none();
    match n {
        0 => inside.hello(call).await.map(drop),
        1 => inside.status(call).await.map(drop),
        2 => inside.usage(call).await.map(drop),
        3 => inside.live(None, None, call).await.map(drop),
        4 => inside.known(call).await.map(drop),
        5 => inside.activity(call).await.map(drop),
        6 => inside.line(call).await.map(drop),
        7 => inside.factories(call).await.map(drop),
        8 => inside.milestones("acme", call).await.map(drop),
        9 => inside.releases("acme", call).await.map(drop),
        10 => inside.ticket("acme", 9, call).await.map(drop),
        11 => {
            let opened = inside.ticket_events("acme", 9, None, call).await;
            opened.map(drop)
        }
        12 => inside.lines("acme", None, call).await.map(drop),
        13 => inside.queue("acme", call).await.map(drop),
        14 => inside.events("acme", None, None, call).await.map(drop),
        15 => inside.waits("acme", call).await.map(drop),
        _ => inside.annexes(call).await.map(drop),
    }
}

/// A stream that has begun may say nothing for as long as it likes.
#[tokio::test]
async fn an_open_stream_has_no_limit() {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    let quiet = Answer::bytes(200, "text/event-stream", ": hello\n\n").left_open();
    fake.record("GET", "/v1/live", quiet);
    let inside = caller(&fake);
    let mut live = inside.live(None, None, &Call::none()).await.expect("4");
    tokio::time::pause();
    let hour = Duration::from_secs(3600);
    assert!(tokio::time::timeout(hour, live.next()).await.is_err());
}

#[tokio::test]
async fn an_answer_of_words_that_are_not_http_is_quiet() {
    // std5 R6, the odd way: industry answers, but in words no parser can
    // read. That is industry not answering, and it must fail as such —
    // loudly as quiet, never as a panic.
    let fake = FakeIndustry::garbled().await.expect("the fake binds");
    match caller(&fake).known(&Call::none()).await {
        Err(Error::Quiet(_)) => {}
        other => panic!("garbage is quiet, not {other:?}"),
    }
}

#[tokio::test]
async fn a_503_is_quiet_like_the_no_socket_it_sounds_like() {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    fake.record(
        "GET",
        "/v1/status",
        Answer::problem(503, "not-read-yet", "the workshop is not answering"),
    );
    match caller(&fake).status(&Call::none()).await {
        Err(Error::Quiet(_)) => {}
        other => panic!("a 503 is quiet, not {other:?}"),
    }
}

#[tokio::test]
async fn any_5xx_is_quiet_too() {
    // 503 is the named one; a 500 says the same thing about the page:
    // industry is not answering usefully (the design's 2.6).
    let fake = FakeIndustry::start().await.expect("the fake binds");
    fake.record(
        "GET",
        "/v1/known",
        Answer::problem(500, "broke", "it broke").odd(),
    );
    match caller(&fake).known(&Call::none()).await {
        Err(Error::Quiet(_)) => {}
        other => panic!("a 500 is quiet, not {other:?}"),
    }
}

#[tokio::test]
async fn a_problem_passes_to_the_page_with_its_shape() {
    // 423, the control lock, above all (the design's 2.6): the page reads
    // the status and the kind and says which.
    let fake = FakeIndustry::start().await.expect("the fake binds");
    fake.record(
        "GET",
        "/v1/known",
        Answer::problem(423, "locked", "the control lock holds the queue").odd(),
    );
    match caller(&fake).known(&Call::none()).await {
        Err(e @ Error::Problem { .. }) => {
            let Error::Problem {
                status,
                kind,
                title,
                detail,
                body: _,
            } = &e
            else {
                unreachable!("matched above")
            };
            assert_eq!(status.as_u16(), 423);
            assert_eq!(kind.as_deref(), Some("locked"));
            assert_eq!(title.as_deref(), Some("the control lock holds the queue"));
            assert!(detail.is_none(), "the problem wrote no detail");
            assert!(format!("{e}").contains("locked"), "the line names the kind");
        }
        other => panic!("a 423 passes as its problem, not {other:?}"),
    }
}

#[tokio::test]
async fn the_signed_out_answer_ends_the_sessions() {
    // The 401 that means something of its own: the program ends every
    // session of that login (the design's 2.6) — so the client must hand
    // it apart from the passing problems, not as one more 401.
    let fake = FakeIndustry::start().await.expect("the fake binds");
    fake.record(
        "GET",
        "/v1/activity",
        Answer::problem(
            401,
            "signed-out",
            "the provider no longer takes this credential",
        ),
    );
    match caller(&fake).activity(&Call::none()).await {
        Err(Error::SignedOut { body }) => {
            let body = String::from_utf8_lossy(&body);
            assert!(body.contains("no longer takes"), "industry's words: {body}");
        }
        other => panic!("signed-out is its own answer, not {other:?}"),
    }
}

/// The one rule for `signed-out`: the kind after the last `/` or `:`, on a
/// 401 that is a JSON problem, and nothing that only comes near it.
#[tokio::test]
async fn signed_out_is_one_exact_kind_on_a_401_problem() {
    const PROBLEM: &str = "application/problem+json";
    let urn = r#"{"type":"urn:tehas:industry:signed-out","title":"t"}"#;
    let url = r#"{"type":"https://interface.tehas/problems/signed-out"}"#;
    for (status, content_type, body, ends) in [
        (401, PROBLEM, urn, true),
        (401, "application/problem+json; charset=utf-8", url, true),
        (
            401,
            PROBLEM,
            r#"{"type":"urn:tehas:industry:x-signed-out"}"#,
            false,
        ),
        (
            401,
            PROBLEM,
            r#"{"type":"https://x/signed-out/more"}"#,
            false,
        ),
        (401, PROBLEM, r#"{"type":"urn:x:signed-out/more"}"#, false),
        (
            401,
            PROBLEM,
            r#"{"type":"urn:x:gone","title":"signed-out"}"#,
            false,
        ),
        (401, PROBLEM, r#"{"title":"signed-out"}"#, false),
        (401, PROBLEM, "urn:tehas:industry:signed-out", false),
        (401, "application/json", urn, false),
        (403, PROBLEM, urn, false),
    ] {
        let fake = FakeIndustry::start().await.expect("the fake binds");
        let answer = Answer::bytes(status, content_type, body).odd();
        fake.record("GET", "/v1/line", answer);
        match caller(&fake).line(&Call::none()).await {
            Err(Error::SignedOut { .. }) => assert!(ends, "{status} {body}"),
            Err(Error::Problem { .. }) => assert!(!ends, "{status} {body}"),
            other => panic!("{status} {body}: {other:?}"),
        }
    }
}

#[tokio::test]
async fn an_other_401_is_a_problem_like_the_rest() {
    // Only the signed-out type ends sessions; a 401 of another kind is
    // one of the answers to pass.
    let fake = FakeIndustry::start().await.expect("the fake binds");
    fake.record(
        "GET",
        "/v1/factories",
        Answer::problem(401, "sign-in", "this call names no person"),
    );
    match caller(&fake).factories(&Call::none()).await {
        Err(Error::Problem { status, kind, .. }) => {
            assert_eq!(status.as_u16(), 401);
            assert_eq!(kind.as_deref(), Some("sign-in"));
        }
        other => panic!("a plain 401 passes as a problem, not {other:?}"),
    }
}

#[tokio::test]
async fn a_call_the_fake_holds_nothing_for_is_a_404_problem() {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    match caller(&fake).line(&Call::none()).await {
        Err(Error::Problem { status, kind, .. }) => {
            assert_eq!(status.as_u16(), 404);
            assert_eq!(kind.as_deref(), Some("no-answer"));
        }
        other => panic!("nothing recorded answers 404, not {other:?}"),
    }
}

#[tokio::test]
async fn an_answer_that_is_not_the_model_names_its_endpoint() {
    // Industry answered — so this is not quiet: it answered wrongly, and
    // the error says which endpoint and why (the design's 2.6: one
    // install, so one of the two sides is the bug).
    let fake = FakeIndustry::start().await.expect("the fake binds");
    fake.record(
        "GET",
        "/v1/line",
        Answer::json(&json!({"head": 5, "columns": [], "rows": []})).odd(),
    );
    match caller(&fake).line(&Call::none()).await {
        Err(Error::Answer { endpoint, why }) => {
            assert_eq!(endpoint, "8 line");
            assert!(why.contains("does not read"), "and says so: {why}");
        }
        other => panic!("a wrong model is a named answer, not {other:?}"),
    }
}

#[tokio::test]
async fn a_live_that_answers_no_stream_is_named() {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    fake.record("GET", "/v1/live", Answer::json(&json!([])).odd());
    match caller(&fake).live(None, None, &Call::none()).await {
        Err(Error::Answer { endpoint, why }) => {
            assert_eq!(endpoint, "4 live");
            assert!(
                why.contains("text/event-stream"),
                "and says what was missing: {why}"
            );
        }
        other => panic!("a stream-shaped answer is a named answer, not {other:?}"),
    }
}

#[tokio::test]
async fn the_request_id_is_made_when_absent_and_carried_when_brought() {
    // The design's 2.3, the third header of every call.
    let fake = FakeIndustry::start().await.expect("the fake binds");
    fake.record(
        "GET",
        "/v1/known",
        Answer::json(&json!({"factories": [], "repos": {}, "endpoints": []})),
    );
    let inside = caller(&fake);
    inside.known(&Call::none()).await.expect("the first call");
    inside
        .known(&Call::with_request_id("r-7"))
        .await
        .expect("the second call");
    let seen = fake.requests();
    assert_eq!(seen.len(), 2);
    let made = seen[0].header("x-request-id").expect("made when absent");
    assert!(!made.is_empty(), "the made id says something");
    assert_ne!(
        made,
        seen[1].header("x-request-id").expect("the second id"),
        "two calls, two ids"
    );
    assert_eq!(
        seen[1].header("x-request-id"),
        Some("r-7"),
        "brought rides along"
    );
}

#[tokio::test]
async fn a_factory_name_beyond_a_query_never_reaches_the_socket() {
    // The `?factory=` is written from a name, so a name that could carry
    // a second field or a path is refused before anything leaves (the
    // design's 2.4 endpoint 4 asks a factory).
    let fake = FakeIndustry::start().await.expect("the fake binds");
    match caller(&fake)
        .live(Some("acme&x=1"), None, &Call::none())
        .await
    {
        Err(Error::Answer { endpoint, .. }) => assert_eq!(endpoint, "4 live"),
        other => panic!("a name beyond a query is refused, not {other:?}"),
    }
    assert!(
        fake.requests().is_empty(),
        "and it never reached the socket"
    );
}

#[tokio::test]
async fn the_public_family_passes_its_error_statuses_through() {
    // The public routes keep their addresses, so a 404 of industry's is
    // the page's answer, not a client error (the design's 2.5, 2.6).
    let fake = FakeIndustry::start().await.expect("the fake binds");
    fake.record_prefix(
        "GET /v1/public",
        Answer::problem(404, "no-route", "industry has no such route"),
    );
    let answer = caller(&fake)
        .public(tehas_interface_inside::PublicRequest::new(
            hyper::Method::GET,
            "industry.example.org",
            "/host/gone",
        ))
        .await
        .expect("the route answers, as 404 or as anything");
    assert_eq!(answer.status, hyper::StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_public_5xx_goes_on_whole_and_no_answer_is_quiet() {
    // The family's answers go on as they stand, a 5xx with its words too;
    // only where there is none is it quiet (the design's 2.6).
    let fake = FakeIndustry::start().await.expect("the fake binds");
    fake.record_prefix(
        "GET /v1/public",
        Answer::problem(503, "not-there", "the workshop is not answering"),
    );
    let inside = caller(&fake);
    let ask = || {
        let get = hyper::Method::GET;
        let (host, path) = ("industry.example.org", "/host/message/7");
        inside.public(tehas_interface_inside::PublicRequest::new(get, host, path))
    };
    let answer = ask().await.expect("a 5xx is an answer");
    assert_eq!(answer.status, hyper::StatusCode::SERVICE_UNAVAILABLE);
    let body = answer.body.collect().await.expect("its body").to_bytes();
    let body = String::from_utf8_lossy(&body);
    assert!(body.contains("the workshop is not answering"), "{body}");
    fake.stop();
    match ask().await {
        Err(Error::Quiet(_)) => {}
        other => panic!("no answer is quiet, not {other:?}"),
    }
}

#[tokio::test]
async fn a_401_that_is_no_json_is_a_problem_and_ends_nothing() {
    // Only the signed-out problem ends sessions (the design's 2.6): a
    // 401 whose body does not even read as a problem is one of the
    // answers to pass, with its status and nothing else.
    let fake = FakeIndustry::start().await.expect("the fake binds");
    fake.record(
        "GET",
        "/v1/activity",
        Answer::bytes(401, "text/plain", "gone").odd(),
    );
    match caller(&fake).activity(&Call::none()).await {
        Err(Error::Problem { status, kind, .. }) => {
            assert_eq!(status.as_u16(), 401);
            assert!(kind.is_none(), "no problem type to read: {kind:?}");
        }
        other => panic!("an unreadable 401 is a passed problem, not {other:?}"),
    }
}

/// An answer that is held whole has a longest length, and one byte more is
/// none, with its length named ahead or not. A refusal has the same.
#[tokio::test]
async fn a_read_has_a_longest_answer() {
    const LONGEST: usize = 64 << 20;
    let fake = FakeIndustry::start().await.expect("the fake binds");
    let inside = caller(&fake);
    let with = |status: u16, length: usize| {
        let text = format!("\"{}\"", "x".repeat(length - 2));
        Answer::bytes(status, "application/json", text)
    };
    let of = |length: usize| with(200, length);
    fake.record("GET", "/v1/factories", of(LONGEST));
    let whole = inside.factories(&Call::none()).await.expect("it fits");
    assert_eq!(whole.0.len(), LONGEST);
    let refusal = with(403, LONGEST + 1).odd();
    for over in [of(LONGEST + 1), of(LONGEST + 1).left_open(), refusal] {
        fake.record("GET", "/v1/factories", over);
        let got = inside.factories(&Call::none()).await;
        assert!(
            matches!(&got, Err(Error::Answer { why, .. }) if why.ends_with("over 64 MiB")),
            "{:?}",
            got.map(|b| b.0.len())
        );
    }
    // The two that industry reads on its own clock, their "not yet" too.
    let long = |e: &Error| matches!(e, Error::Answer { why, .. } if why.ends_with("over 64 MiB"));
    for status in [200, 503] {
        for path in ["/v1/usage", "/v1/activity"] {
            fake.record("GET", path, with(status, LONGEST + 1).odd());
        }
        let usage = inside.usage(&Call::none()).await.expect_err("too long");
        assert!(long(&usage), "{status}: {usage:?}");
        let activity = inside.activity(&Call::none()).await;
        let activity = activity.expect_err("too long");
        assert!(long(&activity), "{status}: {activity:?}");
    }
}

/// The host of a passed-on call goes out as part of an address, so it is a
/// name with a port or without one, and nothing else leaves.
#[tokio::test]
async fn a_public_call_goes_out_for_a_host_and_for_nothing_else() {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    fake.record_prefix("GET /v1/public", Answer::bytes(200, "text/plain", "ok"));
    let inside = caller(&fake);
    let ask = |host: &str| {
        let get = hyper::Method::GET;
        inside.public(tehas_interface_inside::PublicRequest::new(get, host, "/x"))
    };
    let odd = [
        "", ":80", "a:", "a?b", "a#b", "a:1:2", "a:x", "p@a", "a/b", "a b",
    ];
    for host in odd {
        let got = ask(host).await;
        assert!(
            matches!(got, Err(Error::Answer { .. })),
            "{host:?}: {got:?}"
        );
    }
    assert!(fake.requests().is_empty());
    for host in ["chat.example.org", "Chat.example.org:8490"] {
        ask(host).await.expect(host);
        let seen = fake.requests().pop().expect("it left");
        assert_eq!(seen.header("host"), Some(host));
    }
}

#[tokio::test]
async fn the_two_headers_are_stripped_whatever_their_case() {
    // Header names are case-insensitive on the wire, and the strip of
    // the program's two is no case-sensitive trick (the design's 2.3).
    let fake = FakeIndustry::start().await.expect("the fake binds");
    fake.record_prefix(
        "GET /v1/public",
        Answer::bytes(200, "text/html", "<p>as sent</p>"),
    );
    let request = tehas_interface_inside::PublicRequest::new(
        hyper::Method::GET,
        "chat.example.org",
        "/host/message/7",
    )
    .headers(vec![
        ("X-Industry-Person".to_owned(), b"person-1".to_vec()),
        ("X-INDUSTRY-VIEWER".to_owned(), b"window-1".to_vec()),
    ]);
    caller(&fake)
        .public(request)
        .await
        .expect("the route answers");
    let seen = fake.requests();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].header("x-industry-person"), None, "no case passes");
    assert_eq!(seen[0].header("x-industry-viewer"), None, "no case passes");
}

#[tokio::test]
async fn the_framing_headers_never_ride_a_public_call() {
    // The transport between here and industry reframes what it sends:
    // a brought content-length or transfer-encoding would conflict with
    // the body's real shape, a brought Host with the authority the
    // people's host just wrote. None of them pass, and the Host that
    // does is the request's own (the design's 2.5).
    let fake = FakeIndustry::start().await.expect("the fake binds");
    fake.record_prefix(
        "GET /v1/public",
        Answer::bytes(200, "text/html", "<p>as sent</p>"),
    );
    let request = tehas_interface_inside::PublicRequest::new(
        hyper::Method::GET,
        "chat.example.org",
        "/host/message/7",
    )
    .headers(vec![
        ("content-length".to_owned(), b"999".to_vec()),
        ("transfer-encoding".to_owned(), b"chunked".to_vec()),
        ("connection".to_owned(), b"close".to_vec()),
        ("keep-alive".to_owned(), b"timeout=5".to_vec()),
        ("upgrade".to_owned(), b"websocket".to_vec()),
        ("host".to_owned(), b"somewhere.else.example.org".to_vec()),
    ]);
    caller(&fake)
        .public(request)
        .await
        .expect("the route answers, framed as the client frames it");
    let seen = fake.requests();
    assert_eq!(seen.len(), 1);
    for name in [
        "content-length",
        "transfer-encoding",
        "connection",
        "keep-alive",
        "upgrade",
    ] {
        assert_eq!(seen[0].header(name), None, "{name} is the transport's");
    }
    assert_eq!(
        seen[0].header("host"),
        Some("chat.example.org"),
        "the people's Host, from the authority — not the brought one"
    );
}

#[tokio::test]
async fn the_public_call_carries_a_brought_request_id_once() {
    // The making of x-request-id on the public family has two sides too
    // (the design's 2.3): a brought one rides, and is not doubled by a
    // made one.
    let fake = FakeIndustry::start().await.expect("the fake binds");
    fake.record_prefix(
        "GET /v1/public",
        Answer::bytes(200, "text/html", "<p>as sent</p>"),
    );
    let request = tehas_interface_inside::PublicRequest::new(
        hyper::Method::GET,
        "chat.example.org",
        "/host/message/7",
    )
    .headers(vec![("x-request-id".to_owned(), b"r-9".to_vec())]);
    caller(&fake)
        .public(request)
        .await
        .expect("the route answers");
    let seen = &fake.requests()[0];
    assert_eq!(seen.header("x-request-id"), Some("r-9"));
    let n = seen
        .headers
        .iter()
        .filter(|(name, _)| name == "x-request-id")
        .count();
    assert_eq!(n, 1, "brought once, sent once");
}
