//! How a session ends, what ends with it, and that industry hears of each
//! handle that is used no more.

use std::sync::Arc;

use tehas_interface_auth::{
    COOKIE, IDLE, NONCE, Person, Readers, Reads, SESSION_MAX, Secret, Session, SiteSessions,
};
use tokio::sync::Semaphore;

use crate::{HANDLE, Provider, Rig, title};

const HOST: &str = "acme-web-host";

fn rig() -> Rig {
    Rig::new("http", "tehas")
}

/// A hand-off to `host` that is waiting to be taken: the take's path and the
/// browser's nonce.
async fn handed(s: &Rig, host: &str, landing: &str) -> (String, String) {
    let asked = s.get(host, "/ticket/1", None).await;
    let passed = s.get("industry", &asked.path(), Some(landing)).await;
    assert_eq!(passed.status, 303, "{}", passed.body);
    (passed.path(), asked.cookie(NONCE))
}

/// The session of `host` from `landing`.
async fn session_on(s: &Rig, host: &str, landing: &str) -> String {
    let (take, nonce) = handed(s, host, landing).await;
    s.get(host, &take, Some(&nonce)).await.cookie(COOKIE)
}

async fn sign_out(s: &Rig, host: &str, cookie: &str) {
    let origin = s.origin(host);
    let with = [("cookie", cookie), ("origin", origin.as_str())];
    let got = s.on(host, "POST", "/auth/signout", &with).await;
    assert_eq!(got.status, 303);
}

async fn is_in(s: &Rig, host: &str, cookie: &str) -> bool {
    s.get(host, "/api/x", Some(cookie)).await.status == 200
}

/// A sign-out, on whichever site, ends the hand-offs of its sign-in that no
/// site has taken yet, and no other person's.
#[tokio::test]
async fn a_hand_off_ends_with_the_sign_out() {
    for from in ["industry", "chat"] {
        for host in ["chat", HOST] {
            let s = rig();
            let landing = s.landing("jules");
            let mate = s.landing_as("mate", "h-2");
            let (take, nonce) = handed(&s, host, &landing).await;
            let theirs = handed(&s, host, &mate).await;
            let out = match from {
                "chat" => session_on(&s, "chat", &landing).await,
                _ => landing.clone(),
            };
            sign_out(&s, from, &out).await;
            let got = s.get(host, &take, Some(&nonce)).await;
            assert_eq!(got.status, 400, "{from} {host}");
            assert!(!got.set().iter().any(|c| c.starts_with(COOKIE)));
            let got = s.get(host, &theirs.0, Some(&theirs.1)).await;
            assert_eq!(got.status, 303, "the other person's");
        }
    }
}

/// The person of a session, as the program has them for a call to industry.
fn who(s: &Rig, landing: &str) -> Person {
    let person = s.sign_in.auth().person(Some(landing), s.now());
    person.expect("nobody is signed in")
}

/// So does the end of a login, however its case is written.
#[tokio::test]
async fn a_hand_off_ends_with_the_login() {
    for host in ["chat", HOST] {
        let s = rig();
        let (landing, mate) = (s.landing("jules"), s.landing_as("mate", "h-2"));
        let (take, nonce) = handed(&s, host, &landing).await;
        let theirs = handed(&s, host, &mate).await;
        let mut asked = who(&s, &landing);
        asked.login = "Jules".to_owned();
        s.sign_in.end_login(&asked);
        assert!(!is_in(&s, "industry", &landing).await);
        // Signed in again, the person's old hand-off stays dead.
        s.landing_as("jules", "h-3");
        let got = s.get(host, &take, Some(&nonce)).await;
        assert_eq!(got.status, 400, "{host}");
        assert!(!got.set().iter().any(|c| c.starts_with(COOKIE)));
        let got = s.get(host, &theirs.0, Some(&theirs.1)).await;
        assert_eq!(got.status, 303, "{host}");
    }
}

/// The end of the sign-in at the provider ends every session of it, a
/// handed-on one too, when it comes before the day is over. A
/// hand-off under way opens nothing after it.
#[tokio::test]
async fn a_session_ends_with_the_sign_in_at_the_provider() {
    let (start, hour) = (rig().now(), 3600);
    let provider = Provider {
        ends_at: Some(start + hour),
        ..Provider::default()
    };
    let s = Rig::with("http", "tehas", provider);
    let landing = s.sign_in_on("industry", "good").await.cookie(COOKIE);
    let chat = session_on(&s, "chat", &landing).await;
    let host = session_on(&s, HOST, &landing).await;
    let mut headers = axum::http::HeaderMap::new();
    headers.insert("cookie", chat.parse().unwrap());
    let open = s
        .sign_in
        .session(&tehas_interface_auth::Site::Chat, &headers);
    let open = open.unwrap();
    s.pass_time(hour - 1);
    let (take, nonce) = handed(&s, "chat", &landing).await;
    for (site, cookie) in [("industry", &landing), ("chat", &chat), (HOST, &host)] {
        assert!(is_in(&s, site, cookie).await, "{site}");
    }
    assert!(s.sign_in.alive(&open));
    s.pass_time(1);
    assert!(!s.sign_in.alive(&open));
    assert_eq!(s.get("chat", &take, Some(&nonce)).await.status, 400);
    for (site, cookie) in [("industry", &landing), ("chat", &chat), (HOST, &host)] {
        assert!(!is_in(&s, site, cookie).await, "{site}");
    }
    assert_eq!(s.told().await, [HANDLE]);
}

/// An end that has passed already signs nobody in, and one that is far off
/// makes no session longer.
#[tokio::test]
async fn an_end_that_has_passed_is_a_failed_sign_in() {
    let start = rig().now();
    let with = |end| {
        let provider = Provider {
            ends_at: Some(end),
            ..Provider::default()
        };
        Rig::with("http", "tehas", provider)
    };
    for end in [start, start - 1, 0, i64::MIN] {
        let s = with(end);
        let got = s.sign_in_on("industry", "good").await;
        assert_eq!(got.status, 400, "{end}");
        assert_eq!(title(&got), "the sign-in is over at the provider already");
        assert!(!got.set().iter().any(|c| c.starts_with(COOKIE)));
        assert_eq!(s.told().await, [HANDLE]);
    }
    let s = with(i64::MAX);
    let cookie = s.sign_in_on("industry", "good").await.cookie(COOKIE);
    s.pass_time(IDLE);
    assert!(is_in(&s, "industry", &cookie).await);
    s.pass_time(IDLE + 1);
    assert!(!is_in(&s, "industry", &cookie).await);
}

/// And with the session it comes from, when that is past its time.
#[tokio::test]
async fn a_hand_off_ends_with_its_session_s_time() {
    let s = rig();
    let landing = s.landing("jules");
    s.pass_time(IDLE);
    let _ = s.get("industry", "/", Some(&landing)).await;
    s.pass_time(IDLE);
    let (take, nonce) = handed(&s, "chat", &landing).await;
    s.pass_time(1);
    assert_eq!(s.get("chat", &take, Some(&nonce)).await.status, 400);
}

/// A session ends [`SESSION_MAX`] after its sign-in however much it is used,
/// and one handed to another site with it.
#[tokio::test]
async fn a_session_ends_a_day_after_its_sign_in() {
    assert_eq!(SESSION_MAX, 24 * 3600);
    let s = rig();
    let landing = s.landing("jules");
    s.pass_time(SESSION_MAX / 2);
    let chat = session_on(&s, "chat", &landing).await;
    for _ in 0..12 {
        assert!(is_in(&s, "industry", &landing).await);
        assert!(is_in(&s, "chat", &chat).await);
        s.pass_time(SESSION_MAX / 24);
    }
    assert!(is_in(&s, "industry", &landing).await);
    assert!(is_in(&s, "chat", &chat).await);
    assert!(s.told().await.is_empty());
    s.pass_time(1);
    assert!(!is_in(&s, "chat", &chat).await);
    assert!(!is_in(&s, "industry", &landing).await);
    assert_eq!(s.told().await, [HANDLE], "industry hears of it once");
}

