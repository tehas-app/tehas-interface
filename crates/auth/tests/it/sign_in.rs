//! The sign-in on the landing and the chat's site, the hand-off between them
//! and signing out: what industry's tests ask of its server, asked of the
//! fake one.

use tehas_interface_auth::{COOKIE, IDLE, NONCE, STATE_TTL, Site};

use crate::{Provider, REFUSED, Rig, USER_TOKEN, state_in, title};

fn rig() -> Rig {
    Rig::new("http", "tehas")
}

#[tokio::test]
async fn without_a_sign_in_pages_are_the_signin_page_and_data_is_401() {
    let s = rig();
    for path in ["/", "/factory/acme-web"] {
        let got = s.get("industry", path, None).await;
        assert_eq!(got.status, 200, "{path}");
        assert!(got.body.contains("Sign in with GitHub"), "{path}");
        assert!(got.body.contains("href=\"/auth/signin?back="), "{path}");
    }
    // The chat's pages ask the landing site, where a person signs in.
    let got = s.get("chat", "/", None).await;
    assert_eq!(got.status, 303);
    let to = got.location();
    assert!(
        to.starts_with("http://industry.tehas/auth/pass?state="),
        "{to}"
    );
    for (host, path) in [
        ("industry", "/usage.json"),
        ("industry", "/live"),
        ("chat", "/api/factories"),
        ("chat", "/api/acme-web/queue"),
        ("chat", "/api/acme-web/lines?after=0"),
    ] {
        let got = s.get(host, path, None).await;
        assert_eq!(got.status, 401, "{host}{path}");
        assert_eq!(title(&got), "sign in first");
    }
    // Signed in, the same page is the page.
    let cookie = s.sign_in_on("chat", "good").await.cookie(COOKIE);
    let got = s.get("chat", "/api/factories", Some(&cookie)).await;
    assert_eq!((got.status, got.body.as_str()), (200, "jules"));
}

#[tokio::test]
async fn a_sign_in_with_a_bad_state_or_code_opens_no_session() {
    let s = rig();
    let path = format!("/auth/callback?code=good&state={}", "0".repeat(64));
    let got = s.get("industry", &path, None).await;
    assert_eq!(got.status, 400);
    assert!(got.set().is_empty());
    let got = s.sign_in_on("chat", "bad").await;
    assert_eq!(got.status, 400);
    assert!(got.set().is_empty());
    assert_eq!(title(&got), REFUSED);
    let failed = got.failed.expect("the reason, for the log");
    assert_eq!(failed.0, REFUSED);
    // The provider was asked once, for the code the browser brought.
    let asked = s.provider.asked.lock().unwrap().clone();
    assert_eq!(asked, [("http://chat.tehas".into(), "bad".into())]);
}

/// The provider is asked only for a code this browser's sign-in brought, in a
/// code's shape, and for the site it began on.
#[tokio::test]
async fn the_provider_is_asked_for_a_checked_code_alone() {
    let s = rig();
    let (state, nonce) = s.start_sign_in("industry").await;
    let forged = format!("{NONCE}={}", "0".repeat(64));
    for (code, cookie) in [("good", None), ("good", Some(forged.as_str()))] {
        let path = format!("/auth/callback?code={code}&state={state}");
        assert_eq!(s.get("industry", &path, cookie).await.status, 400);
    }
    let (state, nonce_of_odd) = s.start_sign_in("industry").await;
    let path = format!("/auth/callback?code=go%20od&state={state}");
    let got = s.get("industry", &path, Some(&nonce_of_odd)).await;
    assert_eq!(got.status, 400);
    assert!(!got.body.contains("go%20od"), "{}", got.body);
    let (late, _) = s.start_sign_in("industry").await;
    s.pass_time(STATE_TTL + 1);
    let path = format!("/auth/callback?code=good&state={late}");
    assert_eq!(s.get("industry", &path, Some(&nonce)).await.status, 400);
    assert!(s.provider.asked.lock().unwrap().is_empty());

    let got = s.sign_in_on("chat", "good").await;
    assert_eq!(got.status, 303);
    let asked = s.provider.asked.lock().unwrap().clone();
    assert_eq!(asked, [("http://chat.tehas".into(), "good".into())]);
}

#[tokio::test]
async fn a_state_is_used_once_and_only_by_the_browser_that_started_it() {
    let s = rig();
    // Someone else's callback, handed to a person: no nonce, no session.
    let (state, _) = s.start_sign_in("chat").await;
    let path = format!("/auth/callback?code=good&state={state}");
    assert_eq!(s.get("chat", &path, None).await.status, 400);
    // The right browser, once.
    let (state, nonce) = s.start_sign_in("chat").await;
    let path = format!("/auth/callback?code=good&state={state}");
    let first = s.get("chat", &path, Some(&nonce)).await.status;
    let again = s.get("chat", &path, Some(&nonce)).await.status;
    assert_eq!((first, again), (303, 400));
    // A state started on one site is not taken on the other.
    let (state, nonce) = s.start_sign_in("industry").await;
    let path = format!("/auth/callback?code=good&state={state}");
    assert_eq!(s.get("chat", &path, Some(&nonce)).await.status, 400);
}

