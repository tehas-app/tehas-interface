//! A page whose question about the annexes fails at once asks it once more, so that
//! the annexes' entries stay in its menu.

use std::time::Duration;

use serde_json::json;
use tehas_interface_fake_industry::Answer;

use super::reader::hold_sign_in;
use super::sessions::Got;
use super::through_industry::{LANDING, Run, handle, signed_out};
use super::until;

const ANNEXES: &str = "/v1/annexes";
/// What the menu has of the annex, and no page has without its answer.
const ENTRY: &str = "Example memos";
/// How late the first answer comes here: time to change what industry says next.
const SOON: Duration = Duration::from_millis(300);
/// Later than an answer may be for its question to be asked once more.
const LATE: Duration = Duration::from_millis(1300);

fn good() -> Answer {
    Answer::json(&json!({"annexes": [{
        "name": "green",
        "origin": "http://green.example",
        "view_origin": "http://green-view.example",
        "served": true,
        "pinned": "v1.1.0",
        "factories": ["acme"],
        "menu": [{"id": "memos", "title": ENTRY, "order": 1, "path": "/memo/{factory}"}],
        "page": null,
    }]}))
}

fn refused(status: u16) -> Answer {
    Answer::problem(status, "internal", "No.").odd()
}

async fn start() -> (Run, String) {
    let run = Run::start().await;
    run.signs_in("person-1", &handle('a'));
    let cookie = run.sign_in(LANDING).await;
    (run, cookie)
}

/// The room of `cookie`, where industry has `first` for the first question about the
/// annexes and `then` for the next, and `meanwhile` is done between the two. With it,
/// how often industry was asked.
async fn room(
    run: &Run,
    cookie: &str,
    (first, then): (Answer, Answer),
    meanwhile: impl Future<Output = ()>,
) -> (Got, usize) {
    let before = run.fake().arrived("GET", ANNEXES);
    run.fake().record("GET", ANNEXES, first);
    let next = async {
        until(ANNEXES, || run.fake().arrived("GET", ANNEXES) > before).await;
        run.fake().record("GET", ANNEXES, then);
        meanwhile.await;
    };
    let (got, ()) = tokio::join!(run.get(LANDING, "/room", Some(cookie)), next);
    (got, run.fake().arrived("GET", ANNEXES) - before)
}

/// The connection breaks before the answer or within it, or industry answers a 5xx, and
/// the next answer is good: the entry stands in the page. Both questions are the person's.
#[tokio::test]
async fn the_entry_stands_in_the_page_when_the_second_answer_is_good() {
    let (run, cookie) = start().await;
    for (what, first) in [
        ("cut off", good().cut_off()),
        ("broken off", good().broken_off()),
        ("a 500", refused(500)),
        ("a 503", refused(503)),
    ] {
        let both = (first.after(SOON), good());
        let (got, asked) = room(&run, &cookie, both, async {}).await;
        assert_eq!((got.status, asked), (200, 2), "{what}: {}", got.body);
        assert!(got.body.contains(ENTRY), "{what}: {}", got.body);
    }
    let calls = run.fake().requests();
    let who = calls.iter().filter(|c| c.path == ANNEXES);
    let person = handle('a');
    for call in who {
        assert_eq!(call.header("x-industry-person"), Some(&*person));
    }
    run.stop().await;
}

/// Both answers fail: the page comes without the entry, industry is asked no third
/// time, and the log says it once. This test runs itself once more, to read what the
/// program writes.
#[tokio::test]
async fn a_page_with_no_answer_twice_comes_without_the_entry_and_the_log_says_it_once() {
    const INNER: &str = "TEHAS_INTERFACE_TEST_MENU_LOG";
    if std::env::var_os(INNER).is_none() {
        let me = std::env::current_exe().expect("this test's program");
        let name = "menu_again::\
                    a_page_with_no_answer_twice_comes_without_the_entry_and_the_log_says_it_once";
        let mut again = std::process::Command::new(me);
        again.args(["--exact", name, "--nocapture"]).env(INNER, "1");
        let out = again.output().expect("it does not run");
        let log = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{log}");
        let lines: Vec<&str> = log.lines().filter(|l| l.contains("the annexes")).collect();
        let line = "industry-interface: the annexes were not read, so no view is shown: \
                    industry is not answering";
        assert_eq!(lines, [line], "{log}");
        return;
    }
    let (run, cookie) = start().await;
    let both = (good().cut_off().after(SOON), refused(503));
    let (got, asked) = room(&run, &cookie, both, async {}).await;
    assert_eq!((got.status, asked), (200, 2), "{}", got.body);
    assert!(got.body.contains("person-1"), "{}", got.body);
    assert!(!got.body.contains(ENTRY), "{}", got.body);
    run.stop().await;
}

/// A failure that took long, and a refusal, are not asked about again: the page does
/// not wait for a second answer.
#[tokio::test]
async fn a_late_failure_and_a_refusal_are_asked_about_once() {
    let (run, cookie) = start().await;
    for (what, first) in [
        ("late", refused(503).after(LATE)),
        ("refused", refused(403).after(SOON)),
    ] {
        let (got, asked) = room(&run, &cookie, (first, good()), async {}).await;
        assert_eq!((got.status, asked), (200, 1), "{what}: {}", got.body);
        assert!(!got.body.contains(ENTRY), "{what}: {}", got.body);
    }
    run.stop().await;
}

/// The person signs out between the two questions: what comes is nobody's page.
#[tokio::test]
async fn who_signs_out_between_the_questions_gets_no_entry() {
    let (run, cookie) = start().await;
    let both = (refused(503).after(SOON * 2), good());
    let out = run.sign_out(LANDING, &cookie);
    let (got, asked) = room(&run, &cookie, both, out).await;
    assert_eq!(asked, 2);
    hold_sign_in(&got, "/room");
    assert!(!got.body.contains(ENTRY), "{}", got.body);
    assert!(!got.body.contains("person-1"), "{}", got.body);
    run.stop().await;
}

/// Industry's word that the sign-in is over ends it, as the first answer or the second.
#[tokio::test]
async fn the_word_that_the_sign_in_is_over_is_the_last() {
    for (first, asks) in [(signed_out(), 1), (refused(503), 2)] {
        let (run, cookie) = start().await;
        let then = if asks == 1 { good() } else { signed_out() };
        let (got, asked) = room(&run, &cookie, (first.after(SOON), then), async {}).await;
        assert_eq!(asked, asks, "{}", got.body);
        hold_sign_in(&got, "/room");
        assert!(!got.body.contains(ENTRY), "{}", got.body);
        assert!(!run.is_in(LANDING, &cookie).await, "after {asks}");
        run.stop().await;
    }
}
