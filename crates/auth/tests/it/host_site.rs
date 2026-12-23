//! The host site of a factory: its cookies, its hand-off and its presses, as
//! industry's ticket page tests ask them.

use tehas_interface_auth::{COOKIE, HOST_COOKIE, HOST_NONCE, NONCE};

use crate::{Rig, title};

const HOST: &str = "acme-web-host";
const HOST_ORIGIN: &str = "https://acme-web-host.example.org";
const HTTPS_SITE_ORIGIN: &str = "https://acme-web.example.org";
const PREVIEW_ORIGIN: &str = "https://uat-7.acme-web.example.org";

fn rig() -> Rig {
    Rig::new("https", "example.org")
}

/// A session on the host site through the hand-off, as a browser signed in
/// on the landing site as `login` gets it: the `Set-Cookie` it was given.
async fn host_session(s: &Rig, login: &str) -> String {
    let got = s.get(HOST, "/ticket/398", None).await;
    assert_eq!(got.status, 303);
    let path = got
        .location()
        .strip_prefix("https://industry.example.org")
        .unwrap_or_else(|| panic!("{}", got.location()));
    assert!(path.starts_with("/auth/pass?state="), "{path}");
    let nonce = got.set();
    assert_eq!(nonce.len(), 1, "{nonce:?}");
    assert!(
        nonce[0].starts_with(&format!("{HOST_NONCE}="))
            && nonce[0].contains("Path=/;")
            && nonce[0].contains("Secure")
            && !nonce[0].contains("Domain"),
        "{nonce:?}"
    );
    let passed = s.get("industry", path, Some(&s.landing(login))).await;
    assert_eq!(passed.status, 303, "{}", passed.body);
    let take = passed
        .location()
        .strip_prefix(HOST_ORIGIN)
        .unwrap_or_else(|| panic!("{}", passed.location()));
    assert!(take.starts_with("/auth/take?code="), "{take}");
    let got = s.get(HOST, take, Some(&got.cookie(HOST_NONCE))).await;
    assert_eq!(got.status, 303);
    assert_eq!(got.location(), format!("{HOST_ORIGIN}/ticket/398"));
    let set = got.set();
    assert!(
        set.iter()
            .any(|c| c.starts_with(&format!("{HOST_NONCE}=;"))),
        "{set:?}"
    );
    set.into_iter()
        .find(|c| c.starts_with(&format!("{HOST_COOKIE}=")))
        .expect("a session cookie")
}

fn sent_back(set: &str) -> String {
    set.split(';').next().unwrap().to_owned()
}

#[tokio::test]
async fn a_host_site_holds_its_session_in_a_host_prefixed_cookie_at_its_root() {
    let s = rig();
    let session = host_session(&s, "jules").await;
    // What a browser takes only from this origin: Secure, Path=/, no Domain.
    for want in ["Path=/;", "HttpOnly", "SameSite=Lax", "Secure"] {
        assert!(session.contains(want), "{want}: {session}");
    }
    assert!(!session.contains("Domain"), "{session}");
    let mine = sent_back(&session);
    let got = s.get(HOST, "/ticket/398", Some(&mine)).await;
    assert_eq!((got.status, got.body.as_str()), (200, "jules"));
    let got = s.get(HOST, "/auth/pass?state=x", Some(&mine)).await;
    assert_eq!(got.status, 404);

    // Sign out from anywhere else is refused; from the site itself it ends
    // the session and goes to the factory's own front page.
    let signout = async |origin| {
        let with = [("cookie", mine.as_str()), ("origin", origin)];
        s.on(HOST, "POST", "/auth/signout", &with).await
    };
    for origin in [
        HTTPS_SITE_ORIGIN,
        PREVIEW_ORIGIN,
        "https://chat.example.org",
    ] {
        assert_eq!(signout(origin).await.status, 403, "{origin}");
    }
    let got = signout(HOST_ORIGIN).await;
    assert_eq!(got.status, 303);
    assert_eq!(got.location(), format!("{HTTPS_SITE_ORIGIN}/"));
    assert!(
        got.set()
            .iter()
            .any(|c| c.starts_with(&format!("{HOST_COOKIE}=;")) && c.contains("Max-Age=0")),
        "{:?}",
        got.set()
    );
    let got = s.get(HOST, "/api/ticket/398", Some(&mine)).await;
    assert_eq!(got.status, 401);
}

#[tokio::test]
async fn a_cookie_another_name_could_set_is_not_a_host_site_s_session() {
    // A preview under the factory's name, or a factory under a suffix of
    // more than one label, can set a cookie without the prefix for the whole
    // suffix. Even one that holds a live session id is nothing here.
    let s = rig();
    let tossed = s.landing("jules").replace(HOST_COOKIE, COOKIE);
    let got = s.get(HOST, "/api/ticket/398", Some(&tossed)).await;
    assert_eq!(got.status, 401);
    let got = s.get(HOST, "/ticket/398", Some(&tossed)).await;
    assert_eq!(got.status, 303, "a hand-off, not the page");
    assert!(got.location().contains("/auth/pass?state="));
    let with = [("cookie", tossed.as_str()), ("origin", HOST_ORIGIN)];
    let got = s.on(HOST, "POST", "/api/ticket/399/act", &with).await;
    assert_eq!(got.status, 401);
}

#[tokio::test]
async fn a_host_site_takes_a_press_from_no_other_origin() {
    let s = rig();
    let mine = sent_back(&host_session(&s, "mate").await);
    for origin in [
        Some(HTTPS_SITE_ORIGIN),
        Some(PREVIEW_ORIGIN),
        Some("https://chat.example.org"),
        Some("http://acme-web-host.example.org"),
        None,
    ] {
        let mut with = vec![("cookie", mine.as_str())];
        with.extend(origin.map(|o| ("origin", o)));
        let got = s.on(HOST, "POST", "/api/ticket/399/act", &with).await;
        assert_eq!(got.status, 403, "{origin:?}: {}", got.body);
        assert_eq!(title(&got), "press from the site itself");
    }
    let with = [("cookie", mine.as_str()), ("origin", HOST_ORIGIN)];
    let got = s.on(HOST, "POST", "/api/ticket/399/act", &with).await;
    assert_eq!((got.status, got.body.as_str()), (200, "mate"));
}

#[tokio::test]
async fn over_http_a_host_site_s_cookie_has_no_prefix() {
    // A browser refuses the prefix over http; the settings allow http only
    // under a suffix of one label, where no other name sets this cookie.
    let s = Rig::new("http", "tehas");
    let got = s.get(HOST, "/ticket/398", None).await;
    assert_eq!(got.status, 303);
    let nonce = got.set();
    assert!(
        nonce[0].starts_with("industry_signin=")
            && nonce[0].contains("Path=/;")
            && !nonce[0].contains("Secure"),
        "{nonce:?}"
    );
    let landing = s.landing("jules");
    let passed = s.get("industry", &got.path(), Some(&landing)).await;
    assert!(
        passed
            .location()
            .starts_with("http://acme-web-host.tehas/auth/take?code=")
    );
    let got = s.get(HOST, &passed.path(), Some(&got.cookie(NONCE))).await;
    assert_eq!(got.status, 303);
    let set = got.set();
    let session = set
        .iter()
        .find(|c| c.starts_with("industry_session="))
        .unwrap_or_else(|| panic!("{set:?}"));
    assert!(
        session.contains("Path=/;") && !session.contains("Secure"),
        "{session}"
    );
    let got = s
        .get(HOST, "/api/ticket/398", Some(&got.cookie(COOKIE)))
        .await;
    assert_eq!(got.status, 200);
}
