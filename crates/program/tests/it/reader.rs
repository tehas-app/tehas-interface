//! Who may read a factory's pages (tehas-app/tehas-interface#142): every
//! route that follows the factory's repository, on every site, for each kind
//! of visitor. The cases are those of industry's read gate, tehas-industry
//! v2.2.1-rc.1, `crates/workshop/tests/page_readers.rs`, and what is expected
//! is read from its source, by file and line.

use std::collections::BTreeSet;
use std::time::Duration;

use serde_json::{Value, json};
use tehas_interface_auth::NONCE;
use tehas_interface_fake_industry::{Answer, Frame};
use tehas_interface_pages::routes::{Handler, Site, core_routes};
use tehas_interface_routes::{Audience, Method, Methods};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpSocket, TcpStream};
use tokio::time::Instant;

use super::how_old::line;
use super::plans::{asked as calls, recorded};
use super::sessions::{Got, ask, ask_with, hold_refusal, state_in};
use super::through_industry::{
    CHAT, HOST, LANDING, Run, ends, handle, known, open_stream, signed_out,
};
use super::{from_proxy, until};

const SITES: [(Site, &str); 3] = [
    (Site::Landing, LANDING),
    (Site::Chat, CHAT),
    (Site::Host, HOST),
];

/// The 403 of a factory, with a repository or without: one sentence that is true
/// of both. The kind is of crates/workshop-sync/src/obeya/says.rs line 29, the
/// shape of crates/site/src/lib.rs lines 86 to 105.
const NOT_A_READER: &str = "{\"type\":\"urn:tehas:industry:not-a-reader\",\
    \"title\":\"This factory's pages are for those who may read its repository or, where it has none, for the people on its list.\",\"status\":403}";
/// The 401 of data for nobody: crates/workshop/src/web.rs line 3223, its kind
/// of crates/site/src/lib.rs line 112.
const SIGN_IN_FIRST: &str =
    "{\"type\":\"urn:tehas:industry:sign-in\",\"title\":\"sign in first\",\"status\":401}";
/// The program's own sentence, since call 27 brings none of industry's.
const UNSURE: &str = "What your account may do could not be checked. Try again; if it stays so, \
    whoever runs this industry can say why.";
/// The same while industry is still finding out what the person may read.
const AWAITED: &str = "What your account may do is still being checked. Try again.";

/// A route that follows a repository, on its site.
struct Followed {
    host: &'static str,
    /// Its path for the factory acme.
    path: String,
    handler: Handler,
}

impl Followed {
    /// The path for the factory `other`, where the path names one.
    fn of(&self, other: &str) -> Option<String> {
        self.path
            .contains("acme")
            .then(|| self.path.replace("acme", other))
    }

    /// Whether a signed-in person alone gets it, public or not: a ticket's
    /// data, what a factory holds for a person, and the chat.
    fn wants_person(&self) -> bool {
        use Handler::{FactoryHeld, TicketEvents, TicketJson};
        self.of_the_chat() || matches!(self.handler, TicketJson | TicketEvents | FactoryHeld)
    }

    /// Whether it is the factory's chat or a part of it, by its address: all of
    /// the chat's site but the tickets, and the landing site's way there.
    fn of_the_chat(&self) -> bool {
        match self.host {
            CHAT => !self.path.contains("/ticket/"),
            _ => self.path.starts_with("/chat/"),
        }
    }
}

/// Every one of them, by the route table alone.
fn followed() -> Vec<Followed> {
    let mut all = Vec::new();
    for (site, host) in SITES {
        for route in core_routes(site) {
            let is = &route.registration;
            if is.audience == Audience::FollowsRepository {
                let mut path = is.prefix.as_str().replace("{factory}", "acme");
                if matches!(route.handler, Handler::Events) {
                    // The chat's stream is a window's.
                    path += "?viewer=w1";
                }
                all.push(Followed {
                    host,
                    path: path.replace("{n}", "7"),
                    handler: route.handler,
                });
            }
        }
    }
    assert_eq!(all.len(), 23, "a new one is held here by itself");
    all
}

/// The program with acme and beta, whose names and repositories industry
/// knows, and a person signed in on each site.
async fn signed_in() -> (Run, Vec<(&'static str, String)>) {
    signed_in_to(Run::with(&["acme", "beta"]).await).await
}

async fn signed_in_to(run: Run) -> (Run, Vec<(&'static str, String)>) {
    let known = json!({
        "factories": ["acme", "beta"],
        "repos": {"acme": "example/acme", "beta": "example/beta"},
        "endpoints": [],
    });
    run.fake().record("GET", "/v1/known", Answer::json(&known));
    let second = Frame::Event {
        id: None,
        event: Some("second".to_owned()),
        data: line(1).to_string(),
    };
    let live = Answer::sse(&[second]);
    run.fake().record("GET", "/v1/live", live);
    for (call, name) in [
        ("milestones", "factory milestones.json"),
        ("releases", "factory releases.json"),
        ("lines", "chat lines"),
        ("queue", "chat queue"),
        ("waits", "chat waits"),
        ("ticket/7", "chat api ticket"),
    ] {
        let body = recorded(name)["body"].as_str().expect("a body").to_owned();
        let answer = Answer::bytes(200, "application/json", body);
        run.fake()
            .record("GET", &format!("/v1/f/acme/{call}"), answer);
    }
    let held = Answer::json(&json!({"held": [], "age": 5}));
    run.fake().record("GET", "/v1/f/acme/held", held);
    let said = Answer::bytes(200, "text/event-stream", ": hello\n\n");
    run.fake().record("GET", "/v1/f/acme/ticket/7/events", said);
    let here = Frame::Event {
        id: None,
        event: Some("presence".to_owned()),
        data: json!({"here": 1, "holder": null, "you": "Viewer 1"}).to_string(),
    };
    let chat = Answer::sse(&[here]);
    run.fake().record("GET", "/v1/f/acme/events", chat);
    run.signs_in("person-1", &handle('a'));
    let landing = run.sign_in(LANDING).await;
    let mut cookies = vec![(LANDING, landing.clone())];
    for host in [CHAT, HOST] {
        cookies.push((host, run.session_on(host, &landing).await));
    }
    (run, cookies)
}

fn on<'a>(cookies: &'a [(&str, String)], host: &str) -> &'a str {
    let found = cookies.iter().find(|(at, _)| *at == host);
    &found.expect("a session on each site").1
}

fn says(run: &Run, factory: &str, word: &str) {
    let answer = Answer::json(&json!({ "reads": word }));
    let path = format!("/v1/people/reads/{factory}");
    run.fake().record("GET", &path, answer);
}

/// What a visitor can tell of an answer: the status, the headers and the body.
/// The random state and nonce of a hand-off are struck out.
fn seen(got: &Got) -> (u16, Vec<(String, String)>, String) {
    let state = got.header("location").map(state_in);
    let nonce = got.sets_cookie(NONCE).then(|| got.cookie(NONCE));
    let strike = |text: &str| {
        let hidden = [state.as_deref(), nonce.as_deref()];
        let hidden = hidden.into_iter().flatten();
        hidden.fold(text.to_owned(), |text, one| text.replace(one, "~"))
    };
    let headers = got.headers.iter().filter(|(name, _)| name != "date");
    let headers = headers.map(|(name, value)| (name.clone(), strike(value)));
    (got.status, headers.collect(), strike(&got.body))
}

/// The ordinary answer of the site for nobody: the sign-in page of the
/// landing site, the hand-off of the others, and 401 for data
/// (crates/workshop/src/web.rs lines 3206 to 3237).
pub(super) fn hold_sign_in(got: &Got, at: &str) {
    match got.status {
        200 => assert!(got.body.contains("href=\"/auth/signin?back="), "{at}"),
        303 => {
            let to = got.header("location").unwrap_or_default();
            assert!(to.starts_with("http://industry.example/auth/pass?"), "{at}");
        }
        401 => assert_eq!(got.body, SIGN_IN_FIRST, "{at}"),
        other => panic!("{at}: {other} {}", got.body),
    }
}

