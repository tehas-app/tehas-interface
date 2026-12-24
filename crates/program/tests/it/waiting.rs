//! The routes of the people's sites that nothing answers yet, all of them, and
//! what the landing site answers of its two ways in
//! (tehas-app/tehas-interface#108).

use serde_json::json;
use tehas_interface_fake_industry::Answer;
use tehas_interface_pages::routes::{Site, core_routes};
use tehas_interface_routes::Methods;

use super::hold_problem;
use super::reader::hold_sign_in;
use super::sessions::{Got, ask};
use super::through_industry::{CHAT, HOST, LANDING, Run, handle, signed_out};

/// The routes that answer the 501 of a page that waits, for each family of pages.
/// Whoever serves one takes it out, and the lists end empty.
const WAITING: [&[(&str, &str)]; 4] = [PLANS, TICKETS, CHAT_READS, CHAT_PRESSES];

/// The milestones and the releases.
const PLANS: &[(&str, &str)] = &[];

/// The ticket pages.
const TICKETS: &[(&str, &str)] = &[];

/// What the chat's page reads, and the page.
const CHAT_READS: &[(&str, &str)] = &[
    (CHAT, "GET /"),
    (CHAT, "GET /chat"),
    (CHAT, "GET /chat/{factory}"),
    (CHAT, "GET /api/factories"),
    (CHAT, "GET /api/{factory}/lines"),
    (CHAT, "GET /api/{factory}/events"),
    (CHAT, "GET /api/{factory}/queue"),
    (CHAT, "GET /api/{factory}/waits"),
];

/// What is pressed in the chat.
const CHAT_PRESSES: &[(&str, &str)] = &[
    (CHAT, "POST /api/{factory}/queue"),
    (CHAT, "POST /api/{factory}/waits"),
    (CHAT, "POST /api/{factory}/say"),
    (CHAT, "POST /api/{factory}/control"),
];

