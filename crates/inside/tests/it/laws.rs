//! The client's own laws, as the design's 2.6 splits the answers: what
//! is quiet, what passes with its problem shape, what ends the sessions,
//! and what is industry answering wrong — plus std5 R6's three ways of
//! meeting a fake: it answers, refuses to answer, and answers oddly.

use std::time::Duration;

use serde_json::json;
use tehas_interface_fake_industry::{Answer, FakeIndustry};
use tehas_interface_inside::{Call, Error, Inside};

use crate::caller;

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

#[tokio::test]
async fn a_quiet_industry_holds_the_call_until_the_caller_gives_up() {
    // std5 R6, the timeout way: the fake accepts and never answers, and
    // the client holds no clock of its own — the caller's timeout ends
    // the call. That the wait was real is shown by the reach: the fake
    // took the connection.
    let fake = FakeIndustry::silent().await.expect("the fake binds");
    let inside = caller(&fake);
    let waited =
        tokio::time::timeout(Duration::from_millis(500), inside.known(&Call::none())).await;
    assert!(
        waited.is_err(),
        "a call into silence is ended by the caller, not the client"
    );
    assert_eq!(fake.connections(), 1, "the quiet call did reach the socket");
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
        Answer::problem(503, "not-there", "the workshop is not answering"),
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
        Answer::problem(500, "broke", "it broke"),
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
        Answer::problem(423, "locked", "the control lock holds the queue"),
    );
    match caller(&fake).known(&Call::none()).await {
        Err(e @ Error::Problem { .. }) => {
            let Error::Problem {
                status,
                kind,
                title,
                detail,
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
        Err(Error::SignedOut) => {}
        other => panic!("signed-out is its own answer, not {other:?}"),
    }
}

#[tokio::test]
async fn an_other_401_is_a_problem_like_the_rest() {
    // Only the signed-out type ends sessions; a 401 of another kind is
    // one of the answers to pass.
    let fake = FakeIndustry::start().await.expect("the fake binds");
    fake.record(
        "GET",
        "/v1/activity",
        Answer::problem(401, "no-credential", "this call names no person"),
    );
    match caller(&fake).activity(&Call::none()).await {
        Err(Error::Problem { status, kind, .. }) => {
            assert_eq!(status.as_u16(), 401);
            assert_eq!(kind.as_deref(), Some("no-credential"));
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
        Answer::json(&json!({"head": 5, "columns": [], "rows": []})),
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
    fake.record("GET", "/v1/live", Answer::json(&json!([])));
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