#[tokio::test]
async fn a_sign_in_comes_back_to_a_path_of_its_own_site() {
    let s = rig();
    for (back, to) in [
        ("%2Ffactory%2Facme-web", "/factory/acme-web"),
        ("https%3A%2F%2Fevil.example%2F", "/"),
        ("%2F%2Fevil.example", "/"),
        ("%2F%5Cevil.example", "/"),
        ("%2F%0D%0Aset-cookie%3A%20a%3Db", "/"),
        ("%zz", "/"),
    ] {
        let got = s
            .get("industry", &format!("/auth/signin?back={back}"), None)
            .await;
        let state = state_in(got.location());
        let path = format!("/auth/callback?code=good&state={state}");
        let got = s.get("industry", &path, Some(&got.cookie(NONCE))).await;
        assert_eq!(got.location(), format!("http://industry.tehas{to}"));
        assert_eq!(got.set().len(), 2, "the session and the spent nonce");
    }
}

#[tokio::test]
async fn signout_forgets_the_session_from_the_site_only() {
    let s = rig();
    let cookie = s.sign_in_on("chat", "good").await.cookie(COOKIE);
    for origin in [Some("http://evil.example"), None] {
        let mut with = vec![("cookie", cookie.as_str())];
        with.extend(origin.map(|o| ("origin", o)));
        let got = s.on("chat", "POST", "/auth/signout", &with).await;
        assert_eq!(got.status, 403, "{origin:?}");
    }
    let got = s.get("chat", "/api/factories", Some(&cookie)).await;
    assert_eq!(got.status, 200, "a sign-out elsewhere changed nothing");
    let with = [("cookie", cookie.as_str()), ("origin", "http://chat.tehas")];
    let got = s.on("chat", "POST", "/auth/signout", &with).await;
    assert_eq!(got.status, 303);
    assert!(got.set()[0].contains("Max-Age=0"), "{:?}", got.set());
    let got = s.get("chat", "/api/factories", Some(&cookie)).await;
    assert_eq!(got.status, 401);
}

#[tokio::test]
async fn one_sign_in_on_the_landing_site_signs_in_the_chat() {
    let s = rig();
    let landing = s.sign_in_on("industry", "good").await.cookie(COOKIE);

    // The chat, without a session: to the landing site, with a nonce here.
    let got = s.get("chat", "/acme-web", None).await;
    assert_eq!(got.status, 303);
    let (nonce, pass) = (got.cookie(NONCE), got.path());

    // The landing site knows the person, and hands back a code.
    let got = s.get("industry", &pass, Some(&landing)).await;
    assert_eq!(got.status, 303);
    let to = got.location();
    assert!(to.starts_with("http://chat.tehas/auth/take?code="), "{to}");
    let take = got.path();
    // The state is used up.
    let got = s.get("industry", &pass, Some(&landing)).await;
    assert_eq!(got.status, 400);

    // Another browser cannot take the code; and a failed try spends it.
    let got = s.get("chat", &take, None).await;
    assert_eq!(got.status, 400);
    assert!(got.set().is_empty());
    let got = s.get("chat", &take, Some(&nonce)).await;
    assert_eq!(got.status, 400, "a code is good for one try");

    // Again, and this time the browser that asked takes it.
    let got = s.get("chat", "/acme-web", None).await;
    let nonce = got.cookie(NONCE);
    let got = s.get("industry", &got.path(), Some(&landing)).await;
    let got = s.get("chat", &got.path(), Some(&nonce)).await;
    assert_eq!(got.status, 303);
    assert_eq!(got.location(), "http://chat.tehas/acme-web");
    let chat = got.cookie(COOKIE);
    assert_ne!(chat, landing, "each site holds a cookie of its own");
    let got = s.get("chat", "/api/factories", Some(&chat)).await;
    assert_eq!(got.status, 200);

    // Signing out on the chat signs out on the landing site too.
    let with = [("cookie", chat.as_str()), ("origin", "http://chat.tehas")];
    let got = s.on("chat", "POST", "/auth/signout", &with).await;
    assert_eq!(got.status, 303);
    let got = s.get("industry", "/usage.json", Some(&landing)).await;
    assert_eq!(got.status, 401);
}

