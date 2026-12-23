//! `/auth/frame` over the call 29 (the design's 3.4): the program asks industry
//! for the code of an annex's page and posts it to that page's origin. What the
//! page looks like, and what is no origin, the auth crate's tests say.

use std::time::Duration;

use serde_json::json;
use tehas_interface_auth::{COOKIE, form};
use tehas_interface_fake_industry::{Answer, people};
use tokio::time::Instant;

use super::sessions::{Got, ask, hold_refusal};
use super::through_industry::{CHAT, LANDING, QUIET, Run, handle, signed_out};

const FRAME: &str = "/v1/people/frame";
const OBEYA: &str = "http://obeya.example";
const MEMO: &str = "https://memo.example.org:8443";
const CHALLENGE: &str = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";

fn path(origin: &str) -> String {
    format!("/auth/frame?origin={}&challenge={CHALLENGE}", form(origin))
}

/// Holds `got` to the sign-in page whose way back is the frame page of
/// `origin`, with the same two values.
fn hold_sign_in(got: &Got, origin: &str) {
    assert_eq!(got.status, 200, "{}", got.body);
    let back = format!("/auth/signin?back={}", form(&path(origin)));
    assert!(got.body.contains(&back), "{}", got.body);
    hold_no_code(got);
}

fn hold_no_code(got: &Got) {
    assert!(!got.body.contains(people::FRAME_CODE), "{}", got.body);
    assert!(!got.body.contains("postMessage"), "{}", got.body);
}

/// Industry gets the person, the origin and the challenge, and its code is in
/// the page's one line for that origin. The handle is in no answer.
#[tokio::test]
async fn industry_s_code_is_posted_to_the_annex_that_asked() {
    let run = Run::start().await;
    run.signs_in("person-1", &handle('a'));
    let cookie = run.sign_in(LANDING).await;
    for origin in [OBEYA, MEMO] {
        let got = run.get(LANDING, &path(origin), Some(&cookie)).await;
        assert_eq!(got.status, 200, "{}", got.body);
        let posts = format!(
            "window.opener.postMessage({{code:\"{}\"}},\"{origin}\")",
            people::FRAME_CODE
        );
        assert_eq!(got.body.matches("postMessage").count(), 1, "{}", got.body);
        assert!(got.body.contains(&posts), "{}", got.body);
        assert_eq!(got.header("cache-control"), Some("no-store"));
        let policy = got.header("content-security-policy").expect("a policy");
        assert!(policy.ends_with("frame-ancestors 'none'"), "{policy}");
        assert!(!format!("{got:?}").contains(&handle('a')));
        let asked = run.last(FRAME);
        assert_eq!(asked, json!({"origin": origin, "challenge": CHALLENGE}));
        let calls = run.fake().requests();
        let call = calls.iter().rfind(|c| c.path == FRAME).expect("29");
        assert_eq!(call.header("x-industry-person"), Some(&*handle('a')));
    }
    run.stop().await;
}

/// Industry says whose origin it is, and only of somebody signed in. Its
/// sentence is shown as it is, and no code is.
#[tokio::test]
async fn a_stranger_s_origin_gets_a_sign_in_and_then_industry_s_refusal() {
    let run = Run::start().await;
    let stranger = "http://elsewhere.example";
    let why = "No annex is at that address.";
    let refusal = Answer::problem(400, "bad-request", why);
    run.fake().record("POST", FRAME, refusal);
    hold_sign_in(&run.get(LANDING, &path(stranger), None).await, stranger);
    assert!(run.asked(FRAME).is_empty(), "nobody is signed in");

    // Through the provider and back to the same page.
    let button = format!("/auth/signin?back={}", form(&path(stranger)));
    let got = run.get(LANDING, &button, None).await;
    let link = run.last("/v1/people/link");
    let state = link["state"].as_str().expect("a state").to_owned();
    let begun = (state, got.cookie(tehas_interface_auth::NONCE));
    let got = run.come_back(LANDING, "made-up-code", &begun).await;
    let to = format!("http://{LANDING}{}", path(stranger));
    assert_eq!(got.header("location"), Some(to.as_str()));
    let cookie = got.cookie(COOKIE);

    let got = run.get(LANDING, &path(stranger), Some(&cookie)).await;
    hold_refusal(&got, 400, why);
    hold_no_code(&got);
    let html = [("cookie", cookie.as_str()), ("accept", "text/html")];
    let got = ask(run.port, LANDING, "GET", &path(stranger), &html).await;
    assert_eq!(got.status, 400);
    assert!(got.body.contains(why), "{}", got.body);
    hold_no_code(&got);
    // A refusal with no sentence to show has the program's, of no annex. One
    // that repeats what the address said is none.
    for said in [CHALLENGE, stranger] {
        let echo = Answer::problem(403, "refused", &format!("Not with {said}."));
        run.fake().record("POST", FRAME, echo);
        let got = run.get(LANDING, &path(stranger), Some(&cookie)).await;
        hold_refusal(&got, 403, "industry refused the sign-in");
    }
    run.stop().await;
}

