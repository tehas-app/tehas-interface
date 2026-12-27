//! The pop-up's page that signs a person in inside an annex's frame: who gets
//! a code, and where it is posted.

use std::sync::Arc;
use std::time::Duration;

use base64::Engine;
use sha2::{Digest, Sha256};
use tehas_interface_auth::{COOKIE, Framed, IDLE, Person, SESSION_MAX, Secret, cookie_names};
use tokio::sync::Semaphore;

use crate::{CHALLENGE, Got, HANDLE, MEMO, OBEYA, Provider, Rig, STRANGER, form, frame_path};

fn rig() -> Rig {
    Rig::new("http", "example.org")
}

/// The codes the provider was asked for.
fn asked(r: &Rig) -> Vec<[String; 3]> {
    r.provider.frames.lock().unwrap().clone()
}

/// Waits until the provider was asked, ten seconds at the most.
async fn asked_once(r: &Rig) {
    let asked = async {
        while asked(r).is_empty() {
            tokio::task::yield_now().await;
        }
    };
    let asked = tokio::time::timeout(Duration::from_secs(10), asked).await;
    asked.expect("the provider was never asked");
}

/// Holds `got` to the sign-in page whose way back is `path`, with no code.
fn hold_sign_in(got: &Got, path: &str) {
    assert_eq!(got.status, 200, "{}", got.body);
    let back = format!("href=\"/auth/signin?back={}\"", form(path));
    assert!(got.body.contains(&back), "{}", got.body);
    hold_no_code(got);
}

fn hold_no_code(got: &Got) {
    assert!(!got.body.contains("<script"), "{}", got.body);
    assert!(!got.body.contains("postMessage"), "{}", got.body);
    let policy = got.headers.get("content-security-policy");
    let policy = policy.map_or("frame-ancestors 'none'", |p| p.to_str().unwrap());
    assert!(policy.contains("frame-ancestors 'none'"), "{policy}");
}

/// The page is read whole: its one script posts the code to the origin it was
/// asked for, and names no other. Nobody may frame it, and nothing keeps it.
#[tokio::test]
async fn the_code_is_posted_to_the_asked_origin_alone() {
    let r = rig();
    let cookie = r.landing("jules");
    for (n, origin) in [(1, OBEYA), (2, MEMO)] {
        let path = frame_path(origin, CHALLENGE);
        let got = r.get("industry", &path, Some(&cookie)).await;
        assert_eq!(got.status, 200, "{}", got.body);
        let script = format!(
            "if(window.opener)window.opener.postMessage({{code:\"{n:064x}\"}},\"{origin}\");window.close();"
        );
        let page = format!(
            "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
             <title>Signing in · tehas industry</title>\n</head>\n<body>\n\
             <p>Signed in. This window closes by itself.</p>\n<script>{script}</script>\n</body>\n</html>\n"
        );
        assert_eq!(got.body, page);
        let hash = base64::engine::general_purpose::STANDARD.encode(Sha256::digest(&script));
        assert_eq!(
            got.headers["content-security-policy"].to_str().unwrap(),
            format!(
                "default-src 'self'; script-src 'sha256-{hash}'; style-src 'self'; \
                 img-src 'self'; font-src 'self'; connect-src 'self'; object-src 'none'; \
                 base-uri 'none'; form-action 'self'; frame-ancestors 'none'"
            )
        );
        assert_eq!(got.headers["cache-control"], "private, no-store");
        assert!(got.set().is_empty());
        let last = asked(&r).pop().unwrap();
        assert_eq!(last, [HANDLE, origin, CHALLENGE]);
    }
}

/// Whose origin it is, is not asked before the sign-in: a stranger's gets the
/// same page as an annex's, and the refusal after it.
#[tokio::test]
async fn a_stranger_s_origin_gets_a_sign_in_and_then_a_refusal() {
    let r = rig();
    let cookie = r.landing("jules");
    for other in [
        "http://elsewhere.example",
        "http://obeya.tehas:8080",
        "https://obeya.tehas",
        "http://obeya.tehas.elsewhere.example",
        "https://memo.example.org",
    ] {
        let path = frame_path(other, CHALLENGE);
        let before = asked(&r).len();
        hold_sign_in(&r.get("industry", &path, None).await, &path);
        assert_eq!(asked(&r).len(), before, "{other}: nobody is signed in");
        let html = [("cookie", cookie.as_str()), ("accept", "text/html")];
        for with in [&html[..1], &html[..]] {
            let got = r.on("industry", "GET", &path, with).await;
            assert_eq!(got.status, 400, "{other}");
            hold_no_code(&got);
        }
        let got = r.on("industry", "GET", &path, &html).await;
        let why = STRANGER.replace('\'', "&#39;");
        assert!(got.body.contains(&why), "{}", got.body);
        assert_eq!(got.headers["cache-control"], "private, no-store");
        // Another try is for the same two values.
        let again = format!("href=\"{}\"", path.replace('&', "&amp;"));
        assert!(got.body.contains(&again), "{}", got.body);
    }
}

