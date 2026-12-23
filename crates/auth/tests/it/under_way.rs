//! A sign-in under way is its browser's: what the state and the nonce cookie
//! vouch for, how long, how often, and what happens when it comes to nothing.

use tehas_interface_auth::{
    Auth, HANDOFF_TTL, HOST_COOKIE, HOST_NONCE, NONCE, STATE_TTL, STATES_MAX, Secret, Sites,
    session_of,
};

use crate::{HANDLE, Provider, Rig, state_in, title};

const SITE: &str = "http://industry.tehas";
const CHAT: &str = "http://chat.tehas";
const REFUSAL: &str = "the sign-in is not one this browser started, or it took too long";

fn auth() -> Auth {
    let origin = SITE.to_owned();
    Auth::new(Sites { origin })
}

/// A sign-in on `site`, back to `path`: its state, and the cookie.
fn start(a: &Auth, site: &str, path: &str, now: i64) -> (String, String) {
    let s = a.start(site, path, now).unwrap();
    (s.state.expose().to_owned(), format!("{NONCE}={}", s.nonce))
}

/// The path a sign-in goes back to, or nothing when it is refused.
fn back(a: &Auth, site: &str, state: &str, nonce: &str, now: i64) -> Option<String> {
    let got = a.finish(site, "good", state, Some(nonce), now);
    got.ok().map(|f| f.path)
}

/// Any number of starts and hand-offs leaves one that began before them as it
/// was.
#[test]
fn a_sign_in_under_way_outlasts_any_number_of_others() {
    let a = auth();
    let landing = a
        .session_for(
            tehas_interface_auth::Person::new("jules".into(), Secret::new(HANDLE), None),
            1_000,
        )
        .unwrap();
    let (state, nonce) = start(&a, SITE, "/factory/acme-web", 1_000);
    let asked = a.ask(CHAT, "/acme-web", 1_000).unwrap();
    for _ in 0..3 * STATES_MAX {
        a.start(SITE, "/", 1_001).unwrap();
        a.ask(CHAT, "/", 1_001).unwrap();
    }
    let to = back(&a, SITE, &state, &nonce, 1_002);
    assert_eq!(to.as_deref(), Some("/factory/acme-web"));
    let cookie = format!("{}={landing}", tehas_interface_auth::COOKIE);
    let asked_state = state_in(&asked.url);
    let to = a.pass(&asked_state, Some(&cookie), 1_002).unwrap().unwrap();
    let code = to.split("code=").nth(1).unwrap();
    let nonce = format!("{NONCE}={}", asked.nonce);
    let (_, path) = a.take(CHAT, code, Some(&nonce), 1_003).unwrap();
    assert_eq!(path, "/acme-web");
}

/// One signed-in person's many hand-offs drop none of another's.
#[test]
fn a_hand_off_outlasts_any_number_of_another_person_s() {
    let a = auth();
    let session = |login: &str, handle: &str| {
        let person = tehas_interface_auth::Person::new(login.into(), Secret::new(handle), None);
        let id = a.session_for(person, 1_000).unwrap();
        format!("{}={id}", tehas_interface_auth::COOKIE)
    };
    let (jules, mate) = (session("jules", "h-1"), session("mate", "h-2"));
    let hand = |cookie: &str| {
        let asked = a.ask(CHAT, "/", 1_000).unwrap();
        let to = a.pass(&state_in(&asked.url), Some(cookie), 1_000);
        let to = to.unwrap().unwrap();
        let code = to.split("code=").nth(1).unwrap().to_owned();
        (code, format!("{NONCE}={}", asked.nonce))
    };
    let (code, nonce) = hand(&jules);
    for _ in 0..STATES_MAX + 50 {
        hand(&mate);
    }
    assert!(a.take(CHAT, &code, Some(&nonce), 1_001).is_ok());
}