/// `signed-out` ends the login on every site, and the person meets the sign-in.
#[tokio::test]
async fn a_signed_out_answer_ends_the_login() {
    let run = Run::start().await;
    run.signs_in("person-1", &handle('a'));
    let cookie = run.sign_in(LANDING).await;
    let chat = run.session_on(CHAT, &cookie).await;
    run.fake().record("POST", FRAME, signed_out());
    let got = run.get(LANDING, &path(MEMO), Some(&cookie)).await;
    hold_sign_in(&got, MEMO);
    assert!(!run.is_in(LANDING, &cookie).await);
    assert!(!run.is_in(CHAT, &chat).await);
    run.hears_of(&[handle('a')]).await;
    run.stop().await;
}

/// Somebody signs out while industry makes the code: it is not handed over.
#[tokio::test]
async fn a_sign_out_during_the_call_keeps_the_code_back() {
    let run = Run::start().await;
    let cookie = run.sign_in(LANDING).await;
    let code = Answer::json(&json!({"code": people::FRAME_CODE}));
    let late = code.after(Duration::from_millis(600));
    run.fake().record("POST", FRAME, late);
    let out = async {
        while run.asked(FRAME).is_empty() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        run.sign_out(LANDING, &cookie).await;
    };
    let page = path(OBEYA);
    let (got, ()) = tokio::join!(run.get(LANDING, &page, Some(&cookie)), out);
    hold_sign_in(&got, OBEYA);
    run.stop().await;
}

/// The sign-in that was asked about signs out while industry works, and industry
/// no longer knows its handle. The older one, in another browser, stays.
#[tokio::test]
async fn a_signed_out_answer_about_an_ended_sign_in_ends_no_other() {
    let run = Run::start().await;
    run.signs_in("person-1", &handle('a'));
    let old = run.sign_in(CHAT).await;
    run.signs_in("person-1", &handle('b'));
    let new = run.sign_in(LANDING).await;
    let late = signed_out().after(Duration::from_millis(600));
    run.fake().record("POST", FRAME, late);
    let out = async {
        while run.asked(FRAME).is_empty() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        run.sign_out(LANDING, &new).await;
    };
    let page = path(MEMO);
    let (got, ()) = tokio::join!(run.get(LANDING, &page, Some(&new)), out);
    hold_sign_in(&got, MEMO);
    assert!(run.is_in(CHAT, &old).await);
    run.hears_of(&[handle('b')]).await;
    run.stop().await;
}

/// Another person signs in in the same browser while industry makes the code of
/// the first: that code is not handed over, and the next is the new person's.
#[tokio::test]
async fn a_code_of_the_person_before_is_kept_back() {
    let run = Run::start().await;
    run.signs_in("person-1", &handle('a'));
    let first = run.sign_in(LANDING).await;
    let code = Answer::json(&json!({"code": people::FRAME_CODE}));
    let late = code.clone().after(Duration::from_millis(900));
    run.fake().record("POST", FRAME, late);
    let change = async {
        while run.asked(FRAME).is_empty() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        run.signs_in("person-2", &handle('b'));
        let (state, nonce) = run.begin(LANDING).await;
        let begun = (state, format!("{first}; {nonce}"));
        let got = run.come_back(LANDING, "made-up-code", &begun).await;
        assert_eq!(got.status, 303, "{}", got.body);
        got.cookie(COOKIE)
    };
    let page = path(OBEYA);
    let (got, second) = tokio::join!(run.get(LANDING, &page, Some(&first)), change);
    hold_sign_in(&got, OBEYA);
    run.fake().record("POST", FRAME, code);
    let got = run.get(LANDING, &page, Some(&second)).await;
    assert!(got.body.contains(people::FRAME_CODE), "{}", got.body);
    let calls = run.fake().requests();
    let who = calls.iter().filter(|c| c.path == FRAME);
    let who: Vec<_> = who.map(|c| c.header("x-industry-person")).collect();
    assert_eq!(who, [Some(&*handle('a')), Some(&*handle('b'))]);
    run.stop().await;
}