/// From the page nobody is signed in on, through the provider, to the code.
#[tokio::test]
async fn the_way_back_leads_to_the_same_two_values() {
    let r = rig();
    let path = frame_path(MEMO, CHALLENGE);
    let page = r.get("industry", &path, None).await;
    hold_sign_in(&page, &path);
    let button = format!("/auth/signin?back={}", form(&path));
    let got = r.get("industry", &button, None).await;
    let state = crate::state_in(got.location());
    let nonce = got.cookie(tehas_interface_auth::NONCE);
    let callback = format!("/auth/callback?code=good&state={state}");
    let got = r.get("industry", &callback, Some(&nonce)).await;
    assert_eq!(got.location(), format!("{}{path}", r.origin("industry")));
    let got = r
        .get("industry", &got.path(), Some(&got.cookie(COOKIE)))
        .await;
    assert!(
        got.body.contains(&format!("}},\"{MEMO}\")")),
        "{}",
        got.body
    );
    assert_eq!(asked(&r), [[HANDLE, MEMO, CHALLENGE].map(str::to_owned)]);
}

/// The longest origin there is still fits the way back.
#[tokio::test]
async fn the_longest_origin_fits_the_way_back() {
    let r = rig();
    let label = "a".repeat(63);
    let host = [label.as_str(), &label, &label, &label[..61]].join(".");
    assert_eq!(host.len(), 253);
    let path = frame_path(&format!("https://{host}:65535"), CHALLENGE);
    assert_eq!(tehas_interface_auth::back_of(Some(&path)), path);
    hold_sign_in(&r.get("industry", &path, None).await, &path);
}

/// What has not the shape is refused before anything else, signed in or not:
/// an origin and a challenge, each whole and each once.
#[tokio::test]
async fn an_odd_origin_or_challenge_is_refused_before_anybody_is_asked() {
    let r = rig();
    let cookie = r.landing("jules");
    let (o, c) = (form(OBEYA), CHALLENGE);
    let mut odd = vec![
        String::new(),
        format!("challenge={c}"),
        format!("origin={o}"),
        format!("origin={o}&challenge="),
        format!("origin={o}&challenge={}", &c[1..]),
        format!("origin={o}&challenge={c}A"),
        format!("origin={o}&challenge={}%22", &c[1..]),
        format!("origin={o}&origin={o}&challenge={c}"),
        format!("origin={o}&origin={}&challenge={c}", form(MEMO)),
        format!("origin={o}&challenge={c}&origin"),
        format!("origin={o}&challenge={c}&challenge={c}"),
        format!("origin={o}&challenge={c}&challenge={}", "a".repeat(43)),
        format!("origin={o}%zz&challenge={c}"),
    ];
    for origin in [
        "",
        "*",
        "null",
        "http://",
        "obeya.tehas",
        "//obeya.tehas",
        "ftp://obeya.tehas",
        "javascript:alert(1)",
        "http://obeya.tehas/",
        "http://obeya.tehas/x",
        "http://obeya.tehas?x",
        "http://obeya.tehas#x",
        "http://person-1@obeya.tehas",
        "http://Obeya.tehas",
        "http://obeya.tehas http://elsewhere.example",
        "http://obeya.tehas\");alert(1);(\"",
        "http://obeya.tehas</script>",
        "http://obeya.tehas\n",
        "http://obeya.tehas:0",
        "http://obeya.tehas:65536",
    ] {
        odd.push(format!("origin={}&challenge={c}", form(origin)));
    }
    for query in odd {
        for who in [None, Some(cookie.as_str())] {
            let got = r
                .get("industry", &format!("/auth/frame?{query}"), who)
                .await;
            assert_eq!(got.status, 400, "{query}");
            let title = crate::title(&got);
            assert!(title.ends_with("is not one"), "{query}: {title}");
            hold_no_code(&got);
        }
    }
    assert!(asked(&r).is_empty());
}

