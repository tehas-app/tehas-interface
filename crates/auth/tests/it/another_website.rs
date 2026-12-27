//! A sign-in that another website starts waits for a press on our own page.
//! Every other way to it begins at once. What a browser says of who led it
//! here is `Sec-Fetch-Site`.

use tehas_interface_auth::{COOKIE, HOST_COOKIE, HOST_NONCE, NONCE};

use crate::{CHALLENGE, Got, OBEYA, Provider, Rig, form, frame_path, state_in};

const SAYS: &str = "sec-fetch-site";
const PROVIDER: &str = "https://provider.example/sign-in?";

fn rig() -> Rig {
    Rig::new("https", "example.org")
}

/// `GET path` of `host` by a browser that says it was led here from `site`.
async fn led(s: &Rig, host: &str, path: &str, site: &str, cookie: Option<&str>) -> Got {
    let mut with = vec![(SAYS, site)];
    with.extend(cookie.map(|c| ("cookie", c)));
    s.on(host, "GET", path, &with).await
}

/// Where the button of the sign-in page `got` leads. The page starts nothing.
fn button(got: &Got) -> String {
    assert_eq!(got.status, 200, "{}", got.body);
    assert!(got.set().is_empty(), "{:?}", got.set());
    assert_eq!(got.location(), "");
    assert!(got.body.contains("Sign in with GitHub"), "{}", got.body);
    let mut links = got.body.split("href=\"").skip(1);
    let ours = links.find(|l| l.starts_with("/auth/signin"));
    let link = ours.expect("a button").split('"').next().unwrap();
    link.to_owned()
}

/// Presses the button of `page` on `host` and goes through the provider, whose
/// way back is from another website. Returns the answer that signs in.
async fn press(s: &Rig, host: &str, page: &Got) -> Got {
    let begun = led(s, host, &button(page), "same-origin", None).await;
    assert_eq!(begun.status, 303, "{}", begun.body);
    assert!(begun.location().starts_with(PROVIDER));
    let nonce = begun.cookie(cookie_name(NONCE).as_str());
    let state = state_in(begun.location());
    let path = format!("/auth/callback?code=good&state={state}");
    let got = led(s, host, &path, "cross-site", Some(&nonce)).await;
    assert_eq!(got.status, 303, "{}", got.body);
    got
}

/// The name on https.
fn cookie_name(name: &str) -> String {
    format!("__Host-{name}")
}

#[tokio::test]
async fn a_sign_in_that_another_website_starts_waits_for_a_press() {
    let s = rig();
    let back = "/factory/acme-web?tab=2&x=%C3%A4";
    let path = format!("/auth/signin?back={}", form(back));
    for host in ["industry", "chat"] {
        let page = led(&s, host, &path, "cross-site", None).await;
        assert_eq!(button(&page), path, "{host}: the way back is kept");
        let got = press(&s, host, &page).await;
        assert_eq!(got.location(), format!("{}{back}", s.origin(host)));
        got.cookie(&cookie_name(COOKIE));
    }
}

/// The page is the answer to everybody led here from another website, whatever
/// else the browser says. No cache serves it unasked and no page frames it.
#[tokio::test]
async fn nothing_else_a_browser_says_begins_the_sign_in() {
    let s = rig();
    let signed_in = s.landing("jules");
    for also in [
        ("cookie", signed_in.as_str()),
        ("sec-fetch-user", "?1"),
        ("sec-fetch-dest", "iframe"),
        (SAYS, "none"),
    ] {
        let with = [also, (SAYS, "cross-site")];
        let page = s.on("industry", "GET", "/auth/signin", &with).await;
        assert_eq!(button(&page), "/auth/signin?back=%2F", "{also:?}");
        assert_eq!(page.headers["cache-control"], "private, no-store");
        let policy = page.headers["content-security-policy"].to_str().unwrap();
        assert!(policy.contains("frame-ancestors 'none'"), "{policy}");
    }
}

/// The page asks industry nothing: it is there while nobody can sign in.
#[tokio::test]
async fn the_page_before_the_press_asks_the_provider_nothing() {
    let provider = Provider {
        closed: Some("no one signs in here"),
        ..Provider::default()
    };
    let s = Rig::with("https", "example.org", provider);
    for host in ["industry", "chat"] {
        let page = led(&s, host, "/auth/signin", "cross-site", None).await;
        assert_eq!(button(&page), "/auth/signin?back=%2F", "{host}");
        let got = led(&s, host, &button(&page), "same-origin", None).await;
        assert_eq!(got.status, 503, "{host}");
    }
}

