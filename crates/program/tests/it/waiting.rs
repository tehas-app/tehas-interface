//! That every route of the people's sites is answered, and what the landing site
//! answers of its two ways in (tehas-app/tehas-interface#108).

use serde_json::json;
use tehas_interface_fake_industry::Answer;
use tehas_interface_pages::routes::{Handler, Site, core_routes};
use tehas_interface_routes::Methods;

use super::hold_problem;
use super::plans::OF_ONE;
use super::reader::hold_sign_in;
use super::sessions::{Got, ask};
use super::through_industry::{CHAT, HOST, LANDING, Run, handle, signed_out};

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

pub(super) fn at(path: &str) -> String {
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

/// No route of the pages' table answers that its page is not served yet, nor any
/// other 501. The table itself is gone through, on every site and by each method,
/// so a route that it gains is asked here too, by a person who is signed in. And
/// every answer for them says that nothing is to keep it.
///
/// One start may still say so of a site's paths: the one that has no people's
/// sessions, where nobody can sign in (the tests of `startup`). No route of a
/// program that runs with them may.
#[tokio::test]
async fn no_route_of_the_table_waits_for_its_page() {
    let (run, cookies) = signed_in().await;
    let sites = Site::ALL.into_iter().zip(&cookies);
    let mut all: Vec<_> = sites
        .flat_map(|(site, on)| core_routes(site).into_iter().map(move |route| (on, route)))
        .collect();
    // A sign-out ends the sessions the others ask with.
    all.sort_by_key(|(_, r)| r.registration.prefix.as_str() == "/auth/signout");
    let (mut waiting, mut all_asked) = (Vec::new(), 0);
    for ((host, cookie), route) in all {
        let is = &route.registration;
        let methods: Vec<&str> = match &is.methods {
            Methods::Any => vec!["GET", "HEAD", "POST"],
            Methods::Only(these) => these.iter().map(|m| m.name()).collect(),
        };
        for method in methods {
            let origin = format!("http://{host}");
            let with = [
                ("cookie", cookie.as_str()),
                ("origin", &origin),
                ("x-industry-login", "person-1"),
            ];
            let path = is.prefix.as_str();
            let asked = at(path);
            assert!(!asked.contains('{'), "no value for a name in {path}");
            let got = ask(run.port, host, method, &asked, &with).await;
            assert_ne!(got.status, 401, "{host} {method} {path}");
            // Kept by nothing, or the browser shows it again without a question. The
            // line that industry does not answer says nothing of anybody.
            let programs = [Handler::PostMessage, Handler::MessageAnswer];
            let before_the_gate = programs.contains(&route.handler) || path == "/health";
            // The rest under `/auth` is no route of the sign-in's.
            let personal = !before_the_gate && route.handler != Handler::AuthOther;
            if personal && got.status != 503 {
                assert_eq!(got.header("cache-control"), Some(OF_ONE), "{host} {path}");
                assert_eq!(got.header("etag"), None, "{host} {path}");
            }
            if waits(&got) || got.status == 501 {
                waiting.push(format!("{host} {method} {path}"));
            }
            all_asked += 1;
        }
    }
    assert!(waiting.is_empty(), "not served: {waiting:?}");
    assert!(all_asked >= 50, "{all_asked} were asked");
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

/// A page of a factory is found by its name as it is spelled: one in percent letters,
/// or none, is no factory's, and the chat has no ticket without a factory. The same
/// addresses with the name are there. Industry is asked nothing of the factory.
#[tokio::test]
async fn a_page_with_another_spelling_or_no_name_is_not_found() {
    let (run, cookies) = signed_in().await;
    let view = Answer::json(&json!({"view": {"milestones": []}}));
    run.fake().record("GET", "/v1/f/acme/milestones", view);
    for (host, cookie) in cookies.iter().filter(|(host, _)| *host != HOST) {
        let with = [("cookie", cookie.as_str())];
        let all: &[(&str, &str)] = match *host {
            LANDING => &[
                ("/factory/acme", "/factory/ac%6De"),
                ("/factory/acme/milestones", "/factory/ac%6De/milestones"),
                ("/factory/acme/milestones", "/factory//milestones"),
                ("/factory/acme/milestones.json", "/factory//milestones.json"),
                ("/factory/acme/releases", "/factory//releases"),
            ],
            _ => &[
                ("/acme/ticket/42", "/ticket/%34%32"),
                ("/acme/ticket/42", "/ticket//42"),
                ("/acme/ticket/42", "/ac%6De/ticket/42"),
            ],
        };
        for (there, path) in all {
            let got = ask(run.port, host, "GET", there, &with).await;
            assert_eq!(got.status, 200, "{host}{there}: {}", got.body);
            let before = run.fake().requests().len();
            let got = ask(run.port, host, "GET", path, &with).await;
            assert_eq!(got.status, 404, "{host}{path}: {}", got.body);
            let is_call = path.ends_with(".json");
            let kind = match is_call {
                true => "application/problem+json",
                false => "text/plain; charset=utf-8",
            };
            for (name, value) in [
                ("content-type", kind),
                // It says nothing of a person, and is asked for anew each time.
                ("cache-control", "no-cache"),
                ("x-content-type-options", "nosniff"),
            ] {
                assert_eq!(got.header(name), Some(value), "{host}{path}: {name}");
            }
            if is_call {
                let title = "There is nothing here by that name.";
                assert!(got.body.contains(title), "{path}: {}", got.body);
            } else {
                assert_eq!(got.body, "Not found.\n", "{host}{path}");
            }
            let asked = run.fake().requests().split_off(before);
            let of_one = asked.iter().find(|call| call.path.contains("/f/"));
            assert!(of_one.is_none(), "{host}{path}: {of_one:?}");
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

/// `/health` takes a `HEAD` as a `GET`, with no body, and says of every other method
/// which it takes. So it is for who is signed in and for nobody.
#[tokio::test]
async fn health_takes_a_get_and_a_head() {
    let (run, cookies) = signed_in().await;
    for (host, cookie) in &cookies {
        let signed_in = [("cookie", cookie.as_str())];
        for with in [&[][..], &signed_in] {
            for (method, status, body) in [("GET", 200, "ok"), ("HEAD", 200, "")] {
                let got = ask(run.port, host, method, "/health", with).await;
                assert_eq!((got.status, &*got.body), (status, body), "{host} {method}");
                let kind = got.header("content-type");
                assert_eq!(kind, Some("text/plain; charset=utf-8"), "{host} {method}");
            }
            for method in ["PUT", "POST", "DELETE"] {
                let got = ask(run.port, host, method, "/health", with).await;
                assert_eq!((got.status, &*got.body), (405, ""), "{host} {method}");
                assert_eq!(got.header("allow"), Some("GET,HEAD"), "{host} {method}");
            }
        }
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

/// The way to the chat keeps the path and the query, and leads to a page.
#[tokio::test]
async fn the_landing_site_sends_the_chat_s_paths_to_the_chat() {
    let (run, [(_, landing), (_, chat), _]) = signed_in().await;
    for path in [
        "/chat",
        "/chat/acme",
        "/chat/acme?since=5&x=%2F%2Fnone.example",
    ] {
        let got = run.get(LANDING, path, Some(&landing)).await;
        assert_eq!((got.status, got.body.as_str()), (303, ""), "{path}");
        let to = got.header("location").expect("where to").to_owned();
        assert_eq!(to, format!("http://{CHAT}{path}"));
        assert_eq!(got.header("cache-control"), Some(OF_ONE));
        let there = run.get(CHAT, path, Some(&chat)).await;
        assert_eq!(there.status, 200, "{path}");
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
    run.fake().record("GET", "/v1/known", signed_out());
    let [(_, landing), ..] = &cookies;
    let got = run.get(LANDING, "/signin", Some(landing)).await;
    hold_sign_in(&got, "/signin");
    for (host, cookie) in &cookies {
        assert!(!run.is_in(host, cookie).await, "{host}");
    }
    run.stop().await;
}
