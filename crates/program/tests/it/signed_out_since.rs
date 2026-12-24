//! A sign-out while an answer is under way: industry is slow, the person signs
//! out, and what was made for them is not handed over.

use std::sync::atomic::Ordering;
use std::time::Duration;

use serde_json::json;
use tehas_interface_auth::COOKIE;
use tehas_interface_fake_industry::Answer;

use super::reader::hold_sign_in;
use super::sessions::{Got, ask, ask_with};
use super::through_industry::{CHAT, HOST, LANDING, Run, handle, signed_out};

/// How late industry answers: long enough to sign out meanwhile.
const LATE: Duration = Duration::from_millis(1500);
/// What stands in industry's answers and in no answer for nobody.
const WORD: &str = "a-word-for-its-readers";
const READS: &str = "/v1/people/reads/acme";
const MILESTONES: &str = "/v1/f/acme/milestones";
const DATA: &str = "/factory/acme/milestones.json";

fn known() -> Answer {
    Answer::json(&json!({
        "factories": ["acme"], "repos": {"acme": "example/acme"}, "endpoints": [],
    }))
}

fn milestones() -> Answer {
    Answer::json(&json!({ "word": WORD }))
}

/// The program with acme, and the cookie of person-1 on the landing site.
async fn start() -> (Run, String) {
    let run = Run::start().await;
    run.is_quiet();
    run.fake().record("GET", "/v1/known", known());
    run.fake().record("GET", MILESTONES, milestones());
    run.fake()
        .record("GET", "/v1/f/acme/releases", milestones());
    run.signs_in("person-1", &handle('a'));
    let cookie = run.sign_in(LANDING).await;
    (run, cookie)
}