/// The mark holds the site, the browser, the path and the time together:
/// change one of them and there is no sign-in.
#[test]
fn a_sign_in_comes_back_only_as_it_began() {
    let a = auth();
    let begun = || start(&a, SITE, "/a", 1_000);
    let (state, nonce) = begun();
    let to = back(&a, SITE, &state, &nonce, 1_001);
    assert_eq!(to.as_deref(), Some("/a"));

    // The site.
    let (state, nonce) = begun();
    assert_eq!(back(&a, CHAT, &state, &nonce, 1_001), None);
    // The browser: none, another sign-in's, and one cut short.
    let (_, other) = begun();
    assert!(a.finish(SITE, "good", &state, None, 1_001).is_err());
    assert_eq!(back(&a, SITE, &state, &other, 1_001), None);
    assert_eq!(back(&a, SITE, &state, &nonce[..60], 1_001), None);
    // The path.
    let (_, elsewhere) = start(&a, SITE, "/b", 1_000);
    let mark = nonce.split_once('.').unwrap().0;
    let path = elsewhere.split_once('.').unwrap().1;
    let mixed = format!("{mark}.{path}");
    assert_eq!(back(&a, SITE, &state, &mixed, 1_001), None);
    // The time, which is the state's first digits.
    let later = format!("{:010x}{}", 5_000, &state[10..]);
    assert_eq!(back(&a, SITE, &later, &nonce, 1_001), None);
    // Every other digit of it.
    for at in 0..64 {
        let mut changed = state.clone().into_bytes();
        changed[at] = if changed[at] == b'0' { b'1' } else { b'0' };
        let changed = String::from_utf8(changed).unwrap();
        assert_eq!(back(&a, SITE, &changed, &nonce, 1_001), None, "{at}");
    }
    // None of that used it up.
    assert!(back(&a, SITE, &state, &nonce, 1_001).is_some());
}

/// The program reads the age from the state, whatever the cookie's own is.
#[test]
fn a_sign_in_ends_after_its_time() {
    let a = auth();
    for (after, good) in [(STATE_TTL, true), (STATE_TTL + 1, false)] {
        let (state, nonce) = start(&a, SITE, "/", 1_000);
        let to = back(&a, SITE, &state, &nonce, 1_000 + after);
        assert_eq!(to.is_some(), good, "{after}");
        let asked = a.ask(CHAT, "/", 1_000).unwrap();
        let passed = a.pass(&state_in(&asked.url), None, 1_000 + after);
        assert_eq!(passed.is_ok(), good, "{after}");
    }
}

/// A mark of one kind is none of another: a hand-off's state finishes no
/// sign-in, though its browser is right.
#[test]
fn a_hand_off_s_state_is_no_sign_in_s() {
    let a = auth();
    let asked = a.ask(CHAT, "/", 1_000).unwrap();
    let nonce = format!("{NONCE}={}", asked.nonce);
    assert_eq!(back(&a, CHAT, &state_in(&asked.url), &nonce, 1_001), None);
    let (state, nonce) = start(&a, CHAT, "/", 1_000);
    assert!(a.pass(&state, None, 1_001).is_err());
    assert!(back(&a, CHAT, &state, &nonce, 1_001).is_some());
}

/// The way back is a path of the site, also when what was marked is not.
#[test]
fn the_way_back_is_held_to_a_path_of_the_site_again() {
    let a = auth();
    for path in ["//evil.example/x", "https://evil.example/", "/a\r\nb: c"] {
        let (state, nonce) = start(&a, SITE, path, 1_000);
        let to = back(&a, SITE, &state, &nonce, 1_001);
        assert_eq!(to.as_deref(), Some("/"), "{path}");
    }
}

/// The way back of a sign-in takes its nonce from the browser, whether it signs
/// in or not, and industry is asked for its code once. The same state again, by a
/// browser that kept the cookie, asks nobody.
#[tokio::test]
async fn a_sign_in_has_one_way_back() {
    let spent = |set: &[String]| {
        let gone = format!("{NONCE}=; Path=/auth;");
        set.iter().any(|c| c.starts_with(&gone))
    };
    for (code, status) in [("good", 303), ("bad", 400), ("no%20code", 400)] {
        let s = Rig::new("http", "tehas");
        let (state, nonce) = s.start_sign_in("industry").await;
        let path = format!("/auth/callback?code={code}&state={state}");
        let got = s.get("industry", &path, Some(&nonce)).await;
        assert_eq!(got.status, status, "{code}");
        assert!(spent(&got.set()), "{code}: {:?}", got.set());
        let again = s.get("industry", &path, Some(&nonce)).await;
        assert_eq!((again.status, title(&again).as_str()), (400, REFUSAL));
        let asked = s.provider.asked.lock().unwrap().len();
        assert_eq!(asked, usize::from(code != "no%20code"), "{code}");
    }
    // A hand-off's too, here one that is taken too late.
    let s = Rig::new("http", "tehas");
    let landing = s.landing("jules");
    let asked = s.get("chat", "/", None).await;
    let passed = s.get("industry", &asked.path(), Some(&landing)).await;
    s.pass_time(HANDOFF_TTL + 1);
    let nonce = asked.cookie(NONCE);
    let got = s.get("chat", &passed.path(), Some(&nonce)).await;
    assert_eq!(got.status, 400);
    assert!(spent(&got.set()), "{:?}", got.set());
}