/// What stands behind the gate: the page, the file or the stream itself, or the way
/// to the chat's site.
fn hold_through(got: &Got, page: &Followed) {
    let at = format!("{}{}", page.host, page.path);
    let to = got.header("location").unwrap_or_default();
    if matches!(page.handler, Handler::ChatRedirect) {
        let chat = "http://chat.example/chat/acme";
        assert_eq!((got.status, to), (303, chat), "{at}");
        return;
    }
    assert_eq!(got.status, 200, "{at}: {}", got.body);
    assert!(!got.body.contains("/auth/signin?back="), "{at}");
    let is = got.header("content-type").unwrap_or_default();
    let streams = page.path.contains("/events") || page.path.ends_with("/live");
    assert_eq!(is == "text/event-stream", streams, "{at}: {is}");
}

/// The headers of a refusal: crates/site/src/lib.rs line 47, with those of
/// `kit`, crates/workshop/src/web.rs lines 668 to 677. No cookie among them.
fn hold_refusal_headers(got: &Got) {
    let mut names: BTreeSet<&str> = got.headers.iter().map(|(name, _)| name.as_str()).collect();
    for wire in ["date", "content-length", "connection"] {
        names.remove(wire);
    }
    let expected = ["cache-control", "content-type", "x-content-type-options"];
    assert_eq!(names, expected.into());
    assert_eq!(got.header("content-type"), Some("application/problem+json"));
    assert_eq!(got.header("cache-control"), Some("no-cache"));
    assert_eq!(got.header("x-content-type-options"), Some("nosniff"));
}

/// Nobody signed in: a public repository's page, but for its chat and a
/// ticket's data, and else the ordinary sign-in, which is one and the same whatever the reason. Industry is asked
/// once, for nobody, and before the answer nothing else is.
#[tokio::test]
async fn nobody_signed_in_reads_what_is_public_and_learns_nothing_else() {
    let (run, _) = signed_in().await;
    let chat = followed().iter().filter(|p| p.of_the_chat()).count();
    let shut = followed().iter().filter(|p| p.wants_person()).count();
    assert_eq!((chat, shut), (6, 13), "the other ten are open");
    for page in followed() {
        let at = format!("{}{}", page.host, page.path);
        says(&run, "acme", "no");
        let private = run.get(page.host, &page.path, None).await;
        hold_sign_in(&private, &at);
        let quiet = Answer::bytes(500, "text/plain", "x").odd();
        let odd = Answer::json(&json!({"reads": "yes", "until": 1})).odd();
        let gone = signed_out();
        let unsure = Answer::json(&json!({"reads": "unsure"}));
        for answer in [unsure, quiet, odd, gone] {
            run.fake().record("GET", "/v1/people/reads/acme", answer);
            let got = run.get(page.host, &page.path, None).await;
            assert_eq!(seen(&got), seen(&private), "{at}");
        }
        // The path is the visitor's own word, so it alone may differ.
        if let Some(path) = page.of("none") {
            let before = run.fake().requests().len();
            let got = run.get(page.host, &path, None).await;
            let (status, headers, body) = seen(&got);
            let (is, with, said) = seen(&private);
            let tags = |all: Vec<(String, String)>| {
                let all = all.into_iter();
                all.filter(|(name, _)| name != "etag").collect::<Vec<_>>()
            };
            assert_eq!((status, tags(headers)), (is, tags(with)), "{at}");
            assert_eq!(body.replace("none", "acme"), said.replace("none", "acme"));
            let asked = calls(&run, before);
            let one = ("/v1/people/reads/none".to_owned(), None);
            let expected = if page.wants_person() {
                vec![]
            } else {
                vec![one]
            };
            assert_eq!(asked, expected, "{at}");
        }

        says(&run, "acme", "yes");
        let before = run.fake().requests().len();
        let got = run.get(page.host, &page.path, None).await;
        let asked = calls(&run, before);
        if page.wants_person() {
            assert_eq!(seen(&got), seen(&private), "{at}");
            assert_eq!(asked, [], "{at}");
        } else {
            hold_through(&got, &page);
            assert_eq!(asked[0], ("/v1/people/reads/acme".to_owned(), None));
            let more = asked[1..].iter().any(|(p, _)| p.contains("/reads/"));
            assert!(!more, "{at}: asked twice");
        }
    }
    run.stop().await;
}

/// A signed-in person: a reader gets the page, another a 403, and who cannot
/// be told a 502. Nothing is kept, so each answer follows the last word, and
/// each request asks once, for that person, and reads nothing for a page it
/// does not give, but in doubt whether industry is still finding out.
#[tokio::test]
async fn a_signed_in_person_reads_what_they_may() {
    let (mut run, cookies) = signed_in().await;
    let me = Some(handle('a'));
    let reads = ("/v1/people/reads/acme".to_owned(), me);
    for page in followed() {
        let at = format!("{}{}", page.host, page.path);
        let cookie = Some(on(&cookies, page.host));
        for word in ["yes", "no", "unsure", "yes"] {
            says(&run, "acme", word);
            let all: &[&str] = if word == "yes" {
                &["acme", "beta"]
            } else {
                &["beta"]
            };
            run.fake().record("GET", "/v1/known", known(all));
            let before = run.fake().requests().len();
            let got = run.get(page.host, &page.path, cookie).await;
            let asked = calls(&run, before);
            match word {
                "yes" => {
                    hold_through(&got, &page);
                    assert_eq!(asked[0], reads, "{at}");
                    assert_eq!(asked.iter().filter(|c| **c == reads).count(), 1);
                }
                "no" => {
                    assert_eq!((got.status, got.body.as_str()), (403, NOT_A_READER));
                    hold_refusal_headers(&got);
                    assert_eq!(asked, std::slice::from_ref(&reads), "{at}");
                }
                _ => {
                    // The status: crates/workshop/tests/page_readers.rs
                    // line 342.
                    hold_refusal(&got, 502, UNSURE);
                    hold_refusal_headers(&got);
                    let known = ("/v1/known".to_owned(), Some(handle('a')));
                    assert_eq!(asked, [reads.clone(), known], "{at}");
                }
            }
        }
    }
    run.fake.take().expect("industry").stop();
    for page in followed() {
        let got = run
            .get(page.host, &page.path, Some(on(&cookies, page.host)))
            .await;
        hold_refusal(&got, 502, UNSURE);
        let got = run.get(page.host, &page.path, None).await;
        hold_sign_in(&got, &page.path);
    }
    run.stop().await;
}

/// Under a name of the proxy's a page follows its repository too: a signed-in
/// person is answered as under the site's own name, whatever industry says of
/// their right, on every route. Without the proxy's word it is no site's name.
#[tokio::test]
async fn under_a_name_of_the_proxy_s_a_person_reads_what_they_may() {
    let (run, cookies) = signed_in().await;
    let [address, word] = from_proxy("192.0.2.7");
    for page in followed() {
        let first = page.host.strip_suffix(".example").expect("a site's name");
        let named = format!("{first}.proxys");
        let at = format!("{named}{}", page.path);
        let cookie = ("cookie", on(&cookies, page.host));
        for reads in ["yes", "no", "unsure"] {
            says(&run, "acme", reads);
            let all: &[&str] = match reads {
                "yes" => &["acme", "beta"],
                _ => &["beta"],
            };
            run.fake().record("GET", "/v1/known", known(all));
            let get = async |host: &str, with: &[(&str, &str)]| {
                ask(run.port, host, "GET", &page.path, with).await
            };
            let got = get(&named, &[cookie, address, word]).await;
            let own = get(page.host, &[cookie, address, word]).await;
            let whole = |got: &Got| {
                let headers = got.headers.iter().filter(|(name, _)| name != "date");
                (
                    got.status,
                    headers.cloned().collect::<Vec<_>>(),
                    got.body.clone(),
                )
            };
            assert_eq!(whole(&got), whole(&own), "{at}: {reads}");
            match reads {
                "yes" => hold_through(&got, &page),
                "no" => assert_eq!((got.status, got.body.as_str()), (403, NOT_A_READER), "{at}"),
                _ => hold_refusal(&got, 502, UNSURE),
            }
            assert_eq!(get(&named, &[cookie]).await.status, 404, "{at}");
        }
    }
    run.stop().await;
}

