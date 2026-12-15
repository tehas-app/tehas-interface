//! The sign-in inside Obeya's frame, as industry's tests of its routes ask
//! it: the pop-up's page and the trade of its code.

use serde_json::{Value, json};
use tehas_interface_auth::{Seat, challenge};

use crate::{OBEYA, Provider, Rig, VERIFIER, code_in, frame_path, title};

fn rig() -> Rig {
    Rig::new("http", "example.org")
}

/// The code the frame page posts, as the person of `cookie`.
async fn code_for(r: &Rig, cookie: &str) -> String {
    let path = frame_path(OBEYA, &challenge(VERIFIER));
    let got = r.get("industry", &path, Some(cookie)).await;
    assert_eq!(got.status, 200, "{}", got.body);
    code_in(&got.body)
}

/// A frame session of the person of `cookie`, the way Obeya gets one.
async fn session(r: &Rig, cookie: &str) -> String {
    let code = code_for(r, cookie).await;
    let got = r
        .take(json!({"code": code, "verifier": VERIFIER}).to_string())
        .await;
    assert_eq!(got.status, 200, "{}", got.body);
    let v: Value = serde_json::from_str(&got.body).unwrap();
    v["session"].as_str().unwrap().to_owned()
}

fn who(r: &Rig, session: &str) -> Option<String> {
    let person = r.sign_in.auth().frame_person(Seat::Obeya, session, r.now());
    person.map(|p| p.login)
}

#[tokio::test]
async fn the_frame_page_posts_to_obeyas_origin_alone() {
    let r = rig();
    let cookie = r.landing("jules");
    let path = frame_path(OBEYA, &challenge(VERIFIER));
    let got = r.get("industry", &path, Some(&cookie)).await;
    assert_eq!(got.status, 200, "{}", got.body);
    let code = code_in(&got.body);
    assert!(
        got.body.contains(&format!(
            "window.opener.postMessage({{code:\"{code}\"}},\"{OBEYA}\")"
        )),
        "{}",
        got.body
    );
    assert_eq!(got.headers["cache-control"], "no-store");
    let policy = got.headers["content-security-policy"].to_str().unwrap();
    assert!(policy.contains("frame-ancestors 'none'"), "{policy}");
    assert!(!policy.contains("unsafe-inline"), "{policy}");
    for other in [
        "http://obeya.tehas/",
        "http://obeya.tehas:8080",
        "https://obeya.tehas",
        "http://evil.example",
    ] {
        let path = frame_path(other, &challenge(VERIFIER));
        let got = r.get("industry", &path, Some(&cookie)).await;
        assert_eq!(got.status, 400, "{other}: {}", got.body);
        assert!(!got.body.contains("postMessage"));
    }
}

#[tokio::test]
async fn a_code_is_taken_once_and_with_its_verifier() {
    let r = rig();
    let cookie = r.landing("jules");
    // A code is used once.
    let code = code_for(&r, &cookie).await;
    for want in [200, 401] {
        let body = json!({"code": code, "verifier": VERIFIER});
        assert_eq!(
            r.take(body.to_string()).await.status,
            want,
            "a code is used once"
        );
    }
    // A wrong verifier is refused.
    let code = code_for(&r, &cookie).await;
    let body = json!({"code": code, "verifier": "A".repeat(43)});
    let got = r.take(body.to_string()).await;
    assert_eq!(got.status, 401);
    assert!(!got.body.contains(&code), "{}", got.body);
}

#[tokio::test]
async fn a_take_reads_a_small_json_body_alone() {
    let r = rig();
    for (body, status, why) in [
        ("{", 400, "the body is not JSON"),
        (
            "{\"code\":\"x\"}",
            400,
            "the body needs a code and a verifier",
        ),
    ] {
        let got = r.take(body).await;
        assert_eq!((got.status, title(&got).as_str()), (status, why));
    }
    let got = r.take(" ".repeat((64 << 10) + 1)).await;
    assert_eq!(got.status, 413);
    assert_eq!(title(&got), "the request is too big");
}

#[tokio::test]
async fn signout_ends_that_session_alone() {
    let r = rig();
    let cookie = r.landing("jules");
    let (one, two) = (session(&r, &cookie).await, session(&r, &cookie).await);
    assert!(r.sign_in.auth().frame_end(Seat::Obeya, &one));
    assert_eq!(who(&r, &one), None);
    assert!(!r.sign_in.auth().frame_end(Seat::Obeya, &one));
    assert_eq!(who(&r, &two).as_deref(), Some("jules"));
}

#[tokio::test]
async fn a_landing_sign_out_ends_obeyas_sessions() {
    let r = rig();
    let cookie = r.landing("jules");
    let frame = session(&r, &cookie).await;
    let origin = r.origin("industry");
    let with = [("cookie", cookie.as_str()), ("origin", origin.as_str())];
    let got = r.on("industry", "POST", "/auth/signout", &with).await;
    assert_eq!(got.status, 303);
    assert_eq!(who(&r, &frame), None);
}

#[tokio::test]
async fn without_obeya_there_is_no_obeya_sign_in() {
    let r = Rig::with("http", "example.org", Provider::default(), None);
    // With no program to sign in, there is no frame page at all.
    let path = frame_path(OBEYA, &challenge(VERIFIER));
    let got = r.get("industry", &path, Some(&r.landing("jules"))).await;
    assert_eq!(got.status, 404, "{}", got.body);
}