/// Two tabs of one browser that sign in at once share the cookie, which is the
/// later one's. The earlier one that comes back first is refused and leaves the
/// cookie, so the later one gets in, to where that person was going.
#[tokio::test]
async fn of_two_tabs_the_later_one_gets_in() {
    let s = Rig::new("http", "tehas");
    for host in ["industry", "chat"] {
        let (first, _) = s.start_sign_in(host).await;
        let (second, nonce) = s.start_sign_in(host).await;
        let back = |state: &str| format!("/auth/callback?code=good&state={state}");
        let got = s.get(host, &back(&first), Some(&nonce)).await;
        assert_eq!((got.status, title(&got).as_str()), (400, REFUSAL));
        assert!(got.set().is_empty(), "{host}: {:?}", got.set());
        let got = s.get(host, &back(&second), Some(&nonce)).await;
        assert_eq!(got.status, 303, "{host}");
    }
    let landing = s.landing("jules");
    for host in ["chat", "acme-web-host"] {
        let first = s.get(host, "/ticket/7", None).await;
        let second = s.get(host, "/ticket/8", None).await;
        let nonce = second.cookie(NONCE);
        let mut takes = Vec::new();
        for asked in [&first, &second] {
            let passed = s.get("industry", &asked.path(), Some(&landing)).await;
            takes.push(passed.path());
        }
        let got = s.get(host, &takes[0], Some(&nonce)).await;
        assert_eq!(got.status, 400, "{host}");
        assert!(got.set().is_empty(), "{host}: {:?}", got.set());
        let got = s.get(host, &takes[1], Some(&nonce)).await;
        assert_eq!(got.location(), format!("{}/ticket/8", s.origin(host)));
    }
}

/// A name that only looks like ours is another's, whatever stands before it.
#[test]
fn a_cookie_s_name_is_ours_to_the_letter() {
    let id = "a".repeat(64);
    let site = "https://industry.example.org";
    for before in ["", " ", "\t", " \t "] {
        let header = format!("a=1;{before}{HOST_COOKIE}={id}");
        assert_eq!(session_of(site, &header), Some(id.as_str()), "{before:?}");
    }
    for before in [
        "\u{2000}", "\u{a0}", "\u{3000}", "\u{85}", "\u{b}", "\u{c}", "x",
    ] {
        for header in [
            format!("{before}{HOST_COOKIE}={id}"),
            format!("a=1; {before}{HOST_COOKIE}={id}"),
        ] {
            assert_eq!(session_of(site, &header), None, "{header:?}");
        }
        let mine = format!("{HOST_COOKIE}={}", "b".repeat(64));
        let both = format!("{before}{HOST_COOKIE}={id}; {mine}");
        assert_eq!(session_of(site, &both), Some("b".repeat(64).as_str()));
    }
}

/// Each sign-in this crate refuses is one line of the caller's log: the step,
/// in fixed words. What the exchange refuses it logs itself, and one that
/// succeeds has no line.
#[tokio::test]
async fn a_refused_sign_in_is_one_line_with_its_step() {
    let with = |login, ends_at| {
        let provider = Provider {
            login,
            ends_at,
            ..Provider::default()
        };
        Rig::with("http", "tehas", provider, None)
    };
    let s = with(None, None);
    assert_eq!(s.sign_in_on("industry", "good").await.status, 303);
    assert_eq!(s.sign_in_on("industry", "bad").await.status, 400);
    assert!(s.log.lock().unwrap().is_empty());
    for (path, step) in [
        (
            "/auth/callback?code=good&state=x",
            "the way back from the provider",
        ),
        (
            "/auth/pass?state=x",
            "the hand-off, asked of the landing site",
        ),
    ] {
        assert_eq!(s.get("industry", path, None).await.status, 400);
        assert_eq!(std::mem::take(&mut *s.log.lock().unwrap()), [step]);
    }
    assert_eq!(s.sign_in_on("industry", "no%20code").await.status, 400);
    let step = "the way back from the provider";
    assert_eq!(std::mem::take(&mut *s.log.lock().unwrap()), [step]);
    assert_eq!(s.get("chat", "/auth/take?code=x", None).await.status, 400);
    let step = "the hand-off, taken on the site that asked";
    assert_eq!(*s.log.lock().unwrap(), [step]);
    let s = with(Some("ju les"), None);
    assert_eq!(s.sign_in_on("industry", "good").await.status, 400);
    assert_eq!(*s.log.lock().unwrap(), ["the person, who has no login"]);
    let s = with(None, Some(0));
    assert_eq!(s.sign_in_on("industry", "good").await.status, 400);
    assert_eq!(
        *s.log.lock().unwrap(),
        ["the person, whose sign-in is over"]
    );
}