/// While industry names no proxy, such a name is no site's, whatever word comes with
/// it: a signed-in person who may read finds no page there.
#[tokio::test]
async fn with_no_proxy_its_names_are_no_site_s_for_a_person() {
    let (run, cookies) = signed_in_to(Run::by(serde_json::Value::Null).await).await;
    says(&run, "acme", "yes");
    let [address, word] = from_proxy("192.0.2.7");
    for page in followed() {
        let first = page.host.strip_suffix(".example").expect("a site's name");
        let with = [("cookie", on(&cookies, page.host)), address, word];
        let get = async |host: &str| ask(run.port, host, "GET", &page.path, &with).await;
        hold_through(&get(page.host).await, &page);
        let named = format!("{first}.proxys");
        assert_eq!(get(&named).await.status, 404, "{named}{}", page.path);
    }
    run.stop().await;
}

/// The person without the right gets what industry's own page answers them,
/// to the byte, as nobody does for data.
#[tokio::test]
async fn a_refusal_is_the_one_of_industry_s_own_page() {
    let (run, cookies) = signed_in().await;
    says(&run, "acme", "no");
    for path in ["/factory/acme", "/factory/acme/releases.json"] {
        let got = run.get(LANDING, path, Some(on(&cookies, LANDING))).await;
        assert_eq!((got.status, got.body.as_str()), (403, NOT_A_READER));
        hold_refusal_headers(&got);
    }
    for path in ["/factory/acme/releases.json", "/api/acme/ticket/7"] {
        let got = run.get(LANDING, path, None).await;
        assert_eq!((got.status, got.body.as_str()), (401, SIGN_IN_FIRST));
        hold_refusal_headers(&got);
    }
    run.stop().await;
}

/// A name of which industry says that it is no factory has no rule, and the page
/// itself answers a signed-in person. Any other doubt is a doubt, on every
/// route. For nobody signed in all of it is the ordinary sign-in, whatever word
/// industry has. A plain no is a no all the same.
#[tokio::test]
async fn only_a_name_that_is_no_factory_is_the_page_s_to_answer() {
    let (run, cookies) = signed_in().await;
    let person = Some(on(&cookies, LANDING));
    says(&run, "none", "none");
    for path in [
        "/factory/none",
        "/factory/none/live",
        "/factory/none/releases",
    ] {
        let got = run.get(LANDING, path, person).await;
        assert_eq!((got.status, got.body.as_str()), (404, "Not found.\n"));
        hold_sign_in(&run.get(LANDING, path, None).await, path);
    }
    for word in ["unsure", "nothing", ""] {
        let answer = Answer::json(&json!({ "reads": word }));
        let answer = if word == "unsure" {
            answer
        } else {
            answer.odd()
        };
        run.fake().record("GET", "/v1/people/reads/none", answer);
        let got = run.get(LANDING, "/factory/none", person).await;
        hold_refusal(&got, 502, UNSURE);
    }

    says(&run, "acme", "unsure");
    run.fake().record("GET", "/v1/known", known(&["beta"]));
    for page in followed() {
        let person = Some(on(&cookies, page.host));
        let got = run.get(page.host, &page.path, person).await;
        hold_refusal(&got, 502, UNSURE);
        let got = run.get(page.host, &page.path, None).await;
        hold_sign_in(&got, &page.path);
    }
    // The bar of a page that follows no repository has no link to it.
    let got = run.get(LANDING, "/room", person).await;
    assert_eq!(got.status, 200);
    assert!(!bar(&got).contains("acme"), "{}", bar(&got));
    says(&run, "acme", "no");
    let got = run.get(LANDING, "/factory/acme", person).await;
    assert_eq!(got.status, 403);
    run.stop().await;
}

/// A factory whose repository industry does not know answers the people on its own
/// list. They have its page and what that asks for, and are told of each other route that there is
/// nothing here, in the words of a path that names nothing, and never that it
/// could not be found out. Another person meets the 403 of any other factory, and
/// nobody the sign-in.
#[tokio::test]
async fn a_factory_with_no_repository_is_there_for_those_on_its_list() {
    let (run, cookies) = signed_in().await;
    let known = json!({"factories": ["acme", "bare", "beta"],
        "repos": {"acme": "example/acme", "beta": "example/beta"}, "endpoints": []});
    run.fake().record("GET", "/v1/known", Answer::json(&known));
    let no_chat = json!({"held": null, "said": "It is shown for a factory with a chat."});
    run.fake()
        .record("GET", "/v1/f/bare/held", Answer::json(&no_chat));
    let (mut there, mut nothing) = (Vec::new(), 0);
    for page in followed() {
        let Some(path) = page.of("bare") else {
            continue;
        };
        let person = Some(on(&cookies, page.host));
        says(&run, "bare", "yes");
        let got = run.get(page.host, &path, person).await;
        if got.status == 200 {
            there.push(path.clone());
        } else if got.status == 303 {
            // On to the chat's site, which is one of these pages itself.
            assert_eq!((page.host, path.as_str()), (LANDING, "/chat/bare"));
        } else {
            nothing += 1;
            assert_eq!(got.status, 404, "{path}: {}", got.body);
            if path.starts_with("/api/") || path.ends_with(".json") {
                assert!(got.body.contains("There is nothing here by that name."));
                assert_eq!(got.header("cache-control"), Some(super::plans::OF_ONE));
            } else {
                assert_eq!(got.body, "Not found.\n", "{path}");
            }
        }
        says(&run, "bare", "no");
        let got = run.get(page.host, &path, person).await;
        assert_eq!((got.status, got.body.as_str()), (403, NOT_A_READER));
        hold_sign_in(&run.get(page.host, &path, None).await, &path);
    }
    let of_the_page =
        ["", "/usage.json", "/held.json", "/live"].map(|at| format!("/factory/bare{at}"));
    assert_eq!(there, of_the_page);
    assert!(nothing > 5, "only {nothing} routes say so");
    run.stop().await;
}

/// While one of the person's factories may still be missing in what industry says
/// they may read, nobody is told that there is none of that name.
#[tokio::test]
async fn a_factory_that_may_be_missing_is_not_said_to_be_none() {
    let (run, cookies) = signed_in().await;
    let person = Some(on(&cookies, LANDING));
    says(&run, "new", "yes");
    for (seen, status) in [
        ("waiting 00000000000000aa", 502),
        ("whole 00000000000000aa", 404),
    ] {
        let known = super::through_industry::known(&["acme"]).seen(seen);
        run.fake().record("GET", "/v1/known", known);
        for path in ["/factory/new", "/factory/new/usage.json"] {
            let got = run.get(LANDING, path, person).await;
            assert_eq!(got.status, status, "{seen} {path}: {}", got.body);
            assert_eq!(got.body.contains(AWAITED), status == 502, "{seen} {path}");
        }
    }
    run.stop().await;
}