/// An open stream that asks learns that the day is over, and industry too.
#[tokio::test]
async fn an_open_stream_ends_with_the_day() {
    let s = rig();
    let cookie = s.landing("jules");
    let mut headers = axum::http::HeaderMap::new();
    headers.insert("cookie", cookie.parse().unwrap());
    let site = tehas_interface_auth::Site::Industry;
    s.pass_time(IDLE);
    let session: Session = s.sign_in.session(&site, &headers).unwrap();
    s.pass_time(IDLE);
    assert!(s.sign_in.alive(&session));
    s.pass_time(1);
    assert!(!s.sign_in.alive(&session));
    assert_eq!(s.told().await, [HANDLE]);
}

/// A sign-out tells industry of the one handle all its sessions had, and only
/// of that. Another browser of the login stays signed in.
#[tokio::test]
async fn industry_hears_of_a_sign_out_once() {
    let s = rig();
    let (one, two) = (s.landing_as("jules", "h-1"), s.landing_as("jules", "h-2"));
    let chat = session_on(&s, "chat", &one).await;
    sign_out(&s, "chat", &chat).await;
    assert_eq!(s.told().await, ["h-1"]);
    assert!(!is_in(&s, "industry", &one).await);
    assert!(is_in(&s, "industry", &two).await);
    // The cookie of a session that is over signs nobody out.
    sign_out(&s, "chat", &chat).await;
    assert_eq!(s.told().await, ["h-1"]);
}

/// Industry hears of a handle when the last session under it has ended, and not
/// when one of them has.
#[tokio::test]
async fn a_handle_is_given_back_with_its_last_session() {
    let s = rig();
    let (one, two) = (s.landing("jules"), s.landing("jules"));
    sign_out(&s, "industry", &one).await;
    assert!(is_in(&s, "industry", &two).await);
    assert!(s.told().await.is_empty(), "the other session has it still");
    sign_out(&s, "industry", &two).await;
    assert_eq!(s.told().await, [HANDLE]);
}

/// Thirteen hours on one site alone: the others are signed in still, and a
/// sign-out or a new sign-in, on whichever site, finds them all.
#[tokio::test]
async fn a_use_on_one_site_is_a_use_on_all() {
    let sites = ["industry", "chat", HOST];
    for used in sites {
        for (left, again) in [
            ("industry", false),
            ("chat", false),
            (HOST, false),
            ("industry", true),
            ("chat", true),
        ] {
            let s = rig();
            let landing = s.landing("jules");
            let chat = session_on(&s, "chat", &landing).await;
            let host = session_on(&s, HOST, &landing).await;
            let of = |site: &str| match site {
                "industry" => &landing,
                "chat" => &chat,
                _ => &host,
            };
            for _ in 0..13 {
                s.pass_time(3600);
                s.sign_in.sweep();
                assert!(is_in(&s, used, of(used)).await, "{used}");
            }
            assert!(s.told().await.is_empty(), "{used}");
            let mut new = None;
            if again {
                let (state, nonce) = s.start_sign_in(left).await;
                let path = format!("/auth/callback?code=good&state={state}");
                let cookies = format!("{}; {nonce}", of(left));
                let got = s.get(left, &path, Some(&cookies)).await;
                assert_eq!(got.status, 303, "{}", got.body);
                new = Some(got.cookie(COOKIE));
            } else {
                assert!(is_in(&s, left, of(left)).await, "{used} {left}");
                sign_out(&s, left, of(left)).await;
            }
            for site in sites {
                assert!(!is_in(&s, site, of(site)).await, "{used} {left} {site}");
            }
            if let Some(new) = new {
                assert!(is_in(&s, left, &new).await, "{used} {left}");
            }
            assert_eq!(s.told().await, [HANDLE], "{used} {left}");
        }
    }
}

/// Taking a hand-off is a use too, and another sign-in's use is none of these.
/// What nobody uses is gone after the idle time, on every site at once.
#[tokio::test]
async fn a_sign_in_nobody_uses_is_gone_on_every_site() {
    let s = rig();
    let (landing, other) = (s.landing_as("jules", "h-1"), s.landing_as("jules", "h-2"));
    let host = session_on(&s, HOST, &landing).await;
    let (take, nonce) = handed(&s, "chat", &landing).await;
    let mut headers = axum::http::HeaderMap::new();
    headers.insert("cookie", landing.parse().unwrap());
    let site = tehas_interface_auth::Site::Industry;
    let open = s.sign_in.session(&site, &headers).unwrap();
    s.pass_time(30);
    let chat = s.get("chat", &take, Some(&nonce)).await.cookie(COOKIE);
    s.pass_time(IDLE - 10);
    // The last use was the take: the idle time of all three counts from it.
    s.sign_in.sweep();
    assert!(s.sign_in.alive(&open), "the landing session's too");
    assert_eq!(s.told().await, ["h-2"]);
    assert!(!is_in(&s, "industry", &other).await);
    s.pass_time(10);
    s.sign_in.sweep();
    assert_eq!(s.told().await, ["h-2"]);
    let third = s.landing_as("jules", "h-3");
    s.pass_time(1);
    assert!(is_in(&s, "industry", &third).await);
    for (site, cookie) in [("industry", &landing), ("chat", &chat), (HOST, &host)] {
        assert!(!is_in(&s, site, cookie).await, "{site}");
    }
    assert_eq!(s.told().await, ["h-2", "h-1"]);
}

/// A sign-in that succeeds ends the session the same browser brought, with
/// what was handed from it: on every site, in open streams, in hand-offs, and
/// industry hears of the handle. So a sign-out after it leaves nothing behind.
/// Another browser of the login stays, and a sign-in that fails ends nothing.
#[tokio::test]
async fn a_new_sign_in_ends_the_one_the_browser_brought() {
    for host in ["industry", "chat"] {
        let s = rig();
        let (old, other) = (s.landing_as("jules", "h-1"), s.landing_as("jules", "h-2"));
        let chat = session_on(&s, "chat", &old).await;
        let ticket = session_on(&s, HOST, &old).await;
        let (take, held) = handed(&s, "chat", &old).await;
        let brought = if host == "chat" { &chat } else { &old };
        let mut headers = axum::http::HeaderMap::new();
        headers.insert("cookie", old.parse().unwrap());
        let site = tehas_interface_auth::Site::Industry;
        let open = s.sign_in.session(&site, &headers).unwrap();
        let again = async |code: &str| {
            let (state, nonce) = s.start_sign_in(host).await;
            let path = format!("/auth/callback?code={code}&state={state}");
            s.get(host, &path, Some(&format!("{brought}; {nonce}")))
                .await
        };
        assert_eq!(again("bad").await.status, 400);
        assert!(is_in(&s, "industry", &old).await && is_in(&s, "chat", &chat).await);
        assert!(s.told().await.is_empty());

        let got = again("good").await;
        assert_eq!(got.status, 303, "{}", got.body);
        let new = got.cookie(COOKIE);
        assert!(!is_in(&s, "industry", &old).await, "{host}");
        assert!(!is_in(&s, "chat", &chat).await, "{host}");
        assert!(!is_in(&s, HOST, &ticket).await, "{host}");
        assert!(!s.sign_in.alive(&open), "{host}");
        assert_eq!(s.get("chat", &take, Some(&held)).await.status, 400);
        assert_eq!(s.told().await, ["h-1"], "{host}");
        assert!(is_in(&s, host, &new).await && is_in(&s, "industry", &other).await);
        sign_out(&s, host, &new).await;
        assert!(!is_in(&s, host, &new).await);
        assert!(is_in(&s, "industry", &other).await);
    }
}

/// How the clock may stand between two things: still, on, or back.
const CLOCKS: [i64; 3] = [0, 5, -3600];