#[tokio::test]
async fn a_hand_off_waits_for_the_sign_in_and_takes_only_the_chat_s_states() {
    let s = rig();
    let pass = s.get("chat", "/", None).await.path();
    let state = state_in(&pass);
    // Not signed in on the landing site: its sign-in page, which comes back
    // to the hand-off.
    let got = s.get("industry", &pass, None).await;
    assert_eq!(got.status, 200);
    let link = format!("href=\"/auth/signin?back=%2Fauth%2Fpass%3Fstate%3D{state}\"");
    assert!(got.body.contains(&link), "{}", got.body);
    // The state waited for the sign-in.
    let landing = s.sign_in_on("industry", "good").await.cookie(COOKIE);
    let got = s.get("industry", &pass, Some(&landing)).await;
    assert_eq!(got.status, 303);
    // A state of the landing site's own sign-in, or none, hands nothing over.
    let (own, _) = s.start_sign_in("industry").await;
    for path in [format!("/auth/pass?state={own}"), "/auth/pass".to_owned()] {
        let got = s.get("industry", &path, Some(&landing)).await;
        assert_eq!(got.status, 400, "{path}");
    }
    // The hand-off's two ends live on their own sites only.
    let got = s.get("chat", &pass, None).await;
    assert_eq!(
        got.status, 303,
        "the chat has no /auth/pass; it asks the landing site"
    );
    let got = s.get("industry", "/auth/take?code=x", None).await;
    assert_eq!(got.status, 200, "{}", got.body);
    assert!(got.body.contains("Sign in with GitHub"));
}

/// A sign-in that cannot start answers 503 with the provider's reason, and
/// sends no one anywhere.
#[tokio::test]
async fn with_no_sign_in_site_a_sign_in_answers_503() {
    let provider = Provider {
        closed: Some("no one signs in here"),
        ..Provider::default()
    };
    let s = Rig::with("http", "tehas", provider, None);
    let got = s.get("industry", "/auth/signin?back=%2F", None).await;
    assert_eq!(got.status, 503, "{}", got.body);
    assert_eq!(title(&got), "no one signs in here");
    assert!(got.headers.get("location").is_none());
    assert!(got.set().is_empty());
    assert_eq!(s.sign_in.auth().pending(), 0, "its state is not kept");
}

/// No answer of a whole sign-in holds the person's token, and the session's
/// id is in its cookie alone.
#[tokio::test]
async fn a_token_is_in_no_answer() {
    let s = rig();
    let got = s.sign_in_on("industry", "good").await;
    let cookie = got.cookie(COOKIE);
    let id = cookie.split_once('=').unwrap().1;
    assert!(!got.location().contains(id) && !got.body.contains(id));
    let page = s.get("industry", "/", Some(&cookie)).await;
    for got in [&got, &page] {
        assert!(!format!("{:?}{}", got.headers, got.body).contains(USER_TOKEN));
    }
}

/// A session ends after its idle time, and each request starts it again.
#[tokio::test]
async fn a_session_ends_when_idle() {
    let s = rig();
    let cookie = s.landing("jules");
    for _ in 0..3 {
        s.pass_time(IDLE);
        assert_eq!(s.get("industry", "/", Some(&cookie)).await.body, "jules");
    }
    s.pass_time(IDLE + 1);
    let got = s.get("industry", "/usage.json", Some(&cookie)).await;
    assert_eq!(got.status, 401);
}

/// A factory's own site and an annex's view site hold no session: the
/// sign-in has nothing there, and a landing cookie opens nothing.
#[tokio::test]
async fn a_site_with_no_session_has_no_sign_in() {
    let s = rig();
    let cookie = s.landing("jules");
    for host in ["acme-web", "obeya-view"] {
        let origin = s.origin(host);
        for (method, path) in [
            ("GET", "/auth/signin"),
            ("GET", "/auth/take?code=x"),
            ("GET", "/auth/pass?state=x"),
            ("GET", "/auth/frame"),
            ("GET", "/auth/callback?code=good&state=x"),
            ("POST", "/auth/signout"),
            ("GET", "/auth"),
            ("GET", "/"),
        ] {
            let with = [("cookie", cookie.as_str()), ("origin", origin.as_str())];
            let got = s.on(host, method, path, &with).await;
            assert_eq!(got.status, 404, "{host} {method} {path}");
            assert!(got.set().is_empty(), "{host} {method} {path}");
        }
    }
    let mut headers = axum::http::HeaderMap::new();
    headers.insert("cookie", cookie.parse().unwrap());
    headers.insert("origin", s.origin("acme-web").parse().unwrap());
    let site = Site::Factory("acme-web".to_owned());
    assert!(s.sign_in.person(&site, &headers).is_none());
    assert!(s.sign_in.check_origin(&site, &headers).is_err());
    assert!(s.sign_in.person(&Site::Industry, &headers).is_some());
}