/// While industry is still finding out what a person may read, a factory that it
/// has no word of yet and a name that is none have one answer, on every route that
/// follows a repository: its status, its headers and its words, after the same
/// questions. A yes and a no are the answer at once all the same.
#[tokio::test]
async fn a_name_tells_nobody_whether_it_is_a_factory_s_while_a_right_is_awaited() {
    const OPEN: &str = "waiting 00000000000000aa";
    let (run, cookies) = signed_in().await;
    says(&run, "ghost", "none");
    let doubts = [
        Answer::json(&json!({ "reads": "unsure" })),
        Answer::problem(503, "not-now", "not now").odd(),
    ];
    let mut routes = 0;
    for (n, doubt) in doubts.into_iter().enumerate() {
        run.fake()
            .record("GET", "/v1/known", known(&["beta"]).seen(OPEN));
        run.fake().record("GET", "/v1/people/reads/acme", doubt);
        for page in followed() {
            let Some(ghost) = page.of("ghost") else {
                continue;
            };
            routes += 1;
            let mut told = Vec::new();
            for (name, path) in [("acme", &page.path), ("ghost", &ghost)] {
                let before = run.fake().requests().len();
                let got = run
                    .get(page.host, path, Some(on(&cookies, page.host)))
                    .await;
                hold_refusal(&got, 502, AWAITED);
                let asked: Vec<_> = calls(&run, before)
                    .into_iter()
                    .map(|(at, who)| (at.replace(name, "~"), who))
                    .collect();
                assert_eq!(asked.len(), 2, "{n} {path}: {asked:?}");
                told.push((seen(&got), asked));
            }
            assert_eq!(told[0], told[1], "{n} {}", page.path);
        }
    }
    assert!(routes >= 20, "{routes} were asked");
    let person = Some(on(&cookies, LANDING));
    for (word, status) in [("no", 403), ("yes", 200)] {
        says(&run, "acme", word);
        let got = run.get(LANDING, "/factory/acme/releases", person).await;
        assert_eq!(got.status, status, "{word}: {}", got.body);
    }
    // Nothing is awaited any more, or industry does not say it: a name that is
    // none is told so only where industry says that it knows all.
    run.fake().record("GET", "/v1/known", known(&["beta"]));
    let got = run.get(LANDING, "/factory/ghost", person).await;
    assert_eq!((got.status, got.body.as_str()), (404, "Not found.\n"));
    let gone = Answer::problem(503, "not-now", "not now").odd();
    run.fake().record("GET", "/v1/known", gone);
    let got = run.get(LANDING, "/factory/ghost", person).await;
    hold_refusal(&got, 502, UNSURE);
    run.stop().await;
}

/// Industry waits `long` for the words that are to come, and has not got them all.
fn waits_for_words(run: &Run, long: Duration) {
    let open = known(&[]).seen("waiting 00000000000000aa");
    run.fake().record("GET", "/v1/known", open.after(long));
}

/// Nor does the time tell it, nor how often industry is asked. While words are to
/// come, a name that nobody has a word of, one that industry could not find out about,
/// and one that is none wait equally long: to the bound, or until industry says that
/// it waits for no word any more and still lacks some, in the middle of a wait too.
#[tokio::test]
async fn both_names_have_the_same_answer_after_the_same_time() {
    let (run, cookies) = signed_in().await;
    let person = Some(on(&cookies, LANDING));
    says(&run, "ghost", "none");
    says(&run, "beta", "unsure");
    run.fake()
        .record("GET", "/v1/people/reads/acme", Answer::never());
    // From here on the time moves only when nobody has anything to do.
    tokio::time::pause();
    // When the words stop coming, how long that takes at the least, and how often
    // industry is asked about them.
    for (stops, least, asked) in [(None, 8500, 6), (Some(2300), 3000, 3)] {
        let (mut told, mut times) = (Vec::new(), Vec::new());
        for name in ["acme", "ghost", "beta"] {
            waits_for_words(&run, Duration::from_millis(1500));
            let before = run.fake().requests().len();
            let from = Instant::now();
            let path = format!("/factory/{name}");
            let stop = async {
                if let Some(stops) = stops {
                    tokio::time::sleep(Duration::from_millis(stops)).await;
                    waits_for_words(&run, Duration::ZERO);
                }
            };
            let (got, ()) = tokio::join!(run.get(LANDING, &path, person), stop);
            let took = from.elapsed();
            hold_refusal(&got, 502, AWAITED);
            let least = Duration::from_millis(least);
            let most = least + Duration::from_millis(900);
            assert!(took >= least && took < most, "{name}: {took:?}");
            times.push(took);
            let mut calls: Vec<_> = calls(&run, before)
                .into_iter()
                .map(|(at, who)| (at.replace(name, "~"), who))
                .collect();
            calls.sort();
            let known = calls.iter().filter(|(at, _)| at == "/v1/known").count();
            assert_eq!(known, asked, "{name}: {calls:?}");
            told.push((seen(&got), calls));
        }
        assert!(told.iter().all(|one| *one == told[0]), "{told:?}");
        let apart = times
            .iter()
            .max()
            .zip(times.iter().min())
            .map(|(long, short)| *long - *short);
        assert!(apart < Some(Duration::from_millis(10)), "{times:?}");
    }
    run.stop().await;
}

/// Nobody loses a page by it: who may read the factory gets it as soon as industry
/// says so, and a name that is none is told as soon as no word is to come.
#[tokio::test]
async fn a_word_that_comes_late_is_waited_for() {
    let (run, cookies) = signed_in().await;
    let person = Some(on(&cookies, LANDING));
    waits_for_words(&run, Duration::from_millis(1200));
    tokio::time::pause();
    for late in [3, 7].map(Duration::from_secs) {
        let yes = Answer::json(&json!({ "reads": "yes" })).after(late);
        run.fake().record("GET", "/v1/people/reads/acme", yes);
        let from = Instant::now();
        let got = run.get(LANDING, "/factory/acme/releases", person).await;
        assert_eq!(got.status, 200, "{late:?}: {}", got.body);
        assert!(from.elapsed() < late + Duration::from_secs(3), "{late:?}");
    }

    // The words come while the names wait: a yes, a no and none.
    for (name, word) in [("acme", "unsure"), ("beta", "unsure"), ("ghost", "none")] {
        says(&run, name, word);
    }
    let from = Instant::now();
    let get = async |name: &str| {
        let path = format!("/factory/{name}/releases");
        run.get(LANDING, &path, person).await
    };
    let words = async {
        tokio::time::sleep(Duration::from_millis(600)).await;
        run.fake().record("GET", "/v1/known", known(&["acme"]));
        says(&run, "acme", "yes");
        says(&run, "beta", "no");
    };
    let (yes, no, none, ()) = tokio::join!(get("acme"), get("beta"), get("ghost"), words);
    assert_eq!((yes.status, no.status, none.status), (200, 403, 404));
    assert!(from.elapsed() < Duration::from_secs(4));
    run.stop().await;
}

/// 5 says that the provider no longer takes the person's credential, while 27 has not
/// answered: that is the sign-in for every name, and the session is over.
#[tokio::test]
async fn a_sign_in_that_is_over_ends_the_wait() {
    for name in ["acme", "ghost"] {
        let (run, cookies) = signed_in().await;
        let person = Some(on(&cookies, LANDING));
        let reads = format!("/v1/people/reads/{name}");
        run.fake().record("GET", &reads, Answer::never());
        run.fake().record("GET", "/v1/known", signed_out());
        let path = format!("/factory/{name}/releases.json");
        tokio::time::pause();
        let from = Instant::now();
        let got = run.get(LANDING, &path, person).await;
        assert_eq!((got.status, got.body.as_str()), (401, SIGN_IN_FIRST));
        assert!(from.elapsed() < Duration::from_secs(2), "{name}");
        tokio::time::resume();
        assert!(!run.is_in(LANDING, on(&cookies, LANDING)).await, "{name}");
        run.stop().await;
    }
}