/// A `signed-out` ends the sign-ins of the login up to the one it was said of,
/// on each site, and no later one, whatever the clock did meanwhile.
/// A hand-off belongs to the sign-in it came from, whenever it is taken.
#[tokio::test]
async fn an_answer_ends_no_later_sign_in_than_the_one_it_is_about() {
    for clock in CLOCKS {
        let s = rig();
        let (old, mate) = (s.landing_as("jules", "h-1"), s.landing_as("mate", "h-2"));
        let chat = session_on(&s, "chat", &old).await;
        let early = handed(&s, "chat", &old).await;
        let late = handed(&s, HOST, &old).await;
        let asked = who(&s, &old);
        s.pass_time(clock);
        let taken = s.get(HOST, &late.0, Some(&late.1)).await.cookie(COOKIE);
        assert!(is_in(&s, HOST, &taken).await);
        let new = s.landing_as("jules", "h-3");
        let new_chat = session_on(&s, "chat", &new).await;
        let new_handed = handed(&s, HOST, &new).await;
        s.sign_in.end_login(&asked);
        for (host, cookie) in [("industry", &old), ("chat", &chat), (HOST, &taken)] {
            assert!(!is_in(&s, host, cookie).await, "{clock} {host}");
        }
        assert_eq!(s.get("chat", &early.0, Some(&early.1)).await.status, 400);
        for (host, cookie) in [("industry", &new), ("chat", &new_chat), ("industry", &mate)] {
            assert!(is_in(&s, host, cookie).await, "{clock} {host}");
        }
        let got = s.get(HOST, &new_handed.0, Some(&new_handed.1)).await;
        assert_eq!(got.status, 303, "{clock}");
        assert_eq!(s.told().await, ["h-1"], "{clock}");
    }
}

/// An answer about a sign-in whose sessions have ended, by a sign-out, by their
/// time or by a new sign-in in their place, says nothing of the login's others.
/// While one of them lives, on whichever site, it does.
#[tokio::test]
async fn an_answer_about_an_ended_sign_in_ends_nothing() {
    for end in [
        "signed out",
        "past its time",
        "replaced",
        "on the chat",
        "in",
    ] {
        let s = rig();
        let old = s.landing_as("jules", "h-1");
        let soon = Person::new("jules".into(), Secret::new("h-2"), Some(s.now() + 3600));
        let id = s.sign_in.auth().session_for(soon, s.now()).unwrap();
        let new = format!("{COOKIE}={id}");
        let asked = who(&s, &new);
        match end {
            "signed out" => sign_out(&s, "industry", &new).await,
            // Nobody has asked for it since, so it is still in the table.
            "past its time" => s.pass_time(3601),
            "replaced" => {
                let (state, nonce) = s.start_sign_in("industry").await;
                let path = format!("/auth/callback?code=good&state={state}");
                let cookies = format!("{new}; {nonce}");
                let got = s.get("industry", &path, Some(&cookies)).await;
                assert_eq!(got.status, 303, "{}", got.body);
            }
            "on the chat" => {
                session_on(&s, "chat", &new).await;
            }
            _ => {}
        }
        s.sign_in.end_login(&asked);
        let both = ["on the chat", "in"].contains(&end);
        assert_eq!(is_in(&s, "industry", &old).await, !both, "{end}");
        assert!(!is_in(&s, "industry", &new).await, "{end}");
        let mut told = s.told().await;
        told.sort();
        let wanted: &[&str] = if both { &["h-1", "h-2"] } else { &["h-2"] };
        assert_eq!(told, wanted, "{end}");
    }
}

/// Signing in again, when industry answers `signed-out` for the old handle: the
/// new session lives, and another browser's yet older one ends.
#[tokio::test]
async fn a_new_sign_in_outlives_what_is_said_of_the_old_handle() {
    for clock in CLOCKS {
        let provider = Provider {
            gone: true,
            ..Provider::default()
        };
        let s = Rig::with("http", "tehas", provider);
        let (other, old) = (s.landing_as("jules", "h-1"), s.landing_as("jules", "h-2"));
        let (state, nonce) = s.start_sign_in("industry").await;
        s.pass_time(clock);
        let path = format!("/auth/callback?code=good&state={state}");
        let cookies = format!("{old}; {nonce}");
        // A state made after the clock went back is as good as another.
        let got = s.get("industry", &path, Some(&cookies)).await;
        assert_eq!(got.status, 303, "{clock}: {}", got.body);
        let new = got.cookie(COOKIE);
        assert_eq!(s.told().await, ["h-2", "h-1"], "{clock}");
        assert!(is_in(&s, "industry", &new).await, "{clock}");
        assert!(!is_in(&s, "industry", &old).await, "{clock}");
        assert!(!is_in(&s, "industry", &other).await, "{clock}");
        // A sign-out at last ends its own, and the answer nothing later.
        sign_out(&s, "industry", &new).await;
        let next = s.landing_as("jules", "h-9");
        assert_eq!(s.told().await, ["h-2", "h-1", HANDLE], "{clock}");
        assert!(is_in(&s, "industry", &next).await, "{clock}");
    }
}

/// Two browsers of one login, a new sign-in in one and an old one in the other.
/// What is said of the old handle, hours later, is not said of the new one: by
/// 28 when the old session runs out, and by 27 when somebody comes back with it.
#[tokio::test]
async fn an_old_handle_s_end_in_one_browser_is_not_the_other_s() {
    use tehas_interface_server::Sessions;
    let provider = Provider {
        gone: true,
        ..Provider::default()
    };
    let s = Rig::with("http", "tehas", provider);
    let old = s.landing_as("jules", "h-1");
    s.pass_time(3600);
    let new = s.landing_as("jules", "h-2");
    s.pass_time(IDLE - 1800);
    assert!(is_in(&s, "industry", &new).await);
    s.sign_in.sweep();
    assert_eq!(s.told().await, ["h-1"]);
    assert!(!is_in(&s, "industry", &old).await);
    assert!(is_in(&s, "industry", &new).await);

    let s = rig();
    let reads = Arc::new(std::sync::Mutex::new(Reads::SignedOut));
    let on = crate::door::sessions(&s, &reads);
    let old = s.landing_as("jules", "h-1");
    s.pass_time(3600);
    let new = s.landing_as("jules", "h-2");
    s.pass_time(3600);
    let mut headers = axum::http::HeaderMap::new();
    headers.insert("cookie", old.parse().unwrap());
    let session = on.signed_in(&headers).await.unwrap().unwrap();
    assert!(on.reads(&session, crate::FACTORY).await.is_err());
    assert_eq!(s.told().await, ["h-1"]);
    assert!(!is_in(&s, "industry", &old).await);
    assert!(is_in(&s, "industry", &new).await);
}

/// A landing session of `login` under `handle` that ends at the provider at
/// `ends_at`.
fn landing_until(s: &Rig, login: &str, handle: &str, ends_at: Option<i64>) -> String {
    let person = Person::new(login.to_owned(), Secret::new(handle), ends_at);
    let id = s.sign_in.auth().session_for(person, s.now());
    format!("{COOKIE}={}", id.unwrap())
}