/// The answer to `GET` of `path` with `with`, and `meanwhile` done once industry
/// has the call `asked` and has not answered it yet.
async fn while_asked<T>(
    run: &Run,
    (host, path): (&str, &str),
    with: &[(&str, &str)],
    asked: &str,
    meanwhile: impl Future<Output = T>,
) -> (Got, T) {
    let before = run.fake().arrived("GET", asked);
    let call = ask(run.port, host, "GET", path, with);
    let then = async {
        while run.fake().arrived("GET", asked) == before {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        meanwhile.await
    };
    let both = async { tokio::join!(call, then) };
    let both = tokio::time::timeout(Duration::from_secs(20), both).await;
    both.unwrap_or_else(|_| panic!("{host}{path} never asked {asked}, or never answered"))
}

fn hold_nobodys(got: &Got, at: &str) {
    hold_sign_in(got, at);
    let all = format!("{got:?}");
    assert!(
        !all.contains(WORD) && !all.contains("person-1"),
        "{at}: {all}"
    );
}

/// Every kind of answer: a page is the sign-in page or the way to it, data is a
/// 401. The same answers reach a person who stays signed in.
#[tokio::test]
async fn an_answer_under_way_at_a_sign_out_is_not_handed_over() {
    let nothing = || Answer::problem(500, "internal", "No.");
    let quiet = || Answer::bytes(200, "text/event-stream", ": hello\n\n").left_open();
    for (path, status, stays, asked, answer) in [
        ("/", 200, 200, "/v1/status", nothing()),
        ("/room", 200, 200, "/v1/annexes", nothing()),
        ("/signin", 200, 200, "/v1/annexes", nothing()),
        ("/usage.json", 401, 200, "/v1/usage", nothing()),
        ("/factory/acme", 200, 200, "/v1/usage", nothing()),
        ("/factory/acme/usage.json", 401, 200, "/v1/usage", nothing()),
        ("/factory/acme/milestones", 200, 200, "/v1/known", known()),
        ("/factory/acme/releases", 200, 200, "/v1/known", known()),
        (DATA, 401, 200, MILESTONES, milestones()),
        (
            "/factory/acme/releases.json",
            401,
            200,
            "/v1/f/acme/releases",
            milestones(),
        ),
        // One that industry did not make.
        (
            DATA,
            401,
            503,
            MILESTONES,
            Answer::bytes(500, "text/plain", ""),
        ),
        (
            DATA,
            401,
            404,
            MILESTONES,
            Answer::problem(404, "none", WORD),
        ),
        ("/live", 401, 0, "/v1/live", quiet()),
        ("/factory/acme/live", 401, 0, "/v1/live", quiet()),
    ] {
        let (run, cookie) = start().await;
        run.fake().record("GET", asked, answer.clone());
        let with = [("cookie", cookie.as_str())];
        let at = format!("{path} at {asked}");
        // A stream has no end to read to while the person stays.
        if stays != 0 {
            let got = ask(run.port, LANDING, "GET", path, &with).await;
            assert_eq!(got.status, stays, "{at}: {}", got.body);
            // The sign-in page is the person's too, with their name on it.
            let theirs = match path {
                "/signin" => got.body.contains("person-1"),
                _ => !got.body.contains("/auth/signin"),
            };
            assert!(theirs, "{at}");
        }
        run.fake().record("GET", asked, answer.after(LATE));
        let out = run.sign_out(LANDING, &cookie);
        let (got, ()) = while_asked(&run, (LANDING, path), &with, asked, out).await;
        assert_eq!(got.status, status, "{at}: {}", got.body);
        hold_nobodys(&got, &at);
        run.stop().await;
    }
}

/// The page the browser holds is no longer the person's to be told of.
#[tokio::test]
async fn a_page_the_browser_holds_is_not_confirmed_after_a_sign_out() {
    let (run, cookie) = start().await;
    let page = (LANDING, "/factory/acme/milestones");
    let held = run.get(page.0, page.1, Some(&cookie)).await;
    let tag = held.header("etag").expect("a tag").to_owned();
    let with = [("cookie", cookie.as_str()), ("if-none-match", &tag)];
    run.fake().record("GET", "/v1/known", known().after(LATE));
    let got = ask(run.port, page.0, "GET", page.1, &with).await;
    assert_eq!(got.status, 304);
    let out = run.sign_out(LANDING, &cookie);
    let (got, ()) = while_asked(&run, page, &with, "/v1/known", out).await;
    assert_eq!(got.status, 200);
    hold_nobodys(&got, page.1);
    run.stop().await;
}

/// A sign-out during the question whether the person may read: whatever the
/// answer, they get what nobody gets, and nothing is read for them. On the chat
/// and a host site too, signed out there or on the landing site.
#[tokio::test]
async fn a_sign_out_during_the_question_who_may_read_ends_it() {
    let reads = |word: &str| Answer::json(&json!({ "reads": word }));
    let broken = || Answer::problem(503, "unavailable", "No.");
    for (host, path, status, answer) in [
        (LANDING, DATA, 401, reads("yes")),
        (LANDING, DATA, 401, reads("no")),
        (LANDING, DATA, 401, broken()),
        (LANDING, "/factory/acme/milestones", 200, reads("yes")),
        (CHAT, "/chat/acme", 303, reads("yes")),
        (CHAT, "/chat/acme", 303, reads("no")),
        (CHAT, "/api/acme/lines", 401, reads("yes")),
        (HOST, "/ticket/7", 303, reads("yes")),
        (HOST, "/api/ticket/7", 401, reads("no")),
    ] {
        for out_at_the_landing in [true, false] {
            let (run, landing) = start().await;
            let cookie = match host {
                LANDING => landing.clone(),
                _ => run.session_on(host, &landing).await,
            };
            run.fake().record("GET", READS, answer.clone().after(LATE));
            let with = [("cookie", cookie.as_str())];
            let out = match out_at_the_landing {
                true => run.sign_out(LANDING, &landing),
                false => run.sign_out(host, &cookie),
            };
            let (got, ()) = while_asked(&run, (host, path), &with, READS, out).await;
            let at = format!("{host}{path}, {out_at_the_landing}");
            assert_eq!(got.status, status, "{at}: {}", got.body);
            hold_nobodys(&got, &at);
            assert_eq!(run.fake().arrived("GET", MILESTONES), 0, "{at}");
            run.stop().await;
        }
    }
}

/// The browser signs in anew while an answer for its earlier sign-in is under
/// way, as the same person or as another. That answer reaches neither, and the
/// new sign-in is as good as any.
#[tokio::test]
async fn a_new_sign_in_does_not_get_the_answer_of_the_one_before() {
    for login in ["person-1", "person-2"] {
        for out_first in [true, false] {
            let (run, old) = start().await;
            run.fake()
                .record("GET", MILESTONES, milestones().after(LATE));
            let anew = async {
                if out_first {
                    run.sign_out(LANDING, &old).await;
                }
                run.signs_in(login, &handle('b'));
                let (state, nonce) = run.begin(LANDING).await;
                let begun = (state, format!("{nonce}; {old}"));
                let got = run.come_back(LANDING, "made-up-code", &begun).await;
                got.cookie(COOKIE)
            };
            let with = [("cookie", old.as_str())];
            let page = (LANDING, DATA);
            let (got, new) = while_asked(&run, page, &with, MILESTONES, anew).await;
            assert_eq!(got.status, 401, "{login}: {}", got.body);
            hold_nobodys(&got, login);
            let got = run.get(LANDING, DATA, Some(&new)).await;
            assert_eq!(got.status, 200, "{login}: {}", got.body);
            assert!(got.body.contains(WORD));
            run.stop().await;
        }
    }
}

/// Another browser signs out, and a visitor reads what is public: neither loses
/// an answer.
#[tokio::test]
async fn an_answer_for_somebody_else_goes_out() {
    let (run, one) = start().await;
    run.signs_in("person-1", &handle('b'));
    let two = run.sign_in(LANDING).await;
    run.fake()
        .record("GET", MILESTONES, milestones().after(LATE));
    let with = [("cookie", two.as_str())];
    let page = (LANDING, DATA);
    let out = run.sign_out(LANDING, &one);
    let (got, ()) = while_asked(&run, page, &with, MILESTONES, out).await;
    assert_eq!(got.status, 200, "{}", got.body);
    assert!(got.body.contains(WORD));
    let out = run.sign_out(LANDING, &two);
    let (got, ()) = while_asked(&run, page, &[], MILESTONES, out).await;
    assert_eq!(got.status, 200, "{}", got.body);
    assert!(got.body.contains(WORD));
    run.stop().await;
}

/// Industry says of another call of the person, on this site or on another, that
/// it no longer knows the sign-in: that ends it for the answer under way too.
#[tokio::test]
async fn an_answer_under_way_when_industry_ends_the_sign_in_is_not_handed_over() {
    const FILE: &str = "/v1/public/host/x.json";
    for (path, status, asked) in [
        ("/room", 200, "/v1/annexes"),
        ("/usage.json", 401, "/v1/usage"),
        (DATA, 401, MILESTONES),
    ] {
        for host in [LANDING, HOST] {
            let (run, landing) = start().await;
            let there = match host {
                LANDING => landing.clone(),
                _ => run.session_on(host, &landing).await,
            };
            run.fake().record("GET", asked, milestones().after(LATE));
            run.fake().record("GET", FILE, signed_out());
            let with = [("cookie", landing.as_str())];
            let end = run.get(host, "/host/x.json", Some(&there));
            let (got, _) = while_asked(&run, (LANDING, path), &with, asked, end).await;
            let at = format!("{path}, ended on {host}");
            assert_eq!(got.status, status, "{at}: {}", got.body);
            hold_nobodys(&got, &at);
            run.stop().await;
        }
    }
}

/// The session ends between two of the program's looks at it, whichever they
/// are: no answer is half a person's. These are the paths that the gate looks
/// at itself; the others are asked about at the question who may read.
#[tokio::test]
async fn a_session_that_ends_between_two_looks_gives_nothing_out() {
    for path in ["/", "/room", "/signin", "/usage.json", "/live"] {
        let mut looks = 0;
        // After its third look a stream has begun, and ends as streams do.
        let last = if path == "/live" { 3 } else { 9 };
        for nth in 1..=last {
            let (run, cookie) = start().await;
            let quiet = Answer::bytes(200, "text/event-stream", ": hello\n\n").left_open();
            run.fake().record("GET", "/v1/live", quiet);
            let with = [("cookie", cookie.as_str())];
            run.jump.store(nth, Ordering::SeqCst);
            // A stream has no end while the person stays.
            let call = ask(run.port, LANDING, "GET", path, &with);
            let got = tokio::time::timeout(Duration::from_secs(2), call).await;
            let ended = run.jump.load(Ordering::SeqCst) == 0;
            if ended {
                looks = nth;
                let at = format!("{path}, ended at look {nth}");
                hold_nobodys(&got.unwrap_or_else(|_| panic!("{at}: it goes on")), &at);
            }
            run.stop().await;
            if !ended {
                break;
            }
        }
        assert!(looks >= 3, "{path}: {looks} looks");
    }
}

/// A press may have been done, so its own answer goes out and no look follows it.
#[tokio::test]
async fn a_press_is_not_looked_at_again() {
    let origin = format!("http://{LANDING}");
    let (run, cookie) = start().await;
    let with = [
        ("cookie", cookie.as_str()),
        ("origin", origin.as_str()),
        ("content-type", "application/json"),
    ];
    run.fake().record_presses("acme", 7);
    // The gate looks, the person is read, and the press looks once it is here
    // whole: a fourth look would find them gone.
    run.jump.store(4, Ordering::SeqCst);
    let at = (LANDING, "POST", "/factory/acme/milestones");
    let got = ask_with(run.port, at, &with, "{}").await;
    assert_eq!(got.status, 200, "{}", got.body);
    assert_eq!(run.jump.load(Ordering::SeqCst), 1);
    run.stop().await;
}