/// Whoever asks for made-up names while words are to come waits in places of their
/// own, as with any page, and takes none of another person's.
#[tokio::test]
async fn made_up_names_hold_no_place_of_another_person() {
    let (run, cookies) = signed_in().await;
    let first = on(&cookies, LANDING);
    run.signs_in("person-2", &handle('b'));
    let second = run.sign_in(LANDING).await;
    waits_for_words(&run, Duration::from_millis(1500));
    says(&run, "ghost", "none");
    says(&run, "acme", "yes");
    let before = run.fake().arrived("GET", "/v1/people/reads/ghost");
    let ghosts = (0..30).map(|_| run.get(LANDING, "/factory/ghost", Some(first)));
    let all = futures_util::future::join_all(ghosts);
    let other = async {
        until("the places are taken", || {
            run.fake().arrived("GET", "/v1/people/reads/ghost") >= before + 8
        })
        .await;
        let from = Instant::now();
        let path = "/factory/acme/releases";
        let got = run.get(LANDING, path, Some(&second)).await;
        assert_eq!(got.status, 200, "{}", got.body);
        // Its bar asks what the person may read, and waits for that alone.
        assert!(from.elapsed() < Duration::from_secs(5));
        run.fake().arrived("GET", "/v1/people/reads/ghost") - before
    };
    let (all, asked) = tokio::join!(all, other);
    assert_eq!(asked, 8, "each person has eight places");
    assert!(all.iter().all(|got| got.status != 200));
    run.stop().await;
}

/// For nobody signed in all this changes nothing: the sign-in, as before, after
/// the one question of 27 or none.
#[tokio::test]
async fn a_visitor_is_told_nothing_of_a_right_that_is_awaited() {
    let (run, _) = signed_in().await;
    let open = known(&["beta"]).seen("waiting 00000000000000aa");
    run.fake().record("GET", "/v1/known", open);
    says(&run, "acme", "no");
    says(&run, "ghost", "no");
    for page in followed() {
        let Some(ghost) = page.of("ghost") else {
            continue;
        };
        for path in [&page.path, &ghost] {
            let before = run.fake().requests().len();
            hold_sign_in(&run.get(page.host, path, None).await, path);
            let asked = calls(&run, before);
            assert_eq!(asked.len(), usize::from(!page.wants_person()), "{path}");
            assert!(asked.iter().all(|(at, _)| at.contains("/reads/")), "{path}");
        }
    }
    run.stop().await;
}

/// Nor for a program with a key, which is no person: it meets what a visitor does,
/// and its own address says as before that it is not for the people's sites.
#[tokio::test]
async fn a_program_with_a_key_is_told_nothing_of_it_either() {
    let (run, _) = signed_in().await;
    let open = known(&["beta"]).seen("waiting 00000000000000aa");
    run.fake().record("GET", "/v1/known", open);
    says(&run, "acme", "no");
    says(&run, "ghost", "no");
    let key = [("authorization", "Bearer made-up")];
    for name in ["acme", "ghost"] {
        for page in followed() {
            let Some(path) = page.of(name) else {
                continue;
            };
            let got = ask(run.port, page.host, "GET", &path, &key).await;
            hold_sign_in(&got, &path);
        }
        let path = format!("/api/{name}/messages");
        let got = ask(run.port, CHAT, "POST", &path, &key).await;
        assert_eq!(got.status, 404, "{path}: {}", got.body);
        assert!(
            got.body.contains("not-for-programs"),
            "{path}: {}",
            got.body
        );
    }
    run.stop().await;
}

/// The calls of a factory, by their number: the site, the address there and the
/// one at industry.
const OF_A_FACTORY: [(u8, &str, &str, &str, &str); 15] = [
    (
        10,
        LANDING,
        "GET",
        "/factory/acme/milestones.json",
        "milestones",
    ),
    (
        11,
        LANDING,
        "GET",
        "/factory/acme/releases.json",
        "releases",
    ),
    (12, CHAT, "GET", "/api/acme/ticket/7", "ticket/7"),
    (
        13,
        CHAT,
        "GET",
        "/api/acme/ticket/7/events",
        "ticket/7/events",
    ),
    (14, CHAT, "GET", "/api/acme/lines", "lines"),
    (15, CHAT, "GET", "/api/acme/events?viewer=w1", "events"),
    (16, CHAT, "GET", "/api/acme/queue", "queue"),
    (17, CHAT, "GET", "/api/acme/waits", "waits"),
    (
        18,
        LANDING,
        "POST",
        "/factory/acme/milestones",
        "milestones",
    ),
    (20, CHAT, "POST", "/api/acme/ticket/7/act", "ticket/7/act"),
    (21, CHAT, "POST", "/api/acme/say", "say"),
    (22, CHAT, "POST", "/api/acme/waits", "waits"),
    (23, CHAT, "POST", "/api/acme/queue", "queue"),
    (24, CHAT, "POST", "/api/acme/control", "control"),
    (34, LANDING, "GET", "/factory/acme/held.json", "held"),
];

/// What industry could not find out stays a doubt on its way to the page, and is
/// never the 403 of a person who may not. Each has its own status and words, is
/// asked once, and ends no sign-in.
#[tokio::test]
async fn a_doubt_of_industry_s_is_no_refusal_of_the_person() {
    let (run, landing) = super::plans::start().await;
    let chat = run.session_on(CHAT, &landing).await;
    let numbers: Vec<u8> = OF_A_FACTORY.iter().map(|of| of.0).collect();
    let all: Vec<u8> = (10..=24).filter(|n| *n != 19).chain([34]).collect();
    assert_eq!(numbers, all);
    for (status, kind) in [(503, "unsure"), (403, "not-a-reader")] {
        for (number, host, method, path, call) in OF_A_FACTORY {
            // 34 has a word of its own for who is no labeller.
            let kind = if (number, status) == (34, 403) {
                "forbidden"
            } else {
                kind
            };
            let words = format!(
                "{{ \"type\":\"urn:tehas:industry:{kind}\",\"title\":\"Of {kind}.\",\"status\":{status}}}"
            );
            let cookie = if host == CHAT { &chat } else { &landing };
            let call = format!("/v1/f/acme/{call}");
            let answer = Answer::bytes(status, "application/problem+json", words.clone());
            run.fake().record(method, &call, answer);
            let before = run.fake().arrived(method, &call);
            let origin = format!("http://{host}");
            let with = [
                ("cookie", cookie.as_str()),
                ("origin", &origin),
                ("content-type", "application/json"),
                ("x-industry-login", "person-1"),
                ("x-viewer", "w1"),
            ];
            let body = if method == "GET" || number == 24 {
                ""
            } else {
                "{}"
            };
            let got = ask_with(run.port, (host, method, path), &with, body).await;
            assert_eq!((got.status, &got.body), (status, &words), "{number}");
            assert_eq!(run.fake().arrived(method, &call), before + 1, "{number}");
            assert!(run.is_in(host, cookie).await, "{number}");
        }
    }
    // The seconds of one factory: the gate said yes, and then industry could not
    // say.
    for kind in ["unsure", "unavailable"] {
        let answer = Answer::problem(503, kind, "Try again.");
        run.fake().record("GET", "/v1/live", answer);
        let got = run.get(LANDING, "/factory/acme/live", Some(&landing)).await;
        assert_eq!(got.status, 503, "{kind}: {}", got.body);
    }
    run.stop().await;
}

/// When the provider no longer takes the person's sign-in, every session of
/// their login ends, and they meet what nobody does. The question is not asked
/// again for nobody in the same request.
#[tokio::test]
async fn a_signed_out_person_is_nobody_from_then_on() {
    let (run, _) = signed_in().await;
    for page in followed() {
        let at = format!("{}{}", page.host, page.path);
        let landing = run.sign_in(LANDING).await;
        let cookie = match page.host {
            LANDING => landing.clone(),
            host => run.session_on(host, &landing).await,
        };
        run.fake()
            .record("GET", "/v1/people/reads/acme", signed_out());
        let before = run.fake().requests().len();
        let got = run.get(page.host, &page.path, Some(&cookie)).await;
        let asked = calls(&run, before);
        let reads = asked.iter().filter(|(path, _)| path.contains("/reads/"));
        assert_eq!(reads.count(), 1, "{at}");
        let nobody = run.get(page.host, &page.path, None).await;
        assert_eq!(seen(&got), seen(&nobody), "{at}");
        hold_sign_in(&got, &at);
        assert!(!run.is_in(LANDING, &landing).await, "{at}");
        assert!(!run.is_in(page.host, &cookie).await, "{at}");
    }
    run.stop().await;
}