/// What is said of the newest handle is said of all, by 28 at its sign-out, by
/// 27, and by the 28 of a sign-in that got no session, while its sign-in goes on
/// at the provider for longer than five minutes or names no end. Within these
/// minutes, and after the end, it is said of that sign-in alone.
#[tokio::test]
async fn the_newest_handle_s_end_is_the_end_of_all() {
    use tehas_interface_server::Sessions;
    const MARGIN: i64 = 5 * 60;
    let ends = [None, Some(MARGIN + 1), Some(MARGIN), Some(1)];
    let mut cases = Vec::new();
    for by in ["28", "27", "no session"] {
        cases.extend(ends.map(|left| (by, left)));
    }
    // One that is over has no session to be asked for by 27.
    cases.push(("no session", Some(0)));
    cases.push(("no session", Some(i64::MIN / 2)));
    for (by, left) in cases {
        let at = format!("{by} {left:?}");
        let ends_at = left.map(|left| crate::NOW + left);
        let answers = Arc::new(Semaphore::new(0));
        let provider = Provider {
            gone: by != "27",
            held: Some(Arc::clone(&answers)),
            ends_at,
            ..Provider::default()
        };
        let s = Rig::with("http", "tehas", provider);
        let mate = s.landing_as("mate", "h-0");
        let old = ["h-1", "h-2"].map(|h| s.landing_as("jules", h));
        let new = match by {
            "no session" => None,
            _ => Some(landing_until(&s, "jules", "h-3", ends_at)),
        };
        match (by, &new) {
            ("28", Some(new)) => sign_out(&s, "industry", new).await,
            ("27", Some(new)) => {
                let reads = Arc::new(std::sync::Mutex::new(Reads::SignedOut));
                let on = crate::door::sessions(&s, &reads);
                let mut headers = axum::http::HeaderMap::new();
                headers.insert("cookie", new.parse().unwrap());
                let session = on.signed_in(&headers).await.unwrap().unwrap();
                assert!(on.reads(&session, crate::FACTORY).await.is_err());
            }
            _ => {
                // The browser goes while industry works on the code.
                let (state, nonce) = s.start_sign_in("industry").await;
                let path = format!("/auth/callback?code=good&state={state}");
                let asking = s.get("industry", &path, Some(&nonce));
                let brief = std::time::Duration::from_millis(20);
                assert!(tokio::time::timeout(brief, asking).await.is_err());
                answers.add_permits(1);
            }
        }
        let alone = left.is_some_and(|left| left <= MARGIN);
        let its = if new.is_some() { "h-3" } else { HANDLE };
        let mut told = s.told().await;
        told.sort();
        let mut wanted = if alone { vec![] } else { vec!["h-1", "h-2"] };
        wanted.push(its);
        wanted.sort();
        assert_eq!(told, wanted, "{at}");
        for cookie in &old {
            assert_eq!(is_in(&s, "industry", cookie).await, alone, "{at}");
        }
        if let Some(new) = &new {
            assert!(!is_in(&s, "industry", new).await, "{at}");
        }
        assert!(is_in(&s, "industry", &mate).await, "{at}");
    }
}

/// A landing session of `login` and `account`, as its cookie.
fn landing_of(s: &Rig, login: &str, account: Option<&str>, handle: &str) -> String {
    let person = Person::new(login.to_owned(), Secret::new(handle), None);
    let person = person.with_account(account.map(str::to_owned));
    let id = s.sign_in.auth().session_for(person, s.now());
    format!("{COOKIE}={}", id.unwrap())
}

/// A refusal ends the earlier sign-ins of the same account, whatever their login is,
/// and none of another account that had the login before. Where one of the two names
/// no account, the login says whose it is. A later one stays all the same. It is so
/// for the answer to a call and for the one to a sign-out.
#[tokio::test]
async fn a_refusal_goes_by_the_account() {
    let (one, two, none) = (Some("1"), Some("2"), None);
    for (login, account, asked, ends) in [
        ("jules", one, one, true),
        ("Jules", one, one, true),
        ("jules-before", one, one, true),
        ("jules", two, one, false),
        ("jules-before", two, one, false),
        ("jules", none, one, true),
        ("Jules", none, one, true),
        ("jules-before", none, one, false),
        ("jules", one, none, true),
        ("jules-before", one, none, false),
        ("jules", Some(""), one, true),
        ("jules", none, none, true),
        ("jules-before", none, none, false),
    ] {
        for by in ["a call", "a sign-out"] {
            let at = format!("{login} {account:?} {asked:?} {by}");
            let provider = Provider {
                gone: true,
                ..Provider::default()
            };
            let s = Rig::with("http", "tehas", provider);
            let old = landing_of(&s, login, account, "h-1");
            let old_chat = session_on(&s, "chat", &old).await;
            let waits = handed(&s, HOST, &old).await;
            let its = landing_of(&s, "jules", asked, "h-2");
            let later = landing_of(&s, "jules", asked, "h-3");
            if by == "a call" {
                s.sign_in.end_login(&who(&s, &its));
            } else {
                sign_out(&s, "industry", &its).await;
            }
            let mut told = s.told().await;
            told.sort();
            assert_eq!(
                told,
                if ends {
                    vec!["h-1", "h-2"]
                } else {
                    vec!["h-2"]
                },
                "{at}"
            );
            assert_eq!(is_in(&s, "industry", &old).await, !ends, "{at}");
            assert_eq!(is_in(&s, "chat", &old_chat).await, !ends, "{at}");
            let got = s.get(HOST, &waits.0, Some(&waits.1)).await;
            assert_eq!(got.status, if ends { 400 } else { 303 }, "{at}");
            assert!(!is_in(&s, "industry", &its).await, "{at}");
            assert!(is_in(&s, "industry", &later).await, "{at}");
        }
    }
}

/// A credential that runs out ends its own sign-in on every site, with its
/// hand-offs, and no other of the login, a newer one or an older one: heard of
/// by a call shortly before the end, and by 28 once the sweep has found it.
#[tokio::test]
async fn a_credential_that_runs_out_ends_its_own_sign_in_alone() {
    for by in ["a call", "the sweep"] {
        let provider = Provider {
            gone: true,
            ..Provider::default()
        };
        let s = Rig::with("http", "tehas", provider);
        let older = landing_of(&s, "jules", Some("1"), "h-1");
        let older_chat = session_on(&s, "chat", &older).await;
        let its = Person::new("jules".into(), Secret::new("h-2"), Some(s.now() + 3600));
        let its = its.with_account(Some("1".to_owned()));
        let its = s.sign_in.auth().session_for(its, s.now()).unwrap();
        let its = format!("{COOKIE}={its}");
        let its_chat = session_on(&s, "chat", &its).await;
        let newer = s.landing_as("jules", "h-3");
        let asked = who(&s, &its);
        s.pass_time(3600 - 1);
        let its_waits = handed(&s, HOST, &its).await;
        let older_waits = handed(&s, HOST, &older).await;
        if by == "a call" {
            s.sign_in.end_login(&asked);
        } else {
            s.pass_time(1);
            s.sign_in.sweep();
        }
        assert_eq!(s.told().await, ["h-2"], "{by}");
        for (site, cookie) in [("industry", &its), ("chat", &its_chat)] {
            assert!(!is_in(&s, site, cookie).await, "{by} {site}");
        }
        let got = s.get(HOST, &its_waits.0, Some(&its_waits.1)).await;
        assert_eq!(got.status, 400, "{by}");
        for (site, cookie) in [
            ("industry", &older),
            ("chat", &older_chat),
            ("industry", &newer),
        ] {
            assert!(is_in(&s, site, cookie).await, "{by} {site}");
        }
        let got = s.get(HOST, &older_waits.0, Some(&older_waits.1)).await;
        assert_eq!(got.status, 303, "{by}");
    }
}

/// Signing in again ends the session of each of two cookies the browser brought,
/// and a cookie of a session that is over is no hindrance.
#[tokio::test]
async fn a_new_sign_in_ends_each_session_the_browser_brought() {
    let s = rig();
    let (one, two) = (s.landing_as("jules", "h-1"), s.landing_as("mate", "h-2"));
    let (state, nonce) = s.start_sign_in("industry").await;
    let path = format!("/auth/callback?code=good&state={state}");
    let got = s
        .get("industry", &path, Some(&format!("{one}; {two}; {nonce}")))
        .await;
    assert_eq!(got.status, 303, "{}", got.body);
    let new = got.cookie(COOKIE);
    assert!(!is_in(&s, "industry", &one).await && !is_in(&s, "industry", &two).await);
    let mut told = s.told().await;
    told.sort();
    assert_eq!(told, ["h-1", "h-2"]);

    s.pass_time(IDLE + 1);
    let (state, nonce) = s.start_sign_in("industry").await;
    let path = format!("/auth/callback?code=good&state={state}");
    let got = s
        .get("industry", &path, Some(&format!("{new}; {nonce}")))
        .await;
    assert_eq!(got.status, 303, "{}", got.body);
    assert!(is_in(&s, "industry", &got.cookie(COOKIE)).await);
    assert_eq!(s.told().await.len(), 3);
}

