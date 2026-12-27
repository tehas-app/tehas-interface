//! What the copied tests do not ask: where the provider's sign-in is, how
//! long a hand-off is good, what ends with a login, and who may be signed in.

use tehas_interface_auth::{COOKIE, HANDOFF_TTL, NONCE};

use crate::{Provider, Rig, title};

const HOST: &str = "acme-web-host";

fn rig() -> Rig {
    Rig::new("http", "tehas")
}

/// A host site signs in by the hand-off alone: the provider's two routes are
/// none of its own.
#[tokio::test]
async fn a_host_site_has_no_sign_in_of_the_provider_s() {
    let s = rig();
    let (state, nonce) = s.start_sign_in("industry").await;
    let callback = format!("/auth/callback?code=good&state={state}");
    for path in ["/auth/signin?back=%2F", callback.as_str()] {
        let got = s.get(HOST, path, Some(&nonce)).await;
        assert_eq!(got.status, 303, "{path}");
        let to = got.location();
        assert!(
            to.starts_with("http://industry.tehas/auth/pass?state="),
            "{path}: {to}"
        );
    }
    assert!(s.provider.asked.lock().unwrap().is_empty());
    // The state is still the landing site's to take.
    let got = s.get("industry", &callback, Some(&nonce)).await;
    assert_eq!(got.location(), "http://industry.tehas/");
}

#[tokio::test]
async fn a_hand_off_is_good_for_a_minute() {
    assert_eq!(HANDOFF_TTL, 60);
    for host in ["chat", HOST] {
        for (after, status) in [(60, 303), (61, 400)] {
            let s = rig();
            let asked = s.get(host, "/ticket/1", None).await;
            let landing = s.landing("jules");
            let passed = s.get("industry", &asked.path(), Some(&landing)).await;
            s.pass_time(after);
            let nonce = asked.cookie(NONCE);
            let got = s.get(host, &passed.path(), Some(&nonce)).await;
            assert_eq!(got.status, status, "{host} after {after} s");
            let opened = got.set().iter().any(|c| c.starts_with(COOKIE));
            assert_eq!(opened, status == 303);
        }
    }
}

#[tokio::test]
async fn an_answer_without_a_login_opens_no_session() {
    for login in ["", " ", "ju les", "jules\n", "ju\u{0}les", "jules\u{a0}"] {
        let provider = Provider {
            login: Some(login),
            ..Provider::default()
        };
        let s = Rig::with("http", "tehas", provider);
        let got = s.sign_in_on("industry", "good").await;
        assert_eq!(got.status, 400, "{login:?}");
        let why = "the sign-in's answer of who signed in has no login";
        assert_eq!(title(&got), why);
        let opened = got.set().iter().any(|c| c.starts_with(COOKIE));
        assert!(!opened, "{login:?}");
    }
    let provider = Provider {
        login: Some("a-mate"),
        ..Provider::default()
    };
    let s = Rig::with("http", "tehas", provider);
    let got = s.sign_in_on("industry", "good").await;
    let cookie = got.cookie(COOKIE);
    let page = s.get("industry", "/", Some(&cookie)).await;
    assert_eq!(page.body, "a-mate");
}
