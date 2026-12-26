//! Nobody keeps an answer of the sign-in or of the hand-off, a browser neither:
//! each has a code, a state, a nonce or a session in it, or answers an address
//! that has one.

use crate::{CHALLENGE, Got, HANDLE, OBEYA, Provider, REFUSED, Rig, frame_path, state_in};

const HOST_SITE: &str = "acme-web-host";
const HTML: (&str, &str) = ("accept", "text/html");
const ELSEWHERE: (&str, &str) = ("sec-fetch-site", "cross-site");

/// The answers that somebody may keep.
#[derive(Default)]
struct Walk {
    wrong: Vec<String>,
}

impl Walk {
    /// Asks `path` with `with`, and wants `status`.
    async fn ask(
        &mut self,
        r: &Rig,
        (host, method, path): (&str, &str, &str),
        with: &[(&str, &str)],
        status: u16,
    ) -> Got {
        let got = r.on(host, method, path, with).await;
        assert_eq!(got.status, status, "{host} {method} {path}: {}", got.body);
        let said: Vec<_> = got.headers.get_all("cache-control").iter().collect();
        if said != ["private, no-store"] || got.headers.contains_key("etag") {
            let headers = &got.headers;
            self.wrong
                .push(format!("{host} {method} {path}: {status} {headers:?}"));
        }
        got
    }
}

#[tokio::test]
async fn nobody_keeps_an_answer_of_the_sign_in_or_of_the_hand_off() {
    let r = Rig::new("https", "example.org");
    let mut walk = Walk::default();

    // The provider's sign-in, begun and come back from, on the two sites that have
    // it. A second way back with the same state finds it used up.
    for site in ["industry", "chat"] {
        let start = (site, "GET", "/auth/signin?back=%2Froom");
        walk.ask(&r, start, &[ELSEWHERE], 200).await;
        let mut last = String::new();
        for (code, status) in [("good", 303), ("bad", 400)] {
            let begun = walk.ask(&r, start, &[], 303).await;
            let (state, set) = (state_in(begun.location()), begun.set());
            let nonce = set[0].split(';').next().unwrap().to_owned();
            last = format!("/auth/callback?code={code}&state={state}");
            let with = [HTML, ("cookie", nonce.as_str())];
            let got = walk.ask(&r, (site, "GET", &last), &with, status).await;
            assert_eq!(got.body.contains(REFUSED), status == 400, "{}", got.body);
        }
        for with in [&[HTML][..], &[]] {
            walk.ask(&r, (site, "GET", &last), with, 400).await;
        }
    }

    // The hand-off to the two sites that take one, from the gate on.
    for site in ["chat", HOST_SITE] {
        // The sign-out at the end ends it on every site.
        let landing = r.landing("jules");
        let signed = ("cookie", landing.as_str());
        let page = "/ticket/42";
        let asked = walk.ask(&r, (site, "GET", page), &[], 303).await;
        let nonce = asked.set()[0].split(';').next().unwrap().to_owned();
        let pass = asked.path();
        walk.ask(&r, ("industry", "GET", &pass), &[], 200).await;
        let passed = walk
            .ask(&r, ("industry", "GET", &pass), &[signed], 303)
            .await;
        for with in [&[HTML, signed][..], &[signed]] {
            walk.ask(&r, ("industry", "GET", &pass), with, 400).await;
        }
        let take = passed.path();
        let with = [HTML, ("cookie", nonce.as_str())];
        let taken = walk.ask(&r, (site, "GET", &take), &with, 303).await;
        for with in [&with[..], &with[1..]] {
            walk.ask(&r, (site, "GET", &take), with, 400).await;
        }
        let session = taken.set()[0].split(';').next().unwrap().to_owned();
        let own = r.origin(site);
        let out = [("cookie", session.as_str()), ("origin", own.as_str())];
        let path = (site, "POST", "/auth/signout");
        walk.ask(&r, path, &out[..1], 403).await;
        walk.ask(&r, path, &out, 303).await;
    }

    // An annex's code: given, refused, and asked for by nobody who is signed in.
    let landing = r.landing("jules");
    let signed = ("cookie", landing.as_str());
    let frame = frame_path(OBEYA, CHALLENGE);
    let given = walk
        .ask(&r, ("industry", "GET", &frame), &[signed], 200)
        .await;
    assert!(given.body.contains(&format!("{:064x}", 1)));
    walk.ask(&r, ("industry", "GET", &frame), &[], 200).await;
    let odd = frame_path("https://elsewhere.example", CHALLENGE);
    for with in [&[HTML, signed][..], &[signed]] {
        walk.ask(&r, ("industry", "GET", &odd), with, 400).await;
    }

    // A provider that cannot begin.
    let closed = Provider {
        closed: Some("the provider is closed"),
        ..Provider::default()
    };
    let closed = Rig::with("https", "example.org", closed);
    for with in [&[HTML][..], &[]] {
        let start = ("industry", "GET", "/auth/signin");
        walk.ask(&closed, start, with, 503).await;
    }

    assert!(
        walk.wrong.is_empty(),
        "to say private, no-store, once, and to have no tag: {:#?}",
        walk.wrong
    );
}

/// The answers under `/auth` that are none of its routes' may be kept by whoever
/// asked. So they have nothing of the address in them but its path.
#[tokio::test]
async fn an_answer_that_is_kept_has_no_code_and_no_state() {
    let r = Rig::new("https", "example.org");
    let landing = r.landing_as("jules", HANDLE);
    let secret = "abcdef0123456789";
    let query = format!("?code={secret}&state={secret}&nonce={secret}");
    for site in ["industry", "chat", HOST_SITE] {
        for (method, path) in [
            ("GET", "/auth"),
            ("GET", "/auth/"),
            ("GET", "/auth/other"),
            ("HEAD", "/auth/pass"),
            ("HEAD", "/auth/take"),
            ("POST", "/auth/callback"),
            ("GET", "/auth/signout"),
        ] {
            for cookie in [None, Some(("cookie", landing.as_str()))] {
                let asked = format!("{path}{query}");
                let got = r.on(site, method, &asked, cookie.as_slice()).await;
                let all = format!("{:?}{}", got.headers, got.body);
                assert!(!all.contains(secret), "{site} {method} {path}: {all}");
                let hands_off = !got.location().is_empty();
                let nobodys = got.headers["cache-control"] == "private, no-store";
                assert_eq!(nobodys, hands_off, "{site} {method} {path}: {all}");
            }
        }
    }
}