/// A site that takes a hand-off ends the other sign-in whose session its cookie
/// names, on every site with the hand-offs of it, and industry hears of that
/// handle once. It does so for each of two cookies, and for another person's.
#[tokio::test]
async fn a_hand_off_ends_the_other_sign_in_its_site_held() {
    for host in ["chat", HOST] {
        for login in ["jules", "mate"] {
            let s = rig();
            let (old, older) = (s.landing_as(login, "h-1"), s.landing_as(login, "h-2"));
            let held = session_on(&s, host, &old).await;
            let held_too = session_on(&s, host, &older).await;
            let other = if host == "chat" { HOST } else { "chat" };
            let there = session_on(&s, other, &old).await;
            let waits = handed(&s, other, &old).await;
            let apart = s.landing_as(login, "h-3");
            let new = s.landing_as("jules", "h-4");
            let (take, nonce) = handed(&s, host, &new).await;
            let cookies = format!("{held}; {held_too}; {nonce}");
            let got = s.get(host, &take, Some(&cookies)).await;
            assert_eq!(got.status, 303, "{}", got.body);
            for (site, cookie) in [
                (host, &held),
                (host, &held_too),
                (other, &there),
                ("industry", &old),
                ("industry", &older),
            ] {
                assert!(!is_in(&s, site, cookie).await, "{host} {login} {site}");
            }
            assert_eq!(s.get(other, &waits.0, Some(&waits.1)).await.status, 400);
            for (site, cookie) in [
                (host, &got.cookie(COOKIE)),
                ("industry", &new),
                ("industry", &apart),
            ] {
                assert!(is_in(&s, site, cookie).await, "{host} {login} {site}");
            }
            assert_eq!(s.told().await, ["h-1", "h-2"], "{host} {login}");
        }
    }
}

/// Industry hears of the ended sign-in by the take itself, with no request
/// after it.
#[tokio::test]
async fn industry_hears_of_the_other_sign_in_at_the_take() {
    let s = rig();
    let held = session_on(&s, "chat", &s.landing_as("mate", "h-1")).await;
    let (take, nonce) = handed(&s, "chat", &s.landing_as("jules", "h-2")).await;
    assert!(s.told().await.is_empty());
    s.get("chat", &take, Some(&format!("{held}; {nonce}")))
        .await;
    assert_eq!(s.told().await, ["h-1"]);
}

/// A hand-off of the sign-in that the site's cookie is of already takes that
/// session's place and ends no other, and a cookie of no session is no hindrance.
#[tokio::test]
async fn a_hand_off_of_the_same_sign_in_ends_nothing() {
    let s = rig();
    let landing = s.landing("jules");
    let held = session_on(&s, "chat", &landing).await;
    let (take, nonce) = handed(&s, "chat", &landing).await;
    let got = s
        .get("chat", &take, Some(&format!("{held}; {nonce}")))
        .await;
    let again = got.cookie(COOKIE);
    for (site, cookie) in [("industry", &landing), ("chat", &again)] {
        assert!(is_in(&s, site, cookie).await, "{site}");
    }
    assert!(!is_in(&s, "chat", &held).await);
    assert!(s.told().await.is_empty());
    // Beside one of the same sign-in, one of another still ends.
    let other = session_on(&s, "chat", &s.landing_as("mate", "h-2")).await;
    let (take, nonce) = handed(&s, "chat", &landing).await;
    let cookies = format!("{again}; {other}; {nonce}");
    let got = s.get("chat", &take, Some(&cookies)).await;
    assert!(is_in(&s, "chat", &got.cookie(COOKIE)).await);
    assert!(is_in(&s, "industry", &landing).await && !is_in(&s, "chat", &other).await);
    assert_eq!(s.told().await, ["h-2"]);
    for id in ["f".repeat(64), "x".to_owned(), String::new()] {
        let (take, nonce) = handed(&s, "chat", &landing).await;
        let cookies = format!("{COOKIE}={id}; {nonce}");
        let got = s.get("chat", &take, Some(&cookies)).await;
        assert_eq!(got.status, 303, "{id:?}: {}", got.body);
        assert!(is_in(&s, "chat", &got.cookie(COOKIE)).await, "{id:?}");
    }
    assert_eq!(s.told().await, ["h-2"]);
}

/// Two tabs ask at once, both with the cookie of an earlier sign-in, which ends
/// at the first take. Both go through, and the browser's cookie is the last one's.
#[tokio::test]
async fn two_tabs_take_their_hand_offs_beside_an_earlier_sign_in() {
    let s = rig();
    let old = s.landing_as("mate", "h-1");
    let held = session_on(&s, "chat", &old).await;
    let new = s.landing_as("jules", "h-2");
    let (one, two) = (
        handed(&s, "chat", &new).await,
        handed(&s, "chat", &new).await,
    );
    let mut tabs = Vec::new();
    for (take, nonce) in [&one, &two] {
        let got = s.get("chat", take, Some(&format!("{held}; {nonce}"))).await;
        assert_eq!(got.status, 303, "{}", got.body);
        tabs.push(got.cookie(COOKIE));
    }
    assert!(is_in(&s, "chat", &tabs[1]).await && !is_in(&s, "chat", &tabs[0]).await);
    assert!(is_in(&s, "industry", &new).await);
    assert!(!is_in(&s, "industry", &old).await);
    assert_eq!(s.told().await, ["h-1"]);
}

/// Hand-offs of different sign-ins reach a site one after the other, each with the
/// cookie from before all of them: the last one stays, and each ends the one before
/// it on every site. After ten minutes nothing is remembered.
#[tokio::test]
async fn of_overlapping_hand_offs_the_last_one_stays() {
    for (after, ends) in [(0, true), (600, true), (601, false)] {
        let s = rig();
        let held = session_on(&s, "chat", &s.landing_as("mate", "h-0")).await;
        let mut before: Option<(String, String)> = None;
        for handle in ["h-1", "h-2", "h-3"] {
            let landing = s.landing_as("jules", handle);
            let (take, nonce) = handed(&s, "chat", &landing).await;
            let cookies = format!("{held}; {nonce}");
            let got = s.get("chat", &take, Some(&cookies)).await;
            let chat = got.cookie(COOKIE);
            assert!(is_in(&s, "chat", &chat).await, "{after} {handle}");
            if let Some((landing, chat)) = before {
                assert_eq!(is_in(&s, "chat", &chat).await, !ends, "{after} {handle}");
                assert_eq!(is_in(&s, "industry", &landing).await, !ends, "{after}");
            }
            before = Some((landing, chat));
            s.pass_time(after);
        }
        let told = s.told().await;
        assert_eq!(told.len(), if ends { 3 } else { 1 }, "{after}: {told:?}");
    }
}

