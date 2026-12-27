//! What a factory holds for a person: the answer that the script of the factory's
//! page asks for, and the page itself, which says nothing of it. What the page then
//! shows is held by `factory-holds.test.html` of the pages crate.

use std::time::Duration;

use serde_json::json;
use tehas_interface_fake_industry::Answer;

use super::plans::{OF_ONE, asked, start};
use super::through_industry::{LANDING, Run, handle};
use super::{hold_problem, unmarked};

const PAGE: &str = "/factory/acme";
const DATA: &str = "/factory/acme/held.json";
const CALL: &str = "/v1/f/acme/held";

/// Two rows, with a space and a field that a reading here would lose, and words that
/// no page is served with.
const ROWS: &str = "{ \"held\":[{\"issue\":12,\"why\":\"parked\",\"text\":\"zqtext <b>a</b>\",\
    \"clear\":\"zqclear\",\"cut\":true},{\"issue\":12,\"why\":\"of-tomorrow\",\"text\":\"\u{2026}\",\
    \"clear\":\"\"}],\"more\":3,\"age\":5,\"unknown\":1}";

fn rows() -> Answer {
    Answer::bytes(200, "application/json", ROWS)
}

fn says(run: &Run, answer: Answer) {
    run.fake().record("GET", CALL, answer);
}

/// A labeller's page is told what industry wrote, byte for byte, by one call that
/// names them; and so is a list that was not read.
#[tokio::test]
async fn what_industry_says_goes_on_as_it_wrote_it() {
    let (run, cookie) = start().await;
    let unread = "{\"held\": null, \"said\": \"It was not read.\"}";
    for body in [ROWS, unread, "{\"held\":[],\"age\":5}"] {
        says(&run, Answer::bytes(200, "application/json", body));
        let before = run.fake().requests().len();
        let got = run.get(LANDING, DATA, Some(&cookie)).await;
        assert_eq!((got.status, got.body.as_str()), (200, body));
        assert_eq!(got.header("cache-control"), Some(OF_ONE));
        let mut calls = asked(&run, before);
        calls.retain(|(path, _)| path == CALL);
        assert_eq!(calls, [(CALL.to_owned(), Some(handle('a')))]);
    }
    run.stop().await;
}

/// Who is refused is told industry's refusal and no word more, and a doubt stays one.
/// An industry without the call is as one that does not answer.
#[tokio::test]
async fn a_refusal_and_a_doubt_go_on_and_an_older_industry_is_quiet() {
    let (run, cookie) = start().await;
    let words = "Only the factory's allowed labellers may ask this.";
    for (status, kind) in [(403, "forbidden"), (404, "not-found"), (503, "unsure")] {
        says(&run, Answer::problem(status, kind, words));
        let got = run.get(LANDING, DATA, Some(&cookie)).await;
        assert_eq!(got.status, status, "{}", got.body);
        let body: serde_json::Value = serde_json::from_str(&got.body).expect("JSON");
        assert_eq!(body["title"], words);
        assert_eq!(body.get("held"), None, "{body}");
    }
    says(
        &run,
        Answer::problem(404, "no-such-call", "No such call.").odd(),
    );
    let got = run.get(LANDING, DATA, Some(&cookie)).await;
    let line = "industry is not answering";
    hold_problem(&got.line(), 503, "not-answering", line);
    run.stop().await;
}

/// The page is the same bytes for the same person whatever the factory holds, whoever
/// they are and whether or not industry has the call, and is drawn without asking.
#[tokio::test]
async fn the_page_as_it_is_served_says_nothing_of_what_waits() {
    let (run, cookie) = start().await;
    for who in [None, Some(cookie.as_str())] {
        let mut pages = Vec::new();
        for answer in [
            rows(),
            Answer::json(&json!({"held": [], "age": 5})),
            Answer::json(&json!({"held": null, "said": "It was not read."})),
            Answer::problem(403, "forbidden", "No."),
            Answer::problem(404, "no-such-call", "No such call.").odd(),
        ] {
            says(&run, answer);
            let got = run.get(LANDING, PAGE, who).await;
            assert_eq!(got.status, 200, "{}", got.body);
            for word in ["zqtext", "zqclear", "What this factory holds", "not read."] {
                assert!(!got.body.contains(word), "{word}: {}", got.body);
            }
            pages.push(unmarked(&got.body));
        }
        assert!(pages.iter().all(|page| *page == pages[0]), "{who:?}");
    }
    assert_eq!(run.fake().arrived("GET", CALL), 0, "the page asked");
    run.stop().await;
}

/// Nobody is told who is not signed in, though anybody may read the repository, and
/// industry is not asked. A name that is no factory has no such answer.
#[tokio::test]
async fn nobody_asks_without_a_sign_in_or_of_no_factory() {
    let (run, cookie) = start().await;
    says(&run, rows());
    let got = run.get(LANDING, DATA, None).await;
    assert_eq!(got.status, 401, "{}", got.body);
    assert!(!got.body.contains("zq"), "{}", got.body);
    assert_eq!(run.fake().arrived("GET", CALL), 0);
    run.fake()
        .record("GET", "/v1/f/none/held", Answer::json(&json!({"held": []})));
    let none = Answer::json(&json!({"reads": "none"}));
    run.fake().record("GET", "/v1/people/reads/none", none);
    let got = run
        .get(LANDING, "/factory/none/held.json", Some(&cookie))
        .await;
    assert_eq!(got.status, 404, "{}", got.body);
    assert_eq!(run.fake().arrived("GET", "/v1/f/none/held"), 0);
    run.stop().await;
}

/// While industry takes its time for this answer, the page and its numbers come.
#[tokio::test]
async fn a_slow_answer_holds_up_neither_the_page_nor_its_numbers() {
    let (run, cookie) = start().await;
    says(&run, rows().after(Duration::from_secs(4)));
    let mut slow = Box::pin(run.get(LANDING, DATA, Some(&cookie)));
    let rest = async {
        while run.fake().arrived("GET", CALL) == 0 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        for path in [PAGE, "/factory/acme/usage.json"] {
            let got = run.get(LANDING, path, Some(&cookie)).await;
            assert_eq!(got.status, 200, "{path}: {}", got.body);
        }
    };
    tokio::select! {
        biased;
        got = &mut slow => panic!("the page waited for it: {}", got.body),
        () = rest => {}
    }
    assert_eq!(slow.as_mut().await.body, ROWS);
    drop(slow);
    run.stop().await;
}