/// Another run of the program knows no sign-in of the one before: a browser
/// gets a page that says so, with a link that begins another, and any other
/// caller the problem.
#[tokio::test]
async fn after_a_restart_a_sign_in_under_way_says_so_and_begins_again() {
    let (before, after) = (Rig::new("http", "tehas"), Rig::new("http", "tehas"));
    let (state, nonce) = before.start_sign_in("industry").await;
    let path = format!("/auth/callback?code=good&state={state}");
    let html = ("accept", "text/html,application/xhtml+xml,*/*;q=0.8");
    let cookie = ("cookie", nonce.as_str());
    let got = after.on("industry", "GET", &path, &[html, cookie]).await;
    assert_eq!(got.status, 400);
    assert_eq!(got.headers["content-type"], "text/html; charset=utf-8");
    assert_eq!(got.headers["cache-control"], "no-store");
    assert!(got.headers.contains_key("content-security-policy"));
    assert!(got.body.contains(REFUSAL), "{}", got.body);
    let link = "href=\"/auth/signin?back=%2F\"";
    assert!(got.body.contains(link), "{}", got.body);
    assert!(after.provider.asked.lock().unwrap().is_empty());
    let got = after.on("industry", "GET", &path, &[cookie]).await;
    assert_eq!(title(&got), REFUSAL);

    // A hand-off under way: each site says so and leads to a sign-in.
    let asked = before.get("acme-web-host", "/ticket/7", None).await;
    let got = after.on("industry", "GET", &asked.path(), &[html]).await;
    assert_eq!(got.status, 400);
    assert!(got.body.contains("href=\"/\""), "{}", got.body);
    for (host, link) in [
        ("chat", "href=\"/\""),
        ("acme-web-host", "href=\"http://industry.tehas/\""),
    ] {
        let got = after.on(host, "GET", "/auth/take?code=x", &[html]).await;
        assert_eq!(got.status, 400);
        assert!(got.body.contains(link), "{host}: {}", got.body);
    }
}

/// Without an address nobody is sent anywhere, and the browser gets no
/// cookie: a sentence, and the way to begin again where the person was.
#[tokio::test]
async fn a_sign_in_without_an_address_is_a_sentence_and_sets_nothing() {
    let provider = Provider {
        closed: Some("industry is <away>"),
        ..Provider::default()
    };
    let s = Rig::with("http", "tehas", provider, None);
    let html = [("accept", "text/html")];
    let path = "/auth/signin?back=%2Ffactory%2Facme-web";
    let got = s.on("industry", "GET", path, &html).await;
    assert_eq!(got.status, 503);
    assert!(got.set().is_empty() && got.location().is_empty());
    assert!(
        got.body.contains("industry is &lt;away&gt;."),
        "{}",
        got.body
    );
    let link = "href=\"/auth/signin?back=%2Ffactory%2Facme-web\"";
    assert!(got.body.contains(link), "{}", got.body);
}

/// On https the whole round goes by the prefixed cookies on every site, and a
/// cookie another name could have set beside them changes nothing.
#[tokio::test]
async fn on_https_the_landing_and_the_chat_read_their_prefixed_cookies_alone() {
    let s = Rig::new("https", "example.org");
    let other = s.landing_as("mate", "h-2");
    let tossed = other.replace(HOST_COOKIE, "industry_session");
    for host in ["industry", "chat"] {
        let got = s.get(host, "/auth/signin?back=%2F", None).await;
        let (state, nonce) = (state_in(got.location()), got.cookie(HOST_NONCE));
        let path = format!("/auth/callback?code=good&state={state}");
        let plain = nonce.replace(HOST_NONCE, NONCE);
        let got = s.get(host, &path, Some(&plain)).await;
        assert_eq!(got.status, 400, "{host}: the nonce of another name");
        let got = s.get(host, &path, Some(&nonce)).await;
        assert_eq!(got.status, 303, "{host}");
        let mine = got.cookie(HOST_COOKIE);
        let both = format!("{tossed}; {mine}");
        assert_eq!(s.get(host, "/", Some(&both)).await.body, "jules");
        // Of two with the prefix neither counts, whichever comes first.
        for two in [format!("{other}; {mine}"), format!("{mine}; {other}")] {
            let got = s.get(host, "/usage.json", Some(&two)).await;
            assert_eq!(got.status, 401, "{host}");
        }
        let got = s.get(host, "/usage.json", Some(&tossed)).await;
        assert_eq!(got.status, 401, "{host}");
        let origin = s.origin(host);
        let with = [("cookie", both.as_str()), ("origin", origin.as_str())];
        let got = s.on(host, "POST", "/auth/signout", &with).await;
        let gone = format!("{HOST_COOKIE}=; Path=/;");
        assert!(got.set()[0].starts_with(&gone), "{:?}", got.set());
        let got = s.get(host, "/usage.json", Some(&mine)).await;
        assert_eq!(got.status, 401, "{host}");
    }
}