/// The hand-offs of a sign-in that ends are gone with it, and not only refused: the
/// site knows no state for the code any more, so it leaves the browser's nonce.
#[tokio::test]
async fn an_ended_sign_in_leaves_no_hand_off_behind() {
    for by in ["nothing", "sign-out", "hand-off", "sign-in", "login"] {
        let s = rig();
        let old = s.landing_as("mate", "h-1");
        let held = session_on(&s, "chat", &old).await;
        let (take, nonce) = handed(&s, HOST, &old).await;
        match by {
            "sign-out" => sign_out(&s, "chat", &held).await,
            "hand-off" => {
                let (take, nonce) = handed(&s, "chat", &s.landing_as("jules", "h-2")).await;
                let cookies = format!("{held}; {nonce}");
                assert_eq!(s.get("chat", &take, Some(&cookies)).await.status, 303);
            }
            "sign-in" => {
                let (state, nonce) = s.start_sign_in("chat").await;
                let path = format!("/auth/callback?code=good&state={state}");
                let cookies = format!("{held}; {nonce}");
                assert_eq!(s.get("chat", &path, Some(&cookies)).await.status, 303);
            }
            "login" => s.sign_in.end_login(&who(&s, &old)),
            _ => s.pass_time(61),
        }
        let got = s.get(HOST, &take, Some(&nonce)).await;
        assert_eq!(got.status, 400, "{by}");
        let cleared = got.set().iter().any(|c| c.starts_with(NONCE));
        assert_eq!(cleared, by == "nothing", "{by}");
    }
}

/// The answer to a take is lost, and the browser still has the cookie of the
/// earlier sign-in, which names nothing now: the site asks for a hand-off anew,
/// and that one signs the person in.
#[tokio::test]
async fn a_lost_answer_to_a_take_leaves_a_way_in() {
    let s = rig();
    let held = session_on(&s, "chat", &s.landing_as("mate", "h-1")).await;
    let new = s.landing_as("jules", "h-2");
    let (take, nonce) = handed(&s, "chat", &new).await;
    let cookies = format!("{held}; {nonce}");
    assert_eq!(s.get("chat", &take, Some(&cookies)).await.status, 303);
    // The same address again: its code is used up, and nobody is ended by it.
    assert_eq!(s.get("chat", &take, Some(&cookies)).await.status, 400);
    let asked = s.get("chat", "/ticket/1", Some(&held)).await;
    assert_eq!(asked.status, 303);
    let passed = s.get("industry", &asked.path(), Some(&new)).await;
    let cookies = format!("{held}; {}", asked.cookie(NONCE));
    let got = s.get("chat", &passed.path(), Some(&cookies)).await;
    assert_eq!(got.status, 303, "{}", got.body);
    assert!(is_in(&s, "chat", &got.cookie(COOKIE)).await);
    assert!(is_in(&s, "industry", &new).await);
    assert_eq!(s.told().await, ["h-1"]);
}

/// A take that is refused ends nothing: a code of no hand-off, another
/// browser's nonce, a hand-off that came too late, and one whose own sign-in
/// has ended or has run out.
#[tokio::test]
async fn a_refused_hand_off_ends_nothing() {
    for why in ["no code", "nonce", "late", "signed out", "run out"] {
        let s = rig();
        let old = s.landing_as("mate", "h-1");
        let held = session_on(&s, "chat", &old).await;
        let new = landing_until(&s, "jules", "h-2", Some(s.now() + 3600));
        let (mut take, mut nonce) = handed(&s, "chat", &new).await;
        match why {
            "no code" => take = format!("/auth/take?code={}", "f".repeat(64)),
            "nonce" => nonce = format!("{NONCE}={}", "f".repeat(64)),
            "late" => s.pass_time(61),
            "run out" => {
                s.pass_time(3600 - 1);
                (take, nonce) = handed(&s, "chat", &new).await;
                s.pass_time(1);
            }
            _ => sign_out(&s, "industry", &new).await,
        }
        let cookies = format!("{held}; {nonce}");
        let got = s.get("chat", &take, Some(&cookies)).await;
        assert_eq!(got.status, 400, "{why}");
        assert!(is_in(&s, "chat", &held).await, "{why}");
        assert!(is_in(&s, "industry", &old).await, "{why}");
    }
}

/// Industry that takes its time to say who may read, and then says that the
/// person is signed out.
struct Slow(Arc<Semaphore>);

impl Readers for Slow {
    async fn reads(&self, _: &Person, _: &str) -> Reads {
        self.0.acquire().await.unwrap().forget();
        Reads::SignedOut
    }

    async fn admin(&self, person: &Person) -> Reads {
        self.reads(person, "").await
    }
}

/// A slow answer about who may read ends the sign-in it was asked for, and not
/// one that came while it was out.
#[tokio::test]
async fn a_slow_answer_about_a_reader_ends_what_was_there_when_it_was_asked() {
    use tehas_interface_server::Sessions;
    for admin in [false, true] {
        let s = rig();
        let answers = Arc::new(Semaphore::new(0));
        let given = crate::door::given(s.origin("industry"));
        let slow = Slow(Arc::clone(&answers));
        let site = tehas_interface_auth::Site::Industry;
        let on = SiteSessions::new(Arc::clone(&s.sign_in), site, slow, &given).unwrap();
        let old = s.landing_as("jules", "h-1");
        let mut headers = axum::http::HeaderMap::new();
        headers.insert("cookie", old.parse().unwrap());
        let session = on.signed_in(&headers).await.unwrap().unwrap();
        let ask = async {
            if admin {
                on.admin(&session).await
            } else {
                on.reads(&session, crate::FACTORY).await
            }
        };
        let meanwhile = async {
            tokio::task::yield_now().await;
            let new = s.landing_as("jules", "h-2");
            answers.add_permits(1);
            new
        };
        let (answer, new) = tokio::join!(ask, meanwhile);
        assert!(answer.is_err());
        assert!(!is_in(&s, "industry", &old).await, "{admin}");
        assert!(is_in(&s, "industry", &new).await, "{admin}");
    }
}

/// Industry was asked who may read and never answers: the session is used all
/// the time and is over at its last hour all the same, on every site.
#[tokio::test]
async fn a_question_nobody_answers_makes_no_session_longer() {
    use tehas_interface_server::Sessions;
    let s = rig();
    let given = crate::door::given(s.origin("industry"));
    let never = Slow(Arc::new(Semaphore::new(0)));
    let site = tehas_interface_auth::Site::Industry;
    let on = SiteSessions::new(Arc::clone(&s.sign_in), site, never, &given).unwrap();
    let landing = s.landing("jules");
    let chat = session_on(&s, "chat", &landing).await;
    let mut headers = axum::http::HeaderMap::new();
    headers.insert("cookie", landing.parse().unwrap());
    let session = on.signed_in(&headers).await.unwrap().unwrap();
    let goes_on = async {
        for _ in 0..24 {
            s.pass_time(SESSION_MAX / 24);
            assert!(is_in(&s, "chat", &chat).await && on.live(&session));
        }
        s.pass_time(1);
        assert!(!on.live(&session));
        assert!(!is_in(&s, "industry", &landing).await && !is_in(&s, "chat", &chat).await);
    };
    tokio::select! {
        biased;
        _ = on.reads(&session, crate::FACTORY) => panic!("it was answered"),
        () = goes_on => {}
    }
    assert_eq!(s.told().await, [HANDLE]);
}

/// The browser keeps the session's cookie as long as the session can live.
#[tokio::test]
async fn the_cookie_lasts_as_long_as_the_session_can() {
    let s = rig();
    let landing = s.sign_in_on("industry", "good").await;
    let cookie = landing.cookie(COOKIE);
    let (take, nonce) = handed(&s, "chat", &cookie).await;
    let chat = s.get("chat", &take, Some(&nonce)).await;
    for got in [landing, chat] {
        let set = got.set();
        let ours = set.iter().find(|c| c.starts_with(COOKIE)).unwrap();
        assert!(
            ours.ends_with(&format!("; Max-Age={SESSION_MAX}")),
            "{ours}"
        );
    }
}

/// Two cookies with the session's name sign nobody in, and the sign-out ends
/// the session of each.
#[tokio::test]
async fn a_sign_out_ends_the_session_of_each_cookie() {
    for turned in [false, true] {
        let s = rig();
        let (one, two) = (s.landing_as("jules", "h-1"), s.landing_as("mate", "h-2"));
        let mut both = [one.as_str(), two.as_str()];
        if turned {
            both.reverse();
        }
        let both = both.join("; ");
        assert!(!is_in(&s, "industry", &both).await);
        sign_out(&s, "industry", &both).await;
        assert!(!is_in(&s, "industry", &one).await && !is_in(&s, "industry", &two).await);
        let mut told = s.told().await;
        told.sort();
        assert_eq!(told, ["h-1", "h-2"]);
    }
}