/// The rule is about reading. A press wants a person, of a public repository
/// too, and `HEAD` stays where industry has it: the sign-in for nobody, 404
/// for a person (crates/workshop/src/web/reader.rs lines 116 and 165 to 167).
#[tokio::test]
async fn a_press_and_a_head_open_nothing() {
    let (run, cookies) = signed_in().await;
    says(&run, "acme", "yes");
    let before = run.fake().requests().len();
    let mut presses = 0;
    for (site, host) in SITES {
        for route in core_routes(site) {
            let is = &route.registration;
            let post = is.methods == Methods::from_iter([Method::Post]);
            if !post || is.audience != Audience::SignedIn {
                continue;
            }
            presses += 1;
            let path = is.prefix.as_str().replace("{factory}", "acme");
            let path = path.replace("{n}", "7");
            let origin = format!("http://{host}");
            let got = ask(run.port, host, "POST", &path, &[("origin", &origin)]).await;
            hold_sign_in(&got, &path);
        }
    }
    assert_eq!(presses, 8);
    for page in followed() {
        for method in ["HEAD", "POST", "PUT"] {
            let got = ask(run.port, page.host, method, &page.path, &[]).await;
            assert!(matches!(got.status, 200 | 303 | 401), "{}", page.path);
            if method != "HEAD" {
                hold_sign_in(&got, &page.path);
            }
        }
    }
    let person = [("cookie", on(&cookies, LANDING))];
    let got = ask(run.port, LANDING, "HEAD", "/factory/acme", &person).await;
    assert_eq!(got.status, 404);
    assert_eq!(calls(&run, before), [], "nothing was asked of industry");
    run.stop().await;
}

/// A public page drawn for nobody: the bar of who is signed out, as
/// industry's (`CORE_MENU`, crates/workshop/src/web.rs lines 1277 to 1327),
/// with no other factory's name, no person and no press.
#[tokio::test]
async fn a_public_page_for_nobody_names_no_other_factory() {
    let (run, cookies) = signed_in().await;
    says(&run, "acme", "yes");
    says(&run, "beta", "no");
    let got = run.get(LANDING, "/factory/acme", None).await;
    assert_eq!(got.status, 200);
    let bar: Vec<&str> = got
        .body
        .split("class=\"shell-nav-btn\" href=\"")
        .skip(1)
        .map(|rest| rest.split('"').next().expect("an address"))
        .collect();
    assert_eq!(bar, ["/", "/chat"]);
    assert!(
        got.body
            .contains("<a class=\"shell-signin\" href=\"/signin\">Sign in</a>")
    );
    assert!(got.body.contains("id=\"shell-user\"></span>"));
    for word in ["beta", "person-1", "signout", "<form", "<button"] {
        assert!(!got.body.contains(word), "{word}: {}", got.body);
    }
    let person = Some(on(&cookies, LANDING));
    let got = run.get(LANDING, "/factory/acme", person).await;
    for word in ["/factory/acme/releases", "person-1"] {
        assert!(got.body.contains(word), "{word}: {}", got.body);
    }
    run.stop().await;
}

/// The shell's bar of a page, whole.
fn bar(got: &Got) -> &str {
    let (_, rest) = got
        .body
        .split_once("<nav class=\"shell-nav\"")
        .expect("a bar");
    rest.split_once("</nav>").expect("its end").0
}

/// The bar names the factories the person may read and no other, on every page:
/// those that industry gives them, whom each question names. Where it is still
/// finding out, or gives no answer, the page says that some may be missing. It
/// names a factory's own page all the same.
#[tokio::test]
async fn the_bar_names_the_factories_the_person_may_read() {
    const OPEN: &str = "waiting 00000000000000bb";
    let (run, cookies) = signed_in().await;
    let person = Some(on(&cookies, LANDING));
    says(&run, "acme", "yes");
    let few = "Industry is still finding out which factories you may read. \
               What is missing comes by itself.";
    let quiet = Answer::problem(503, "not-now", "not now").odd();
    let cases = [
        (known(&["acme", "beta"]), true, true, false),
        (known(&["acme"]), true, false, false),
        (known(&[]), false, false, false),
        (known(&["acme"]).seen(OPEN), true, false, true),
        (known(&[]).seen(OPEN), false, false, true),
        (quiet, false, false, true),
        (
            known(&["acme", "beta"]).says_no_rights(),
            false,
            false,
            true,
        ),
    ];
    for (answer, acme, beta, waits) in cases {
        run.fake().record("GET", "/v1/known", answer);
        for path in ["/", "/room", "/factory/acme"] {
            // Of its own factory the page waits for no list. Without one it is
            // not known whether there is such a factory.
            let own = path == "/factory/acme";
            if own && !acme {
                continue;
            }
            let before = run.fake().requests().len();
            let got = run.get(LANDING, path, person).await;
            assert_eq!(got.status, 200, "{path}");
            let names = |f: &str| bar(&got).contains(&format!("\"/factory/{f}\""));
            assert_eq!((names("acme"), names("beta")), (acme, beta), "{path}");
            assert_eq!(got.body.contains("beta"), beta, "{path}: {}", got.body);
            assert_eq!(got.body.contains(few), waits, "{path}: {}", got.body);
            assert!(!bar(&got).contains("Releases"), "{path}: {}", bar(&got));
            let me = Some(handle('a'));
            let asked = calls(&run, before);
            assert!(asked.iter().all(|(_, who)| *who == me), "{asked:?}");
            let of = |wanted: &str| asked.iter().filter(|(p, _)| p == wanted).count();
            assert_eq!((of("/v1/known"), of("/v1/annexes")), (1, 1), "{path}");
            let gate = asked.iter().filter(|(p, _)| p.contains("/reads/"));
            assert_eq!(gate.count(), usize::from(own), "{path}: {asked:?}");
        }
    }
    // Their sign-in is over at the provider: nobody, at once and from then on.
    run.fake().record("GET", "/v1/known", signed_out());
    hold_sign_in(&run.get(LANDING, "/room", person).await, "/room");
    hold_sign_in(&run.get(LANDING, "/room", person).await, "/room");
    run.stop().await;
}

/// An open stream ends once the right to read has, at its regular look: for
/// nobody when the repository is public no more, for a person when they may
/// not read it, when nobody can say, and when their sign-in is over. Those who
/// may read on do.
#[tokio::test]
async fn a_live_stream_ends_with_the_right_to_read() {
    let names = ["shut", "lost", "doubt", "left", "stays"];
    let run = Run::with(&names).await;
    let repos: serde_json::Map<_, _> = names
        .map(|name| (name.to_owned(), json!(format!("example/{name}"))))
        .into_iter()
        .collect();
    let known = json!({"factories": names, "repos": repos, "endpoints": []});
    run.fake().record("GET", "/v1/known", Answer::json(&known));
    let quiet = Answer::bytes(200, "text/event-stream", ": hello\n\n").left_open();
    run.fake().record("GET", "/v1/live", quiet);
    for name in names {
        says(&run, name, "yes");
    }
    run.signs_in("person-1", &handle('a'));
    let one = run.sign_in(LANDING).await;
    run.signs_in("person-2", &handle('b'));
    let two = run.sign_in(LANDING).await;
    let open = async |name: &str, cookie: Option<&str>| {
        open_stream(run.port, &format!("/factory/{name}/live"), cookie).await
    };
    let mut shut = open("shut", None).await;
    let mut lost = open("lost", Some(&one)).await;
    let mut doubt = open("doubt", Some(&one)).await;
    let mut left = open("left", Some(&two)).await;
    let mut stays = open("stays", None).await;
    let mut reader = open("stays", Some(&one)).await;
    says(&run, "shut", "no");
    says(&run, "lost", "no");
    says(&run, "doubt", "unsure");
    run.fake()
        .record("GET", "/v1/people/reads/left", signed_out());
    let all = tokio::join!(
        ends(&mut shut),
        ends(&mut lost),
        ends(&mut doubt),
        ends(&mut left),
        ends(&mut stays),
        ends(&mut reader),
    );
    assert_eq!(all, (true, true, true, true, false, false));
    assert!(!run.is_in(LANDING, &two).await);
    assert!(run.is_in(LANDING, &one).await);
    // The program waits at its stop for a stream that is open.
    drop((stays, reader));
    run.stop().await;
}