/// `signed-out` ends the login, and the person meets the sign-in.
#[tokio::test]
async fn a_signed_out_person_signs_in_again() {
    let provider = Provider {
        gone: true,
        annexes: vec![OBEYA],
        ..Provider::default()
    };
    let r = Rig::with("http", "example.org", provider);
    let (one, two) = (r.landing("jules"), r.landing("jules"));
    let path = frame_path(OBEYA, CHALLENGE);
    hold_sign_in(&r.get("industry", &path, Some(&two)).await, &path);
    for cookie in [one, two] {
        hold_sign_in(&r.get("industry", &path, Some(&cookie)).await, &path);
    }
    assert_eq!(asked(&r).len(), 1);
}

/// A session that ends while industry makes the code gets none.
#[tokio::test]
async fn a_code_of_a_session_that_has_ended_is_not_handed_over() {
    let held = Arc::new(Semaphore::new(0));
    let provider = Provider {
        held: Some(Arc::clone(&held)),
        annexes: vec![OBEYA],
        ..Provider::default()
    };
    let r = Rig::with("http", "example.org", provider);
    let cookie = r.landing("jules");
    let path = frame_path(OBEYA, CHALLENGE);
    let out = async {
        asked_once(&r).await;
        r.sign_in.auth().sign_out(Some(&cookie));
        held.add_permits(1);
    };
    let (got, ()) = tokio::join!(r.get("industry", &path, Some(&cookie)), out);
    hold_sign_in(&got, &path);
}

/// The session's time runs out while industry makes the code: twelve hours with
/// no request, a day after the sign-in, or the end at the provider.
#[tokio::test]
async fn a_code_of_a_session_whose_time_ran_out_is_not_handed_over() {
    for (ends_in, used, during) in [
        (None, 0, IDLE + 1),
        (None, SESSION_MAX - 60, 61),
        (Some(40), 0, 40),
    ] {
        for (short, handed) in [(1, true), (0, false)] {
            let held = Arc::new(Semaphore::new(0));
            let provider = Provider {
                held: Some(Arc::clone(&held)),
                annexes: vec![OBEYA],
                ..Provider::default()
            };
            let r = Rig::with("http", "example.org", provider);
            let ends_at = ends_in.map(|s| r.now() + s);
            let person = Person::new("jules".into(), Secret::new(HANDLE), ends_at);
            let id = r.sign_in.auth().session_for(person, r.now()).unwrap();
            let cookie = format!("{}={id}", cookie_names(&r.origin("industry")).0);
            let start = r.now();
            while r.now() < start + used {
                r.pass_time((start + used - r.now()).min(IDLE / 2));
                r.get("industry", "/x", Some(&cookie)).await;
            }
            let path = frame_path(OBEYA, CHALLENGE);
            let wait = async {
                asked_once(&r).await;
                r.pass_time(during - short);
                held.add_permits(1);
            };
            let (got, ()) = tokio::join!(r.get("industry", &path, Some(&cookie)), wait);
            if handed {
                assert!(got.body.contains("postMessage"), "{during}: {}", got.body);
            } else {
                hold_sign_in(&got, &path);
                assert_eq!(r.told().await, [HANDLE], "{during}");
            }
        }
    }
}

/// Only a `GET` on the landing site asks for a code.
#[tokio::test]
async fn another_method_or_site_asks_for_no_code() {
    let r = rig();
    let cookie = r.landing("jules");
    let path = frame_path(OBEYA, CHALLENGE);
    for method in ["HEAD", "POST", "PUT", "DELETE", "OPTIONS"] {
        let with = [("cookie", cookie.as_str())];
        let got = r.on("industry", method, &path, &with).await;
        assert_eq!(got.status, 404, "{method}");
    }
    // A session of the site itself leads to nothing either.
    for host in ["chat", "acme-web-host", "acme-web", "obeya-view"] {
        let got = r.get(host, &path, Some(&cookie)).await;
        assert_eq!(got.status, 404, "{host}");
    }
    assert!(asked(&r).is_empty());
}

#[test]
fn an_answer_s_debug_holds_no_code() {
    let printed = format!("{:?}", Framed::Code(Secret::new("hush-1")));
    assert!(!printed.contains("hush"), "{printed}");
}