/// The log of a code, of refusals and of no answer: a line for each but the
/// first, with none of what was sent or answered in it. This test runs itself
/// once more, to read what the program writes.
#[tokio::test]
async fn the_log_has_no_code_no_challenge_and_no_person() {
    const INNER: &str = "TEHAS_INTERFACE_TEST_LOG";
    if std::env::var_os(INNER).is_none() {
        let me = std::env::current_exe().expect("this test's program");
        let name = "frame::the_log_has_no_code_no_challenge_and_no_person";
        let mut again = std::process::Command::new(me);
        again.args(["--exact", name, "--nocapture"]).env(INNER, "1");
        let out = again.output().expect("it does not run");
        let log = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{log}");
        assert_eq!(log.matches("29 people frame").count(), 3, "{log}");
        let all = format!("{}{log}", String::from_utf8_lossy(&out.stdout));
        let person = handle('a');
        for hush in [people::FRAME_CODE, CHALLENGE, "person-1", &person, OBEYA] {
            assert!(!all.contains(hush), "{hush} is in: {all}");
        }
        return;
    }
    let run = Run::start().await;
    run.signs_in("person-1", &handle('a'));
    let cookie = run.sign_in(LANDING).await;
    let got = run.get(LANDING, &path(OBEYA), Some(&cookie)).await;
    assert!(got.body.contains(people::FRAME_CODE));
    let echo = format!("Not {OBEYA} with {CHALLENGE} for person-1.");
    // The last one is a sentence for the page.
    let page_s = "Not for person-1.";
    for (status, why) in [(403, &*echo), (500, &*echo), (403, page_s)] {
        let answer = Answer::problem(status, "refused", why);
        run.fake().record("POST", FRAME, answer);
        run.get(LANDING, &path(OBEYA), Some(&cookie)).await;
    }
    run.stop().await;
}

/// An industry that never answers holds the page for ten seconds, and one that
/// answers oddly or has gone holds it no time.
#[tokio::test]
async fn no_page_waits_for_a_silent_industry() {
    let mut run = Run::start().await;
    let cookie = run.sign_in(LANDING).await;
    run.fake().record("POST", FRAME, Answer::never());
    let from = Instant::now();
    let page = path(OBEYA);
    let page = run.get(LANDING, &page, Some(&cookie));
    let got = tokio::time::timeout(Duration::from_secs(15), page).await;
    hold_refusal(&got.expect("the page hangs"), 503, QUIET);
    assert!(from.elapsed() >= Duration::from_secs(9));
    for odd in [
        Answer::problem(500, "internal", "No."),
        Answer::json(&json!({"code": "short"})),
        Answer::json(&json!({"code": people::FRAME_CODE})).broken_off(),
    ] {
        run.fake().record("POST", FRAME, odd);
        let got = run.get(LANDING, &path(OBEYA), Some(&cookie)).await;
        hold_refusal(&got, 503, QUIET);
        hold_no_code(&got);
    }
    run.fake.take().expect("industry").stop();
    let got = run.get(LANDING, &path(OBEYA), Some(&cookie)).await;
    hold_refusal(&got, 503, QUIET);
    hold_sign_in(&run.get(LANDING, &path(OBEYA), None).await, OBEYA);
    run.stop().await;
}

/// The shape is the program's to hold: what has not got it asks industry
/// nothing. Neither does another method or another site.
#[tokio::test]
async fn only_a_whole_question_reaches_industry() {
    let run = Run::start().await;
    let cookie = run.sign_in(LANDING).await;
    let chat = run.session_on(CHAT, &cookie).await;
    let o = form(OBEYA);
    for query in [
        format!("origin={o}%2F&challenge={CHALLENGE}"),
        format!("origin={o}&origin={}&challenge={CHALLENGE}", form(MEMO)),
        format!("origin={o}&challenge={CHALLENGE}&challenge={CHALLENGE}"),
        format!("origin={o}&challenge={}", &CHALLENGE[1..]),
    ] {
        for who in [None, Some(cookie.as_str())] {
            let got = run.get(LANDING, &format!("/auth/frame?{query}"), who).await;
            assert_eq!(got.status, 400, "{query}");
            hold_no_code(&got);
        }
    }
    let with = [("cookie", cookie.as_str())];
    for method in ["HEAD", "POST", "PUT", "DELETE"] {
        let got = ask(run.port, LANDING, method, &path(OBEYA), &with).await;
        assert_eq!(got.status, 501, "{method}");
        hold_no_code(&got);
    }
    let got = run.get(CHAT, &path(OBEYA), Some(&chat)).await;
    assert_eq!(got.status, 501);
    assert!(run.asked(FRAME).is_empty());
    run.stop().await;
}

/// A path under a name of another shape is one nobody knows: the sign-in for
/// nobody, and 404 for a person. The call of an annex wants no cookie.
#[tokio::test]
async fn an_ill_formed_annex_s_path_is_an_unknown_one() {
    let run = Run::start().await;
    let cookie = run.sign_in(LANDING).await;
    let odd = "/annex/Memo/who";
    let page = run.get(LANDING, odd, None).await;
    assert_eq!(page.status, 200);
    assert!(page.body.contains("/auth/signin?back="), "{}", page.body);
    let (got, other) = (
        run.get(LANDING, odd, Some(&cookie)).await,
        run.get(LANDING, "/nonsense", Some(&cookie)).await,
    );
    assert_eq!((got.status, &got.body), (404, &other.body));
    let who = Answer::json(&json!({"login": "person-1"}));
    run.fake().record("GET", "/v1/public/annex/memo/who", who);
    assert_eq!(run.get(LANDING, "/annex/memo/who", None).await.status, 200);
    run.stop().await;
}