/// The landing page's stream ends when industry says that the sign-in is over.
/// It follows no repository, so a right to one, or a doubt about it, is nothing
/// to it, and where there is no factory nothing is asked.
#[tokio::test]
async fn the_landing_page_s_stream_ends_with_the_sign_in() {
    let run = Run::with(&["acme", "beta"]).await;
    run.is_quiet();
    says(&run, "acme", "yes");
    let path = "/v1/people/reads/acme";
    run.signs_in("person-1", &handle('a'));
    let cookie = run.sign_in(LANDING).await;
    let mut open = Vec::new();
    for _ in 0..6 {
        open.push(open_stream(run.port, "/live", Some(&cookie)).await);
    }
    for word in ["no", "unsure"] {
        says(&run, "acme", word);
        assert!(!ends(&mut open[0]).await, "{word}");
    }
    // Six open pages of one person ask as one.
    let before = heard(&run, path);
    tokio::time::sleep(Duration::from_secs(6)).await;
    let asked = heard(&run, path) - before;
    assert!((1..=2).contains(&asked), "{asked}");
    run.fake().record("GET", path, signed_out());
    for s in &mut open {
        assert!(ends(s).await);
    }
    assert!(!run.is_in(LANDING, &cookie).await);
    assert_eq!(heard(&run, "/v1/people/reads/beta"), 0);
    run.stop().await;
}

/// An open stream of a factory ends when industry no longer knows its
/// repository, as at any other doubt, and also when the right was sure before.
#[tokio::test]
async fn a_stream_ends_when_the_repository_is_not_known_any_more() {
    let (run, cookies) = signed_in().await;
    run.is_quiet();
    let me = Some(on(&cookies, LANDING));
    says(&run, "acme", "yes");
    says(&run, "beta", "yes");
    let mut lost = open_stream(run.port, "/factory/acme/live", me).await;
    let mut stays = open_stream(run.port, "/factory/beta/live", me).await;
    says(&run, "acme", "unsure");
    let both = tokio::join!(ends(&mut lost), ends(&mut stays));
    assert_eq!(both, (true, false));
    drop(stays);
    run.stop().await;
}

/// How often the fake has heard `path`.
fn heard(run: &Run, path: &str) -> usize {
    let calls = run.fake().requests().into_iter();
    calls.filter(|c| c.path == path).count()
}

