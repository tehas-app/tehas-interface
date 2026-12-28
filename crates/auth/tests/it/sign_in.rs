//! The sign-in on the landing and the chat's site, the hand-off between them
//! and signing out: what industry's tests ask of its server, asked of the
//! fake one.

use axum::http::HeaderMap;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use tehas_interface_auth::{COOKIE, IDLE, NONCE, STATE_TTL, Site};

use crate::{Got, HANDLE, Provider, REFUSED, Rig, form, read, state_in, title};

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
    let spent = format!("{NONCE}=; Path=/auth; HttpOnly; SameSite=Lax; Max-Age=0");
    assert_eq!(got.set(), [spent], "no session, and the nonce is spent");
    assert_eq!(title(&got), REFUSED);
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

/// What nobody signed in gets at `path` of `site`, who comes back to `back`.
async fn gate_back(s: &Rig, site: Site, path: &str, back: &str) -> Got {
    let got = s.sign_in.gate_back(&site, path, back, &HeaderMap::new());
    read(got.expect("nobody is signed in")).await
}

/// The queries that the gate and the way back carry letter by letter.
const QUERIES: [&str; 5] = [
    "?factory=acme-web",
    "?factory=acme-web&back=%2F%2Fevil.example&state=1",
    "?to=https://evil.example//x&factory=a%0D%0Ab",
    "?a=%zz&a=+&&=?/",
    "?",
];

/// The page of the gate leads to the sign-in, and the sign-in back to the
/// address with its query as it was asked.
#[tokio::test]
async fn a_query_comes_back_as_it_was_asked() {
    let s = rig();
    let path = "/v/obeya/room";
    for query in QUERIES {
        let back = format!("{path}{query}");
        let page = gate_back(&s, Site::Industry, path, &back).await;
        let link = format!("/auth/signin?back={}", form(&back));
        assert!(page.body.contains(&format!("href=\"{link}\"")), "{query}");
        let got = s.get("industry", &link, None).await;
        let state = state_in(got.location());
        let at = format!("/auth/callback?code=good&state={state}");
        let got = s.get("industry", &at, Some(&got.cookie(NONCE))).await;
        assert_eq!(got.location(), format!("http://industry.tehas{back}"));
    }
    // By the hand-off too.
    let landing = s.landing("jules");
    for query in QUERIES {
        let back = format!("{path}{query}");
        let asked = gate_back(&s, Site::Chat, path, &back).await;
        assert_eq!(asked.path().split_once("?state=").unwrap().0, "/auth/pass");
        let got = s.get("industry", &asked.path(), Some(&landing)).await;
        let nonce = asked.cookie(NONCE);
        let got = s.get("chat", &got.path(), Some(&nonce)).await;
        assert_eq!(got.location(), format!("http://chat.tehas{back}"));
    }
}

/// An address with a query that is no way back of ours. A refused one leads to
/// the front page, its query with it.
fn no_ways_back() -> Vec<(&'static str, String)> {
    let long = "a".repeat(513 - "/v/obeya/room?f=".len());
    vec![
        ("two slashes", "//evil.example/x?factory=acme-web".into()),
        ("a scheme", "https://evil.example/?factory=acme-web".into()),
        ("a script", "javascript:alert(1)?factory=acme-web".into()),
        ("a host", "evil.example/x?factory=acme-web".into()),
        ("a query alone", "?factory=acme-web".into()),
        ("a backslash", "/v/obeya/room?factory=a\\b".into()),
        (
            "a backslash first",
            "/\\evil.example?factory=acme-web".into(),
        ),
        ("a line end", "/v/obeya/room?f=a\r\nset-cookie: a=b".into()),
        ("a line feed", "/v/obeya/room?f=a\nb".into()),
        ("a control character", "/v/obeya/room?f=a\u{1}b".into()),
        ("a zero", "/v/obeya/room?f=a\0b".into()),
        ("a delete", "/v/obeya/room?f=a\u{7f}b".into()),
        ("a space", "/v/obeya/room?f=a b".into()),
        ("no ASCII", "/v/obeya/room?f=\u{e4}".into()),
        ("too long", format!("/v/obeya/room?f={long}")),
    ]
}

#[tokio::test]
async fn a_way_back_that_is_refused_is_refused_with_its_query() {
    let s = rig();
    for (what, back) in no_ways_back() {
        let link = format!("/auth/signin?back={}", form(&back));
        let got = s.get("industry", &link, None).await;
        let state = state_in(got.location());
        let at = format!("/auth/callback?code=good&state={state}");
        let got = s.get("industry", &at, Some(&got.cookie(NONCE))).await;
        assert_eq!(got.location(), "http://industry.tehas/", "{what}");
    }
    // One letter less is not too long.
    let (_, long) = no_ways_back().pop().unwrap();
    assert_eq!(long.len(), 513);
    let link = format!("/auth/signin?back={}", form(&long[..512]));
    let got = s.get("industry", &link, None).await;
    let at = format!(
        "/auth/callback?code=good&state={}",
        state_in(got.location())
    );
    let got = s.get("industry", &at, Some(&got.cookie(NONCE))).await;
    assert_eq!(got.path(), long[..512]);
}