#[tokio::test]
async fn any_other_way_to_the_sign_in_begins_it_at_once() {
    let s = rig();
    for host in ["industry", "chat"] {
        for site in ["same-origin", "same-site", "none"] {
            let got = led(&s, host, "/auth/signin?back=%2Fx", site, None).await;
            assert_eq!(got.status, 303, "{host} {site}: {}", got.body);
            assert!(got.location().starts_with(PROVIDER), "{host} {site}");
        }
        let got = s.get(host, "/auth/signin?back=%2Fx", None).await;
        assert_eq!(got.status, 303, "{host}, a browser that says nothing");
        assert!(got.location().starts_with(PROVIDER), "{host}");
    }
}

/// The button leads back to a path of its own site and nowhere else.
#[tokio::test]
async fn the_way_back_is_checked_before_it_is_on_the_page() {
    let s = rig();
    for back in [
        "https%3A%2F%2Fevil.example%2F",
        "%2F%2Fevil.example",
        "%2F%5Cevil.example",
        "%2F%0D%0Aset-cookie%3A%20a%3Db",
        "%zz",
        "\"%3E%3Cb%3E",
    ] {
        let path = format!("/auth/signin?back={back}").replace('"', "%22");
        let page = led(&s, "industry", &path, "cross-site", None).await;
        assert_eq!(button(&page), "/auth/signin?back=%2F", "{back}");
        assert!(!page.body.contains("evil"), "{}", page.body);
    }
}

/// A page of the landing site that needs a sign-in, opened from another
/// website: one press, and the person is there.
#[tokio::test]
async fn a_link_to_a_landing_page_takes_one_press() {
    let s = rig();
    let path = "/factory/acme-web";
    let page = led(&s, "industry", path, "cross-site", None).await;
    let got = press(&s, "industry", &page).await;
    assert_eq!(got.location(), format!("{}{path}", s.origin("industry")));
}

/// The same on the chat's site and a factory's host site, which sign in by the
/// hand-off. The browser calls every step of it `cross-site`, since the first
/// one was.
#[tokio::test]
async fn a_link_to_the_chat_or_a_host_site_takes_one_press() {
    let s = rig();
    for (host, path, nonce, session) in [
        ("chat", "/acme-web", cookie_name(NONCE), cookie_name(COOKIE)),
        (
            "acme-web-host",
            "/ticket/398",
            HOST_NONCE.to_owned(),
            HOST_COOKIE.to_owned(),
        ),
    ] {
        let asked = led(&s, host, path, "cross-site", None).await;
        assert_eq!(asked.status, 303, "{host}");
        let page = led(&s, "industry", &asked.path(), "cross-site", None).await;
        let got = press(&s, "industry", &page).await;
        assert_eq!(got.path(), asked.path(), "{host}: back to the hand-off");
        let landing = got.cookie(&cookie_name(COOKIE));

        let got = led(&s, "industry", &got.path(), "cross-site", Some(&landing)).await;
        assert_eq!(got.status, 303, "{host}: {}", got.body);
        let nonce = asked.cookie(&nonce);
        let got = led(&s, host, &got.path(), "cross-site", Some(&nonce)).await;
        assert_eq!(got.location(), format!("{}{path}", s.origin(host)));
        got.cookie(&session);
    }
}

/// The window an annex's page opens, whose annex may be on a website of its
/// own: one press, and the code is posted.
#[tokio::test]
async fn an_annex_s_page_signs_in_with_one_press() {
    let s = rig();
    let path = frame_path(OBEYA, CHALLENGE);
    let page = led(&s, "industry", &path, "cross-site", None).await;
    let got = press(&s, "industry", &page).await;
    assert_eq!(got.path(), path);
    let landing = got.cookie(&cookie_name(COOKIE));
    let got = led(&s, "industry", &path, "cross-site", Some(&landing)).await;
    assert_eq!(got.status, 200, "{}", got.body);
    assert!(got.body.contains("postMessage"), "{}", got.body);
}

/// After a sign-in that failed the link to begin again is on our own page, so
/// it begins at once.
#[tokio::test]
async fn to_begin_again_after_a_failure_takes_one_press() {
    let s = rig();
    let with = [(SAYS, "cross-site"), ("accept", "text/html")];
    let path = "/auth/callback?code=good&state=x";
    let got = s.on("industry", "GET", path, &with).await;
    assert_eq!(got.status, 400);
    let again = "/auth/signin?back=%2F";
    assert!(got.body.contains(&format!("href=\"{again}\"")));
    let got = led(&s, "industry", again, "same-origin", None).await;
    assert!(got.location().starts_with(PROVIDER), "{}", got.body);
}