/// The gate's question waits for no place: it goes out while the reads of
/// open pages have every one. Those are of eight logins, since one may have
/// sixteen reads at once.
#[tokio::test]
async fn the_gate_asks_while_no_read_has_a_place() {
    const PLACES: usize = 128;
    let run = Run::start().await;
    run.is_quiet();
    let mut cookies = Vec::new();
    for (n, digit) in ('1'..='9').enumerate() {
        run.signs_in(&format!("person-{n}"), &handle(digit));
        cookies.push(run.sign_in(LANDING).await);
    }
    says(&run, "acme", "unsure");
    let reads = ["status", "known", "usage", "activity", "line"].map(|r| format!("/v1/{r}"));
    for read in &reads {
        run.fake().record("GET", read, Answer::never());
    }
    let out = || reads.iter().map(|read| heard(&run, read)).sum::<usize>();
    let get = |path: &'static str, of: usize| {
        let (port, cookie) = (run.port, cookies[of].clone());
        tokio::spawn(async move {
            ask(port, LANDING, "GET", path, &[("cookie", cookie.as_str())]).await;
        })
    };
    let before = out();
    // Five reads for each page, so each login wants more places than it may have.
    let mut open: Vec<_> = (0..32).map(|n| get("/", n / 4)).collect();
    // Well within the ten seconds of a read, after which places are free.
    let limit = Duration::from_secs(5);
    let full = async {
        while out() < before + PLACES {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::time::timeout(limit, full)
        .await
        .expect("every place is taken");
    let gate = "/v1/people/reads/acme";
    let before = heard(&run, gate);
    open.push(get("/factory/acme", 8));
    let asked = async {
        while heard(&run, gate) == before {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    let asked = tokio::time::timeout(Duration::from_secs(4), asked).await;
    asked.expect("the gate waited for a place");
    for page in open {
        page.abort();
    }
    run.stop().await;
}

/// Who signs out while industry answers nothing at all: a factory's stream ends
/// as soon as one that asks for no right.
#[tokio::test]
async fn a_factory_s_stream_ends_with_its_session_while_industry_is_silent() {
    let run = Run::start().await;
    run.is_quiet();
    let known = json!({"factories": ["acme"], "repos": {"acme": "example/acme"}, "endpoints": []});
    run.fake().record("GET", "/v1/known", Answer::json(&known));
    says(&run, "acme", "yes");
    let cookie = run.sign_in(LANDING).await;
    let me = Some(cookie.as_str());
    let mut one = open_stream(run.port, "/factory/acme/live", me).await;
    let mut whole = open_stream(run.port, "/live", me).await;
    let asks = "/v1/people/reads/acme";
    for path in ["/v1/known", "/v1/usage", asks] {
        run.fake().record("GET", path, Answer::never());
    }
    // The stream's next question is under way.
    let before = heard(&run, asks);
    until(asks, || heard(&run, asks) != before).await;
    run.sign_out(LANDING, &cookie).await;
    let both = tokio::join!(ends(&mut one), ends(&mut whole));
    assert_eq!(both, (true, true));
    run.stop().await;
}

/// A visitor on a public factory's page where all places of visitors are taken: a
/// 503 with a sentence that is true of a page that asks again by itself, and the
/// stream when one is free. A person who is signed in has a place meanwhile.
#[tokio::test]
async fn a_visitor_s_numbers_wait_for_a_place() {
    super::many_files();
    let run = Run::by(serde_json::Value::Null).await;
    let repos = json!({"acme": "example/acme"});
    let known = json!({"factories": ["acme"], "repos": repos, "endpoints": []});
    run.fake().record("GET", "/v1/known", Answer::json(&known));
    run.is_quiet();
    says(&run, "acme", "yes");
    let path = "/factory/acme/live";
    let mut open = Vec::new();
    // Their address is not known, so the last quarter of 64 is not for them.
    for _ in 0..48 {
        open.push(open_stream(run.port, path, None).await);
    }
    let more = || run.get(LANDING, path, None);
    let got = tokio::time::timeout(Duration::from_secs(5), more()).await;
    let got = got.expect("one more was opened");
    assert_eq!(got.status, 503, "{}", got.body);
    let why = "\"All live places for visitors are taken just now. Who signs in has places of their own.\"";
    assert!(got.body.contains(why), "{}", got.body);
    run.signs_in("person-1", &handle('a'));
    let person = run.sign_in(LANDING).await;
    let of_theirs = open_stream(run.port, path, Some(&person)).await;
    open.pop();
    for _ in 0..200 {
        let got = tokio::time::timeout(Duration::from_millis(100), more()).await;
        if got.is_err() {
            drop((open, of_theirs));
            return run.stop().await;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("no place came free");
}

/// A large page of a public factory has a place until it has left: a visitor who
/// reads none of 160 gets no other one, and everybody else goes on.
#[tokio::test]
async fn a_visitors_large_page_has_a_place_until_it_has_left() {
    const PAGE: &str = "/factory/acme/releases.json";
    super::many_files();
    let (run, cookies) = signed_in().await;
    says(&run, "acme", "yes");
    let body = recorded("factory releases.json");
    let mut body: Value = serde_json::from_str(body["body"].as_str().expect("a body")).unwrap();
    let one = body["view"]["current"].clone();
    body["view"]["later"] = json!(vec![one; 12_000]);
    let large = Answer::json(&body);
    run.fake().record("GET", "/v1/f/acme/releases", large);

    let one = from_proxy("192.0.2.1");
    let mut unread = Vec::new();
    for n in 0..160 {
        let mut s = TcpStream::connect(("127.0.0.1", run.port)).await.unwrap();
        let mut head = format!("GET {PAGE} HTTP/1.1\r\nHost: {LANDING}\r\n");
        for (name, value) in one {
            head += &format!("{name}: {value}\r\n");
        }
        s.write_all((head + "\r\n").as_bytes()).await.unwrap();
        let mut got = [0; 15];
        s.read_exact(&mut got).await.unwrap();
        assert_eq!(&got, b"HTTP/1.1 200 OK", "large page {n} of one visitor");
        unread.push(s);
    }
    // One with a body is told at once, and does not wait for a place.
    let asked = Instant::now();
    let full = ask_with(run.port, (LANDING, "GET", PAGE), &one, "x").await;
    assert!(
        asked.elapsed() < Duration::from_secs(20),
        "a request with a body waited for a place"
    );
    let why = "a visitor with 160 large pages unread got one more";
    assert_eq!(full.status, 429, "{why}");
    assert!(full.body.contains("from your network"), "{}", full.body);
    assert_eq!(full.header("retry-after"), Some("2"));
    // A small page needs none, so the same visitor still gets one.
    let small = "/factory/acme/milestones.json";
    let got = ask_with(run.port, (LANDING, "GET", small), &one, "x").await;
    assert_eq!(
        got.status, 200,
        "a small page waited for a place of a large one"
    );
    assert!(got.body.len() < 65_536, "{}", got.body.len());

    let other = from_proxy("192.0.2.2");
    let got = ask(run.port, LANDING, "GET", PAGE, &other).await;
    assert_eq!(got.status, 200, "{}", got.body);
    assert!(got.body.len() > 1 << 20, "{}", got.body.len());
    let cookie = on(&cookies, LANDING);
    let [address, word] = one;
    let person = [("cookie", cookie), address, word];
    let got = ask(run.port, LANDING, "GET", PAGE, &person).await;
    assert_eq!(got.status, 200, "{}", got.body);
    // One that waits for a place comes when another has left.
    let goes = async {
        tokio::time::sleep(Duration::from_millis(500)).await;
        unread.truncate(100);
        Instant::now()
    };
    let comes = async {
        let got = ask(run.port, LANDING, "GET", PAGE, &one).await;
        (got.status, Instant::now())
    };
    let ((status, came), went) = tokio::join!(comes, goes);
    assert_eq!(status, 200, "a large page did not wait for a place");
    assert!(came > went, "it had a place that nobody gave back");
    drop(unread);
    run.stop().await;
}

/// Visitors who read nothing hold the whole share of one address, and then every place.
/// Who is signed in behind that address has their page at once each time, and on each
/// site the largest file that pages need: a browser does not ask again for a script that
/// it was refused.
#[tokio::test]
async fn no_visitor_holds_up_the_files_of_somebody_signed_in() {
    // As the scripts of each site import it.
    const FILE: &str = "/vendor/tehas/host/fun/kit/vendor/solid.js";
    super::many_files();
    let (run, cookies) = signed_in().await;
    says(&run, "acme", "yes");
    let mut unread = Vec::new();
    for (n, places) in [160, 160, 160, 160, 160, 64].into_iter().enumerate() {
        let address = format!("192.0.2.{}", n + 1);
        let with = from_proxy(&address);
        unread.extend(unread_files(run.port, FILE, &with, places).await);
        // A share is taken after the first address, and all places after the last.
        let status = match n {
            0 => 429,
            5 => 503,
            _ => continue,
        };
        let visitor = from_proxy("192.0.2.1");
        let got = ask_with(run.port, (LANDING, "GET", FILE), &visitor, "x").await;
        assert_eq!(
            got.status,
            status,
            "a visitor asked beside {}",
            unread.len()
        );
        let mut asks = vec![(LANDING, "/factory/acme")];
        asks.extend(SITES.map(|(_, host)| (host, FILE)));
        for (host, path) in asks {
            let [address, word] = visitor;
            let person = [("cookie", on(&cookies, host)), address, word];
            let asked = Instant::now();
            let got = ask(run.port, host, "GET", path, &person).await;
            let what = format!("{path} of {host} for a person beside {}", unread.len());
            assert_eq!(got.status, 200, "{what}");
            assert!(asked.elapsed() < Duration::from_secs(10), "{what} waited");
        }
    }
    // Who only says that they are signed in is a visitor: by a cookie that is made up,
    // or by one whose session has ended.
    let landing = on(&cookies, LANDING);
    let (name, id) = landing.split_once('=').expect("a cookie");
    let made_up = format!("{name}={}", "0".repeat(id.len()));
    run.sign_out(LANDING, landing).await;
    for cookie in [made_up.as_str(), landing] {
        let [address, word] = from_proxy("192.0.2.1");
        let with = [("cookie", cookie), address, word];
        let got = ask_with(run.port, (LANDING, "GET", FILE), &with, "x").await;
        assert_eq!(got.status, 503, "a file for nobody's cookie");
    }
    drop(unread);
    run.stop().await;
}

/// `many` connections that asked for `file` of the landing site with these headers and
/// read no more than the first line of its answer.
async fn unread_files(port: u16, file: &str, with: &[(&str, &str)], many: usize) -> Vec<TcpStream> {
    let mut head = format!("GET {file} HTTP/1.1\r\nHost: {LANDING}\r\n");
    for (name, value) in with {
        head += &format!("{name}: {value}\r\n");
    }
    head += "\r\n";
    let mut unread = Vec::new();
    for n in 0..many {
        // Small, so that the file does not go whole into what the system keeps.
        let socket = TcpSocket::new_v4().unwrap();
        socket.set_recv_buffer_size(4096).unwrap();
        let mut s = socket.connect(([127, 0, 0, 1], port).into()).await.unwrap();
        s.write_all(head.as_bytes()).await.unwrap();
        let mut got = [0; 15];
        s.read_exact(&mut got).await.unwrap();
        assert_eq!(&got, b"HTTP/1.1 200 OK", "file {n} with {with:?}");
        unread.push(s);
    }
    unread
}

/// Somebody signed in who reads none of 64 large files gets no other one until one of
/// them has left. Another person behind the same address, and a visitor there, go on.
#[tokio::test]
async fn a_persons_large_files_hold_up_nobody_else() {
    const FILE: &str = "/vendor/tehas/host/fun/kit/vendor/solid.js";
    super::many_files();
    let (run, cookies) = signed_in().await;
    run.signs_in("person-2", &handle('b'));
    let other = run.sign_in(LANDING).await;
    let [address, word] = from_proxy("192.0.2.1");
    let first = [("cookie", on(&cookies, LANDING)), address, word];
    let second = [("cookie", other.as_str()), address, word];
    let mut unread = unread_files(run.port, FILE, &first, 64).await;
    let full = ask_with(run.port, (LANDING, "GET", FILE), &first, "x").await;
    assert_eq!(full.status, 429, "a person had a 65th file at once");
    assert!(full.body.contains("by you"), "{}", full.body);
    for with in [&second[..], &[address, word]] {
        let got = ask_with(run.port, (LANDING, "GET", FILE), with, "x").await;
        assert_eq!(got.status, 200, "a person's files held up another");
    }
    let goes = async {
        tokio::time::sleep(Duration::from_millis(500)).await;
        unread.pop();
        Instant::now()
    };
    let comes = async {
        let got = ask(run.port, LANDING, "GET", FILE, &first).await;
        (got.status, Instant::now())
    };
    let ((status, came), went) = tokio::join!(comes, goes);
    assert_eq!(status, 200, "a person's file did not wait for a place");
    assert!(came > went, "it had a place that nobody gave back");
    drop(unread);
    run.stop().await;
}