/// The gate puts none of them on its page or into its cookie: the person comes
/// back to the path that was asked for.
#[tokio::test]
async fn the_gate_leaves_out_a_query_that_is_no_way_back() {
    let s = rig();
    let path = "/v/obeya/room";
    let landing = s.landing("jules");
    for (what, back) in no_ways_back() {
        let page = gate_back(&s, Site::Industry, path, &back).await;
        let link = format!("href=\"/auth/signin?back={}\"", form(path));
        assert!(page.body.contains(&link), "{what}: {}", page.body);
        let asked = gate_back(&s, Site::Chat, path, &back).await;
        let got = s.get("industry", &asked.path(), Some(&landing)).await;
        let nonce = asked.cookie(NONCE);
        let got = s.get("chat", &got.path(), Some(&nonce)).await;
        assert_eq!(got.location(), format!("http://chat.tehas{path}"), "{what}");
    }
}

/// The query stays between the browser and its site: the address of the
/// provider and the one of the hand-off have the state alone, the session's
/// cookie its id, and the log names steps. The nonce's cookie has the way back,
/// under its mark, and nothing else.
#[tokio::test]
async fn a_query_goes_nowhere_but_back() {
    let s = rig();
    let back = "/v/obeya/room?factory=hush-web";
    let holds = |cookie: &str| {
        let (mark, path) = cookie.split_once('=').unwrap().1.split_once('.').unwrap();
        assert!(mark.len() == 64 && mark.bytes().all(|b| b.is_ascii_hexdigit()));
        String::from_utf8(URL_SAFE_NO_PAD.decode(path).unwrap()).unwrap()
    };
    let link = format!("/auth/signin?back={}", form(back));
    let begun = s.get("industry", &link, None).await;
    assert!(!begun.location().contains("hush"), "{}", begun.location());
    assert!(!begun.location().contains("obeya"), "{}", begun.location());
    assert_eq!(holds(&begun.cookie(NONCE)), back);
    let at = |code: &str| {
        let state = state_in(begun.location());
        format!("/auth/callback?code={code}&state={state}")
    };
    let nonce = begun.cookie(NONCE);
    let got = s.get("industry", &at("good"), Some(&nonce)).await;
    let id = got.cookie(COOKIE);
    let id = id.split_once('=').unwrap().1;
    assert!(id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit()));
    // The same way back again is refused, which the log has a line for.
    let got = s.get("industry", &at("good"), Some(&nonce)).await;
    assert_eq!(got.status, 400);
    assert!(!got.body.contains("hush"), "{}", got.body);

    let asked = gate_back(&s, Site::Chat, "/v/obeya/room", back).await;
    assert!(!asked.location().contains("hush"), "{}", asked.location());
    assert_eq!(holds(&asked.cookie(NONCE)), back);
    let log = s.log.lock().unwrap().join(" ");
    assert!(!log.is_empty() && !log.contains("hush"), "{log}");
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
    let s = Rig::with("http", "tehas", provider);
    let got = s.get("industry", "/auth/signin?back=%2F", None).await;
    assert_eq!(got.status, 503, "{}", got.body);
    assert_eq!(title(&got), "no one signs in here");
    assert!(got.headers.get("location").is_none());
    assert!(got.set().is_empty());
}

/// No answer of a whole sign-in holds the person's handle, and the session's
/// id is in its cookie alone.
#[tokio::test]
async fn a_handle_is_in_no_answer() {
    let s = rig();
    let got = s.sign_in_on("industry", "good").await;
    let cookie = got.cookie(COOKIE);
    let id = cookie.split_once('=').unwrap().1;
    assert!(!got.location().contains(id) && !got.body.contains(id));
    let page = s.get("industry", "/", Some(&cookie)).await;
    for got in [&got, &page] {
        assert!(!format!("{:?}{}", got.headers, got.body).contains(HANDLE));
    }
}

/// A session ends after its idle time, and each request starts it again.
#[tokio::test]
async fn a_session_ends_when_idle() {
    let s = rig();
    let cookie = s.landing("jules");
    for _ in 0..2 {
        s.pass_time(IDLE);
        assert_eq!(s.get("industry", "/", Some(&cookie)).await.body, "jules");
    }
    let cookie = s.landing("jules");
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