/// The end of a login tells industry of every handle the login had.
#[tokio::test]
async fn industry_hears_of_each_handle_of_a_login_that_ends() {
    let s = rig();
    let (one, two) = (s.landing_as("jules", "h-1"), s.landing_as("Jules", "h-2"));
    let mate = s.landing_as("mate", "h-3");
    s.sign_in.end_login(&who(&s, &two));
    let mut told = s.told().await;
    told.sort();
    assert_eq!(told, ["h-1", "h-2"]);
    assert!(!is_in(&s, "industry", &one).await);
    assert!(!is_in(&s, "industry", &two).await);
    assert!(is_in(&s, "industry", &mate).await);
}

/// When industry answers a sign-out with the login's end, the login's other
/// sessions end too, and each handle is told of once.
#[tokio::test]
async fn a_sign_out_may_learn_that_the_login_is_over() {
    let provider = Provider {
        gone: true,
        ..Provider::default()
    };
    let s = Rig::with("http", "tehas", provider);
    let (one, two) = (s.landing_as("jules", "h-1"), s.landing_as("jules", "h-2"));
    let mate = s.landing_as("mate", "h-3");
    sign_out(&s, "industry", &two).await;
    assert_eq!(s.told().await, ["h-2", "h-1"]);
    assert!(!is_in(&s, "industry", &one).await);
    assert!(is_in(&s, "industry", &mate).await);
}

/// A session nobody comes back with is found by the sweep.
#[tokio::test]
async fn a_sweep_ends_what_is_past_its_time_and_tells_industry() {
    let s = rig();
    s.landing_as("jules", "h-1");
    s.pass_time(IDLE);
    s.landing_as("mate", "h-2");
    s.sign_in.sweep();
    assert!(s.told().await.is_empty());
    s.pass_time(1);
    s.sign_in.sweep();
    assert_eq!(s.told().await, ["h-1"]);
}

/// A person this crate refuses has their handle given back.
#[tokio::test]
async fn a_refused_person_s_handle_is_given_back() {
    let provider = Provider {
        login: Some("ju les"),
        ..Provider::default()
    };
    let s = Rig::with("http", "tehas", provider);
    let got = s.sign_in_on("industry", "good").await;
    assert_eq!(got.status, 400);
    let why = "the sign-in's answer of who signed in has no login";
    assert_eq!(title(&got), why);
    assert_eq!(s.told().await, [HANDLE]);
    // One who is let in keeps it, and a refused code made none.
    let s = rig();
    assert_eq!(s.sign_in_on("chat", "good").await.status, 303);
    assert_eq!(s.sign_in_on("chat", "bad").await.status, 400);
    assert!(s.told().await.is_empty());
}

/// The browser goes while industry works on the code: the answer is waited for
/// all the same, no session opens, and the handle is given back.
#[tokio::test]
async fn a_browser_that_goes_leaves_no_handle_behind() {
    let held = Arc::new(Semaphore::new(0));
    let provider = Provider {
        held: Some(Arc::clone(&held)),
        ..Provider::default()
    };
    let s = Rig::with("http", "tehas", provider);
    let (state, nonce) = s.start_sign_in("industry").await;
    let path = format!("/auth/callback?code=good&state={state}");
    {
        let asking = s.get("industry", &path, Some(&nonce));
        let gone = tokio::time::timeout(std::time::Duration::from_millis(50), asking);
        assert!(gone.await.is_err(), "industry is still at it");
    }
    assert_eq!(s.provider.asked.lock().unwrap().len(), 1);
    assert!(s.told().await.is_empty());
    held.add_permits(1);
    assert_eq!(s.told().await, [HANDLE]);
}

/// Whether somebody may read is asked anew each time, and `signed-out` ends
/// the login with word to industry.
#[tokio::test]
async fn a_reader_who_is_signed_out_is_told_of() {
    use std::sync::Mutex;
    use tehas_interface_server::Sessions;

    let s = rig();
    let reads = Arc::new(Mutex::new(Reads::Yes));
    let on = crate::door::sessions(&s, &reads);
    let cookie = s.landing("jules");
    let mut headers = axum::http::HeaderMap::new();
    headers.insert("cookie", cookie.parse().unwrap());
    let session = on.signed_in(&headers).await.unwrap().unwrap();
    assert_eq!(on.reads(&session, crate::FACTORY).await.ok(), Some(true));
    *reads.lock().unwrap() = Reads::SignedOut;
    assert!(on.reads(&session, crate::FACTORY).await.is_err());
    assert!(!is_in(&s, "industry", &cookie).await);
    assert_eq!(s.told().await, [HANDLE]);
}

/// One hand-off more to a site takes the place of the session there, and of no
/// other. Industry hears nothing: the handle lives on.
#[tokio::test]
async fn a_sign_in_has_one_session_on_each_site() {
    let s = rig();
    let landing = s.landing("jules");
    let host = session_on(&s, HOST, &landing).await;
    let first = session_on(&s, "chat", &landing).await;
    for (site, cookie) in [("industry", &landing), (HOST, &host), ("chat", &first)] {
        assert!(is_in(&s, site, cookie).await, "{site}");
    }
    let second = session_on(&s, "chat", &landing).await;
    assert!(!is_in(&s, "chat", &first).await);
    for (site, cookie) in [("industry", &landing), (HOST, &host), ("chat", &second)] {
        assert!(is_in(&s, site, cookie).await, "{site}");
    }
    assert!(s.told().await.is_empty());
}

/// A sign-in on a site ends the one before in that browser, also when the
/// browser still brings a cookie whose session a hand-off has replaced.
#[tokio::test]
async fn a_replaced_session_is_remembered() {
    let s = rig();
    let landing = s.landing("jules");
    let first = session_on(&s, "chat", &landing).await;
    let second = session_on(&s, "chat", &landing).await;
    let (state, nonce) = s.start_sign_in("chat").await;
    let path = format!("/auth/callback?code=good&state={state}");
    let cookies = format!("{first}; {nonce}");
    let got = s.get("chat", &path, Some(&cookies)).await;
    let new = got.cookie(COOKIE);
    assert!(is_in(&s, "chat", &new).await);
    assert!(!is_in(&s, "chat", &second).await);
    assert!(!is_in(&s, "industry", &landing).await);
}

/// A sign-out ends what its cookie names. One that comes with the cookie of a
/// session that has ended, as from a page that was still open, ends nothing, also
/// where another has taken its place: an ended session gives no right, not to
/// that either.
#[tokio::test]
async fn a_sign_out_with_a_replaced_cookie_ends_nothing() {
    let s = rig();
    let landing = s.landing_as("jules", "h-1");
    let first = session_on(&s, "chat", &landing).await;
    let second = session_on(&s, "chat", &landing).await;
    sign_out(&s, "chat", &first).await;
    assert!(is_in(&s, "chat", &second).await);
    assert!(is_in(&s, "industry", &landing).await);

    let (state, nonce) = s.start_sign_in("industry").await;
    let path = format!("/auth/callback?code=good&state={state}");
    let cookies = format!("{landing}; {nonce}");
    let got = s.get("industry", &path, Some(&cookies)).await;
    let new = got.cookie(COOKIE);
    assert_eq!(s.told().await, ["h-1"]);
    sign_out(&s, "industry", &landing).await;
    assert!(is_in(&s, "industry", &new).await);
    assert_eq!(s.told().await, ["h-1"]);
    // With its own cookie it does.
    sign_out(&s, "industry", &new).await;
    assert!(!is_in(&s, "industry", &new).await);
}