/// The program with the factory acme, which everybody may read, and the
/// cookie of a person signed in on each site.
async fn signed_in() -> (Run, [(&'static str, String); 3]) {
    let run = Run::with(&["acme"]).await;
    let known = json!({
        "factories": ["acme"], "repos": {"acme": "example/acme"}, "endpoints": [],
    });
    run.fake().record("GET", "/v1/known", Answer::json(&known));
    let live = Answer::bytes(200, "text/event-stream", "event: second\ndata: {}\n\n");
    run.fake().record("GET", "/v1/live", live);
    run.signs_in("person-1", &handle('a'));
    let landing = run.sign_in(LANDING).await;
    let chat = run.session_on(CHAT, &landing).await;
    let host = run.session_on(HOST, &landing).await;
    (run, [(LANDING, landing), (CHAT, chat), (HOST, host)])
}

fn at(path: &str) -> String {
    let path = path.replace("{factory}", "acme").replace("{n}", "7");
    let path = path.replace("{part}", "green").replace("{view}", "main");
    path.replace("{id}", "1")
}

fn waits(got: &Got) -> bool {
    if got.status != 501 {
        return false;
    }
    let title = "the site's pages are not served yet";
    hold_problem(&got.line(), 501, "not-implemented", title);
    true
}

/// Every route of the table is asked by a person who is signed in. One that is
/// missing in the list fails, and so does one that is served by now.
#[tokio::test]
async fn the_routes_that_wait_are_these_and_no_other() {
    let (run, cookies) = signed_in().await;
    let sites = Site::ALL.into_iter().zip(&cookies);
    let mut all: Vec<_> = sites
        .flat_map(|(site, on)| core_routes(site).into_iter().map(move |route| (on, route)))
        .collect();
    // A sign-out ends the sessions the others ask with.
    all.sort_by_key(|(_, r)| r.registration.prefix.as_str() == "/auth/signout");
    let mut waiting = Vec::new();
    for ((host, cookie), route) in all {
        let is = &route.registration;
        let methods: Vec<&str> = match &is.methods {
            Methods::Any => vec!["GET", "HEAD", "POST"],
            Methods::Only(these) => these.iter().map(|m| m.name()).collect(),
        };
        for method in methods {
            let origin = format!("http://{host}");
            let with = [("cookie", cookie.as_str()), ("origin", &origin)];
            let path = is.prefix.as_str();
            let got = ask(run.port, host, method, &at(path), &with).await;
            assert_ne!(got.status, 401, "{host} {method} {path}");
            if waits(&got) {
                waiting.push((*host, format!("{method} {path}")));
            }
        }
    }
    let listed = WAITING.concat().into_iter();
    let mut listed: Vec<_> = listed
        .map(|(host, asked)| (host, asked.to_owned()))
        .collect();
    listed.sort();
    waiting.sort();
    assert_eq!(waiting, listed);
    run.stop().await;
}

/// What no route takes is nothing, on every site: it does not wait. That is told
/// to who is signed in; a visitor is asked to sign in there, as on a page.
#[tokio::test]
async fn what_is_no_route_is_not_found() {
    let (run, cookies) = signed_in().await;
    for (host, cookie) in &cookies {
        let with = [("cookie", cookie.as_str())];
        for (method, path) in [
            ("GET", "/none"),
            ("HEAD", "/ticket/7"),
            ("PUT", "/ticket/7"),
            ("GET", "/auth/none"),
            ("POST", "/auth"),
        ] {
            let got = ask(run.port, host, method, path, &with).await;
            assert_eq!(got.status, 404, "{host} {method} {path}");
            let text = if method == "HEAD" { "" } else { "Not found.\n" };
            assert_eq!(got.body, text, "{host} {method} {path}");
            let nobody = ask(run.port, host, method, path, &[]).await;
            if method == "HEAD" {
                assert_ne!(nobody.status, 404, "{host} {method} {path}");
            } else {
                hold_sign_in(&nobody, &format!("{host} {method} {path}"));
            }
        }
        for path in ["/api/none/none", "/api/acme/ticket/7/say", "/none.json"] {
            let got = ask(run.port, host, "POST", path, &with).await;
            assert_eq!(got.status, 404, "{host} {path}");
            assert_eq!(got.header("content-type"), Some("application/problem+json"));
            let nobody = ask(run.port, host, "POST", path, &[]).await;
            hold_sign_in(&nobody, &format!("{host} {path}"));
        }
    }
    run.stop().await;
}

/// What the program answers by itself has the headers of every other answer: it
/// is asked for anew each time, and taken for no other type.
#[tokio::test]
async fn the_program_s_own_answers_have_the_headers_of_the_rest() {
    let (run, _) = signed_in().await;
    for (host, path, status) in [
        (LANDING, "/health", 200),
        ("none-host.example", "/ticket/7", 404),
    ] {
        let got = run.get(host, path, None).await;
        assert_eq!(got.status, status, "{host}{path}");
        assert_eq!(got.header("cache-control"), Some("no-cache"), "{path}");
        let own = got.header("x-content-type-options");
        assert_eq!(own, Some("nosniff"), "{path}");
    }
    run.stop().await;
}

/// The sign-in's page marks Chat in its bar for the chat of a factory too.
#[tokio::test]
async fn the_sign_in_s_page_marks_the_chat_of_a_factory() {
    let (run, _) = signed_in().await;
    let marked = "aria-current=\"page\" href=\"/chat\"";
    for (path, is) in [("/chat", true), ("/chat/none", true), ("/room", false)] {
        let got = run.get(LANDING, path, None).await;
        assert_eq!(got.body.contains(marked), is, "{path}: {}", got.body);
    }
    run.stop().await;
}

/// The way to the chat keeps the path and the query. It leads to a route of the
/// chat's site that is served, or that is in the list.
#[tokio::test]
async fn the_landing_site_sends_the_chat_s_paths_to_the_chat() {
    let (run, [(_, landing), (_, chat), _]) = signed_in().await;
    for (path, route) in [
        ("/chat", "GET /chat"),
        ("/chat/acme", "GET /chat/{factory}"),
        (
            "/chat/acme?since=5&x=%2F%2Fnone.example",
            "GET /chat/{factory}",
        ),
    ] {
        let got = run.get(LANDING, path, Some(&landing)).await;
        assert_eq!((got.status, got.body.as_str()), (303, ""), "{path}");
        let to = got.header("location").expect("where to").to_owned();
        assert_eq!(to, format!("http://{CHAT}{path}"));
        assert_eq!(got.header("cache-control"), Some("no-cache"));
        let there = run.get(CHAT, path, Some(&chat)).await;
        assert_eq!(waits(&there), CHAT_READS.contains(&(CHAT, route)), "{path}");
    }
    // Nobody is sent on from what asks for a sign-in.
    let got = run.get(LANDING, "/chat", None).await;
    assert_eq!(got.header("location"), None);
    assert!(got.body.contains("href=\"/auth/signin?back="));
    run.stop().await;
}

/// A person who is signed in gets the sign-in's page under their own bar, which
/// leads on as on every page but has no annex's view.
#[tokio::test]
async fn the_sign_in_s_page_is_there_for_who_is_signed_in() {
    let (run, [(_, landing), ..]) = signed_in().await;
    let got = run.get(LANDING, "/signin", Some(&landing)).await;
    assert_eq!(got.status, 200, "{}", got.body);
    assert_eq!(got.header("content-type"), Some("text/html; charset=utf-8"));
    let policy = got.header("content-security-policy").expect("a policy");
    assert!(policy.contains("frame-ancestors 'none'"));
    assert!(!policy.contains("frame-src"));
    for has in [
        "href=\"/auth/signin\"",
        "person-1",
        "href=\"/factory/acme\"",
    ] {
        assert!(got.body.contains(has), "{has}: {}", got.body);
    }
    run.stop().await;
}

/// A person whom the provider no longer takes gets the sign-in there, and their
/// sessions end on every site.
#[tokio::test]
async fn the_sign_in_s_page_ends_a_sign_in_that_is_gone() {
    let (run, cookies) = signed_in().await;
    run.fake()
        .record("GET", "/v1/people/reads/acme", signed_out());
    let [(_, landing), ..] = &cookies;
    let got = run.get(LANDING, "/signin", Some(landing)).await;
    hold_sign_in(&got, "/signin");
    for (host, cookie) in &cookies {
        assert!(!run.is_in(host, cookie).await, "{host}");
    }
    run.stop().await;
}
