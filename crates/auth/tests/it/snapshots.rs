//! tehas-industry's route snapshots of the sign-in: its `/auth` cases and the
//! gate's own answers, asked of the copy.

use serde_json::Value;
use tehas_interface_auth::{COOKIE, IDLE, NONCE, SESSION_MAX};

use crate::{CHALLENGE, Got, OBEYA, Rig, frame_path, state_in};

const HOST_SITE: &str = "acme-web-host";

/// The fake provider's link, and the one the snapshots were recorded with.
const LINK: [&str; 2] = [
    "https://provider.example/sign-in?back=",
    "https://github.com/login/oauth/authorize?allow_signup=false&client_id=client-id&redirect_uri=",
];
const MORE: [&str; 2] = ["&more=1", ""];

/// An answer as the snapshot keeps it.
#[derive(Debug, PartialEq)]
struct Kept {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

fn recorded(name: &str) -> Kept {
    let text = include_str!("../../../pages/tests/fixtures/route-snapshots.json");
    let records: Vec<Value> = serde_json::from_str(text).expect("the route snapshot fixture");
    let one = records.iter().find(|r| r["name"] == name);
    let one = one.unwrap_or_else(|| panic!("no recorded answer for the case {name}"));
    let mut headers: Vec<(String, String)> =
        serde_json::from_value(one["headers"].clone()).expect("headers");
    // Industry's session cookie lives for the idle time, and ours as long as
    // the session can.
    for (_, value) in &mut headers {
        *value = value.replace(
            &format!("Max-Age={IDLE}"),
            &format!("Max-Age={SESSION_MAX}"),
        );
    }
    Kept {
        status: one["status"].as_u64().expect("a status") as u16,
        headers,
        body: one["body"].as_str().expect("a body").to_owned(),
    }
}

/// `record` as an answer of a route of the sign-in or of the hand-off has it, which
/// nobody keeps. Industry keeps nothing of a person who is signed in.
fn kept_by_nobody(mut record: Kept) -> Kept {
    for (name, value) in &mut record.headers {
        if name == "cache-control" {
            "private, no-store".clone_into(value);
        }
    }
    record.headers.retain(|(name, _)| name != "etag");
    record
}

/// Whether a route of the sign-in answers `method` and `path`, and not the gate or
/// what is past it.
fn is_a_route(method: &str, path: &str) -> bool {
    let path = path.split('?').next().unwrap();
    let gets = ["take", "pass", "frame", "signin", "callback"].map(|r| format!("/auth/{r}"));
    method == "GET" && gets.iter().any(|r| r == path)
}

/// `v` with the one-use value after `mark` left out.
fn masked(v: &str, mark: &str, by: &str) -> String {
    let Some((head, rest)) = v.split_once(mark) else {
        return v.to_owned();
    };
    let end = rest.find(['&', '\'']).unwrap_or(rest.len());
    format!("{head}{mark}{by}{}", &rest[end..])
}

/// As industry's `read_answer` keeps one.
fn kept(got: &Got) -> Kept {
    let mut headers = Vec::new();
    for name in [
        "content-type",
        "cache-control",
        "location",
        "x-content-type-options",
        "content-security-policy",
        "vary",
        "content-encoding",
    ] {
        if let Some(v) = got.headers.get(name) {
            let v = v.to_str().unwrap();
            let v = match name {
                "location" => masked(&masked(v, "state=", "<state>"), "code=", "<id>")
                    .replace(LINK[0], LINK[1])
                    .replace(MORE[0], MORE[1]),
                "content-security-policy" => masked(v, "'sha256-", "<set>"),
                _ => v.to_owned(),
            };
            headers.push((name.to_owned(), v));
        }
    }
    for c in got.set() {
        let (name, rest) = c.split_once('=').unwrap();
        let at = rest.find(';').unwrap();
        let shown = format!("{name}=<value>{}", &rest[at..]);
        headers.push(("set-cookie".to_owned(), shown));
    }
    if got.headers.contains_key("etag") {
        headers.push(("etag".to_owned(), "<set>".to_owned()));
    }
    let text = &got.body;
    let body = match got.headers["content-type"].to_str().unwrap() {
        "text/html; charset=utf-8" => {
            let title = text
                .split_once("<title>")
                .and_then(|(_, r)| r.split_once("</title>"))
                .map_or("<no title>", |(t, _)| t);
            // The foot names the release, so the length is taken with it at
            // one stand-in, as the record was.
            let foot = format!("tehas industry v{}", crate::VERSION);
            let text = text.replace(&foot, "tehas industry v<version>");
            format!("<html title={title} len={}>", text.len())
        }
        _ => text.clone(),
    };
    Kept {
        status: got.status,
        headers,
        body,
    }
}

/// One hand-off: the asking site's nonce cookie and the code.
async fn hand_off(r: &Rig, host: &str, path: &str) -> (String, String) {
    let asked = r.get(host, path, None).await;
    let landing = r.landing("snap-person");
    let passed = r.get("industry", &asked.path(), Some(&landing)).await;
    let code = passed.location().split("code=").nth(1).expect("a code");
    (asked.cookie(NONCE), code.to_owned())
}

#[tokio::test]
async fn every_route_of_the_sign_in_answers_as_recorded() {
    let r = Rig::new("http", "example.org");
    let landing = r.landing("snap-person");
    let frame = frame_path(OBEYA, CHALLENGE);
    let elsewhere = frame_path("http://elsewhere.example", CHALLENGE);
    let bad_challenge = frame_path(OBEYA, "zz");

    let (chat_nonce, chat_code) = hand_off(&r, "chat", "/nonsense").await;
    let (host_nonce, host_code) = hand_off(&r, HOST_SITE, "/ticket/42").await;
    let (nonce, code) = hand_off(&r, HOST_SITE, "/ticket/42").await;
    let take = format!("/auth/take?code={code}");
    let host = r.get(HOST_SITE, &take, Some(&nonce)).await.cookie(COOKIE);
    let pending = async || state_in(r.get(HOST_SITE, "/ticket/42", None).await.location());
    let (state, state_out) = (pending().await, pending().await);
    let pass = format!("/auth/pass?state={state}");
    let pass_out = format!("/auth/pass?state={state_out}");
    let chat_take = format!("/auth/take?code={chat_code}");
    let host_take = format!("/auth/take?code={host_code}");

    let none = None;
    let signed = Some(landing.as_str());
    let hosted = Some(host.as_str());
    let cases: Vec<(&str, &str, &str, &str, Option<&str>)> = vec![
        ("auth frame", "GET", "industry", &frame, signed),
        ("chat signin", "GET", "chat", "/auth/signin", none),
        ("landing signin", "GET", "industry", "/auth/signin", none),
        (
            "chat take bad code",
            "GET",
            "chat",
            "/auth/take?code=bad",
            none,
        ),
        ("chat take", "GET", "chat", &chat_take, Some(&chat_nonce)),
        ("landing pass", "GET", "industry", &pass, signed),
        (
            "landing pass signed out",
            "GET",
            "industry",
            &pass_out,
            none,
        ),
        (
            "landing pass bad state",
            "GET",
            "industry",
            "/auth/pass?state=zz",
            signed,
        ),
        (
            "landing callback bad",
            "GET",
            "industry",
            "/auth/callback?code=bad&state=bad",
            none,
        ),
        (
            "auth frame bad origin",
            "GET",
            "industry",
            &elsewhere,
            signed,
        ),
        (
            "auth frame bad challenge",
            "GET",
            "industry",
            &bad_challenge,
            signed,
        ),
        ("auth frame no session", "GET", "industry", &frame, none),
        (
            "landing take",
            "GET",
            "industry",
            "/auth/take?code=bad",
            none,
        ),
        (
            "landing take signed in",
            "GET",
            "industry",
            "/auth/take?code=bad",
            signed,
        ),
        ("chat frame", "GET", "chat", &frame, signed),
        ("chat pass", "GET", "chat", "/auth/pass?state=zz", none),
        ("chat take post", "POST", "chat", "/auth/take", none),
        (
            "landing signin post",
            "POST",
            "industry",
            "/auth/signin",
            none,
        ),
        ("landing take head", "HEAD", "industry", "/auth/take", none),
        ("chat take head", "HEAD", "chat", "/auth/take", none),
        ("host take head", "HEAD", HOST_SITE, "/auth/take", none),
        (
            "landing frame head",
            "HEAD",
            "industry",
            "/auth/frame",
            none,
        ),
        ("chat pass head", "HEAD", "chat", "/auth/pass", none),
        (
            "landing signin head",
            "HEAD",
            "industry",
            "/auth/signin",
            none,
        ),
        (
            "landing callback head",
            "HEAD",
            "industry",
            "/auth/callback",
            none,
        ),
        ("landing auth slash", "GET", "industry", "/auth/", none),
        ("chat auth slash", "GET", "chat", "/auth/", none),
        ("host auth slash", "GET", HOST_SITE, "/auth/", none),
        ("landing auth root", "GET", "industry", "/auth", none),
        (
            "landing signin get",
            "GET",
            "industry",
            "/auth/signin",
            none,
        ),
        ("host gate ask", "GET", HOST_SITE, "/ticket/42", none),
        (
            "host auth take bad",
            "GET",
            HOST_SITE,
            "/auth/take?code=bad",
            none,
        ),
        ("host take", "GET", HOST_SITE, &host_take, Some(&host_nonce)),
        ("host pass", "GET", HOST_SITE, "/auth/pass?state=zz", hosted),
        // The gate itself, on the landing site.
        (
            "factory page gate",
            "GET",
            "industry",
            "/factory/acme-web",
            none,
        ),
        (
            "factory usage.json gate",
            "GET",
            "industry",
            "/factory/acme-web/usage.json",
            none,
        ),
        (
            "landing usage.json gate",
            "GET",
            "industry",
            "/usage.json",
            none,
        ),
        ("landing live gate", "GET", "industry", "/live", none),
    ];
    for (name, method, host, path, cookie) in cases {
        let with = cookie.map(|c| ("cookie", c));
        let mut got = r.on(host, method, path, with.as_slice()).await;
        if method == "HEAD" {
            // The server under the router leaves the body out.
            got.body.clear();
        }
        let mut record = recorded(name);
        if is_a_route(method, path) || !got.location().is_empty() {
            record = kept_by_nobody(record);
        }
        assert_eq!(kept(&got), record, "the case {name}");
    }

    // The sign-outs, each of a session no earlier case ended.
    let (one, two) = (r.landing("gone"), r.landing("gone-2"));
    for (name, host, from, cookie) in [
        ("chat signout", "chat", "http://chat.example.org", Some(one)),
        (
            "landing signout",
            "industry",
            "http://industry.example.org",
            Some(two),
        ),
        (
            "host signout foreign origin",
            HOST_SITE,
            "http://elsewhere.example",
            None,
        ),
        (
            "host signout",
            HOST_SITE,
            "http://acme-web-host.example.org",
            Some(host),
        ),
    ] {
        let mut with = vec![("origin", from)];
        with.extend(cookie.as_deref().map(|c| ("cookie", c)));
        let got = r.on(host, "POST", "/auth/signout", &with).await;
        let record = kept_by_nobody(recorded(name));
        assert_eq!(kept(&got), record, "the case {name}");
    }
}

/// A route asked by a method that it has not says which it has, whatever the tail
/// answers beside that. `HEAD` of a route that is got is the tail's by name.
#[tokio::test]
async fn a_route_says_which_methods_it_has() {
    let r = Rig::new("https", "example.org");
    for path in ["take", "signout", "frame", "pass", "signin", "callback"] {
        let has = if path == "signout" {
            "POST"
        } else {
            "GET,HEAD"
        };
        for method in ["GET", "HEAD", "POST", "PUT", "DELETE", "OPTIONS"] {
            if has.contains(method) && method != "HEAD" {
                continue;
            }
            let got = r
                .on("industry", method, &format!("/auth/{path}"), &[])
                .await;
            let told = (method != "HEAD" || path == "signout").then_some(has);
            let allow = got.headers.get("allow").map(|v| v.to_str().unwrap());
            assert_eq!(allow, told, "{method} /auth/{path}");
        }
    }
}