/// Sixteen browsers of one person are signed in. The next sign-in ends the one
/// that was used longest ago, on each site, and industry hears of that handle.
#[tokio::test]
async fn a_person_has_sixteen_sign_ins() {
    let s = rig();
    let mate = s.landing_as("mate", "h-mate");
    let mut all = Vec::new();
    for n in 0..16 {
        // The case of a login is no matter.
        let login = if n % 2 == 0 { "jules" } else { "Jules" };
        all.push(s.landing_as(login, &format!("h-{n}")));
        s.pass_time(1);
    }
    let chat = session_on(&s, "chat", &all[1]).await;
    for cookie in &all {
        s.pass_time(1);
        assert!(is_in(&s, "industry", cookie).await);
    }
    // The first is used again, so the second is the oldest now.
    s.pass_time(1);
    assert!(is_in(&s, "industry", &all[0]).await);
    let new = s.landing_as("jules", "h-16");
    s.sign_in.sweep();
    assert_eq!(s.told().await, ["h-1"]);
    assert!(!is_in(&s, "industry", &all[1]).await);
    assert!(!is_in(&s, "chat", &chat).await);
    for cookie in [&all[0], &all[2], &all[15], &new, &mate] {
        assert!(is_in(&s, "industry", cookie).await);
    }
}

/// The sixteen are of an account, whatever its login was at each sign-in. The
/// next one ends the oldest of them.
#[tokio::test]
async fn a_new_login_gives_an_account_no_more_sign_ins() {
    let s = rig();
    let mut all = Vec::new();
    for n in 0..16 {
        let login = if n % 2 == 0 { "person-1" } else { "person-one" };
        all.push(landing_of(&s, login, Some("101"), &format!("h-{n}")));
        s.pass_time(1);
    }
    let new = landing_of(&s, "person-one", Some("101"), "h-16");
    s.sign_in.sweep();
    assert_eq!(s.told().await, ["h-0"]);
    assert!(!is_in(&s, "industry", &all[0]).await);
    for cookie in all[1..].iter().chain([&new]) {
        assert!(is_in(&s, "industry", cookie).await);
    }
}

/// An account that took another one's old login ends its own sign-ins alone.
#[tokio::test]
async fn an_account_ends_no_sign_in_of_the_one_that_had_its_login() {
    let s = rig();
    let first = landing_of(&s, "person-1", Some("101"), "h-first");
    s.pass_time(1);
    let mut all = Vec::new();
    for n in 0..17 {
        all.push(landing_of(&s, "person-1", Some("102"), &format!("h-{n}")));
        s.pass_time(1);
    }
    s.sign_in.sweep();
    assert_eq!(s.told().await, ["h-0"]);
    assert!(is_in(&s, "industry", &first).await);
    assert!(is_in(&s, "industry", &all[1]).await);
}

/// The last sign-in of a browser is the one that stays, on every site.
#[tokio::test]
async fn the_last_sign_in_of_a_browser_stays() {
    for (after, ends) in [(0, true), (600, true), (601, false)] {
        let s = rig();
        let old = s.landing_as("jules", "h-1");
        let again = async || {
            let (state, nonce) = s.start_sign_in("industry").await;
            let path = format!("/auth/callback?code=good&state={state}");
            let cookies = format!("{old}; {nonce}");
            let got = s.get("industry", &path, Some(&cookies)).await;
            got.cookie(COOKIE)
        };
        let first = again().await;
        let chat = session_on(&s, "chat", &first).await;
        assert!(is_in(&s, "industry", &first).await);
        s.pass_time(after);
        let second = again().await;
        assert!(is_in(&s, "industry", &second).await);
        assert_eq!(is_in(&s, "industry", &first).await, !ends, "{after}");
        assert_eq!(is_in(&s, "chat", &chat).await, !ends, "{after}");
    }
}

/// Industry hears of four handles at once. The others wait, 1024 of them, and
/// past that the oldest are left out and counted.
#[tokio::test]
async fn industry_hears_of_four_handles_at_once() {
    let gate = Arc::new(Semaphore::new(0));
    let provider = Provider {
        told_held: Some(Arc::clone(&gate)),
        ..Provider::default()
    };
    let s = Rig::with("http", "tehas", provider);
    let all: Vec<String> = (0..1100)
        .map(|n| s.landing_as(&format!("person-{n}"), &format!("h-{n}")))
        .collect();
    // Four at first, so that they are the ones under way.
    for cookie in &all[..4] {
        s.sign_in.auth().end_login(&who(&s, cookie), s.now());
    }
    assert!(s.told().await.is_empty(), "the end alone tells nobody");
    s.sign_in.sweep();
    let mut first = s.told().await;
    first.sort();
    assert_eq!(first, ["h-0", "h-1", "h-2", "h-3"]);
    let not_told = || {
        s.provider
            .not_told
            .load(std::sync::atomic::Ordering::SeqCst)
    };
    assert_eq!(not_told(), 0);
    for cookie in &all[4..] {
        s.sign_in.auth().end_login(&who(&s, cookie), s.now());
        s.sign_in.sweep();
    }
    assert_eq!(s.told().await.len(), 4, "the others wait");
    assert_eq!(not_told(), 1096 - 1024);
    gate.add_permits(1);
    assert_eq!(s.told().await.len(), 5, "one after the other");
    gate.add_permits(2000);
    for _ in 0..100 {
        s.told().await;
    }
    let told = s.told().await;
    assert_eq!(told.len(), 4 + 1024);
    // The ones that waited longest were left out.
    let of = |n: usize| told.contains(&format!("h-{n}"));
    assert!(!(4..76).any(of) && (76..1100).all(of));
}

/// Four times the telling breaks, which is every task there may be, and the
/// others are told of all the same.
#[tokio::test]
async fn a_telling_that_breaks_is_followed_by_another() {
    let s = Rig::with(
        "http",
        "tehas",
        Provider {
            breaks_at: Some("odd"),
            ..Provider::default()
        },
    );
    for handle in ["odd-1", "odd-2", "odd-3", "odd-4", "h-1", "h-2"] {
        let cookie = s.landing_as(handle, handle);
        s.sign_in.auth().end_login(&who(&s, &cookie), s.now());
        s.sign_in.sweep();
    }
    let told = s.told().await;
    assert_eq!(told.len(), 6, "{told:?}");
}

/// Who still waits when the program stops is counted for the log.
#[test]
fn the_sign_outs_left_at_a_stop_are_counted() {
    let provider = Provider {
        told_held: Some(Arc::new(Semaphore::new(0))),
        ..Provider::default()
    };
    let left = Arc::clone(&provider.left);
    let runtime = tokio::runtime::Builder::new_current_thread().build();
    let runtime = runtime.expect("a runtime");
    runtime.block_on(async {
        let s = Rig::with("http", "tehas", provider);
        for n in 0..7 {
            s.landing_as(&format!("person-{n}"), &format!("h-{n}"));
        }
        s.pass_time(IDLE + 1);
        s.sign_in.sweep();
        assert_eq!(s.told().await.len(), 4);
    });
    drop(runtime);
    assert_eq!(left.load(std::sync::atomic::Ordering::SeqCst), 3);
}

/// A runtime that goes down while its thread is breaking ends too, with people
/// still waiting to be told of.
#[test]
fn a_runtime_that_breaks_tells_nobody_more() {
    let broken = std::panic::catch_unwind(|| {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime");
        runtime.block_on(async {
            let provider = Provider {
                told_held: Some(Arc::new(Semaphore::new(0))),
                ..Provider::default()
            };
            let s = Rig::with("http", "tehas", provider);
            for n in 0..20 {
                s.landing_as(&format!("person-{n}"), &format!("h-{n}"));
            }
            s.pass_time(IDLE + 1);
            s.sign_in.sweep();
            assert_eq!(s.told().await.len(), 4);
            std::panic::panic_any("made up");
        });
    });
    let why = broken.expect_err("it broke");
    assert_eq!(why.downcast_ref::<&str>(), Some(&"made up"));
}
