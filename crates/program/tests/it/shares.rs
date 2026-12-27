//! The pages of a person who opens many at once while industry takes two seconds over
//! each read, as it may while a word about the person is to come, and the pages of
//! others beside them.

use std::time::{Duration, Instant};

use futures_util::future::join_all;
use serde_json::json;
use tehas_interface_fake_industry::Answer;

use super::pages::fixture;
use super::through_industry::{LANDING, Run, handle, known};

/// How long industry holds a read.
const HOLD: Duration = Duration::from_millis(2003);
/// How many pages of one person are drawn at once.
const PAGES: usize = 8;
/// What a page may take beyond the time that it takes alone.
const MORE: Duration = Duration::from_millis(900);

/// The program over an industry that holds each read of a landing page, and as many
/// people who are signed in.
async fn held(people: u8) -> (Run, Vec<String>) {
    let run = Run::with(&["acme"]).await;
    let annexes = json!({"annexes": []});
    let line = json!({
        "head": "all current",
        "columns": ["acme"],
        "rows": [["requests", [["acme", "3", false]]]],
    });
    for (read, answer) in [
        ("status", Answer::json(&fixture("status.json"))),
        ("usage", Answer::json(&fixture("usage.json"))),
        ("activity", Answer::json(&json!([]))),
        ("line", Answer::json(&line)),
        ("annexes", Answer::json(&annexes)),
        ("known", known(&["acme"])),
    ] {
        let path = format!("/v1/{read}");
        run.fake().record("GET", &path, answer.after(HOLD));
    }
    let yes = Answer::json(&json!({"reads": "yes"}));
    run.fake().record("GET", "/v1/people/reads/acme", yes);
    let mut cookies = Vec::new();
    for n in 1..=people {
        run.signs_in(&format!("person-{n}"), &handle(char::from(b'0' + n)));
        cookies.push(run.sign_in(LANDING).await);
    }
    (run, cookies)
}

/// `path` for `cookie`: how long it took, and the page.
async fn opens(run: &Run, path: &str, cookie: Option<&str>) -> (Duration, String) {
    let from = Instant::now();
    let got = run.get(LANDING, path, cookie).await;
    assert_eq!(got.status, 200, "{path}: {}", got.body);
    (from.elapsed(), got.body)
}

/// The landing pages of `cookie`, all at once.
async fn all(run: &Run, cookie: &str) -> Vec<(Duration, String)> {
    let one = |_| opens(run, "/", Some(cookie));
    join_all((0..PAGES).map(one)).await
}

/// As many landing pages as one person may have drawn at once ask for three times
/// their share of the reads. All come, later and with nothing missing.
#[tokio::test]
async fn all_the_pages_of_one_person_come_whole() {
    let (run, cookies) = held(1).await;
    let (alone, whole) = opens(&run, "/", Some(&cookies[0])).await;
    assert!(alone < HOLD + MORE, "{alone:?}");
    assert!(!whole.contains("not answering"), "{whole}");
    let pages = all(&run, &cookies[0]).await;
    let times: Vec<_> = pages.iter().map(|(took, _)| *took).collect();
    println!("alone {alone:?}, {PAGES} at once {times:?}");
    for (took, page) in pages {
        assert_eq!(page, whole, "after {took:?}");
        assert!(took < 3 * HOLD + MORE, "{times:?}");
    }
    run.stop().await;
}

/// Beside four such people another person's page and a visitor's take the time that
/// they take alone, and all of the four's come whole too.
#[tokio::test]
async fn four_people_with_all_their_pages_hold_up_nobody_else() {
    let (run, cookies) = held(5).await;
    let public = "/factory/acme";
    let (own, whole) = opens(&run, "/", Some(&cookies[4])).await;
    let (visits, seen) = opens(&run, public, None).await;
    let four = join_all(cookies[..4].iter().map(|cookie| all(&run, cookie)));
    let others = async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        tokio::join!(
            opens(&run, "/", Some(&cookies[4])),
            opens(&run, public, None)
        )
    };
    let (four, (person, visitor)) = tokio::join!(four, others);
    let longest = four.iter().flatten().map(|(took, _)| *took).max();
    println!(
        "a person alone {own:?}, beside the four {:?}; a visitor {visits:?}, {:?}; \
         the last page of the four {longest:?}",
        person.0, visitor.0
    );
    assert_eq!(person.1, whole);
    assert!(person.0 < own + MORE, "{:?} for {own:?}", person.0);
    assert_eq!(visitor.1, seen);
    assert!(visitor.0 < visits + MORE, "{:?} for {visits:?}", visitor.0);
    for page in four.iter().flatten() {
        assert!(!page.1.contains("not answering"), "{}", page.1);
        assert_eq!(page.1.len(), whole.len());
    }
    run.stop().await;
}
