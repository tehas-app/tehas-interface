//! Who may read a factory's pages (tehas-app/tehas-interface#142): every
//! route that follows the factory's repository, on every site, for each kind
//! of visitor. The cases are those of industry's read gate, tehas-industry
//! v2.2.1-rc.1, `crates/workshop/tests/page_readers.rs`, and what is expected
//! is read from its source, by file and line.

use std::collections::BTreeSet;
use std::time::Duration;

use serde_json::{Value, json};
use tehas_interface_auth::NONCE;
use tehas_interface_fake_industry::Answer;
use tehas_interface_pages::routes::{Handler, Site, core_routes};
use tehas_interface_routes::{Audience, Method, Methods};

use super::sessions::{Got, ask, hold_refusal, state_in};
use super::through_industry::{CHAT, HOST, LANDING, Run, ends, handle, open_stream, signed_out};
use super::until;

const SITES: [(Site, &str); 3] = [
    (Site::Landing, LANDING),
    (Site::Chat, CHAT),
    (Site::Host, HOST),
];

/// The sentence and the kind of a 403: crates/workshop-sync/src/obeya/says.rs
/// lines 13 and 29, in the shape of crates/site/src/lib.rs lines 86 to 105,
/// as crates/workshop/src/web/reader.rs line 214 answers it.
const NOT_A_READER: &str = "{\"type\":\"urn:tehas:industry:not-a-reader\",\
    \"title\":\"Your account cannot read this factory's repository.\",\"status\":403}";
/// The 401 of data for nobody: crates/workshop/src/web.rs line 3223, its kind
/// of crates/site/src/lib.rs line 112.
const SIGN_IN_FIRST: &str =
    "{\"type\":\"urn:tehas:industry:sign-in\",\"title\":\"sign in first\",\"status\":401}";
/// The program's own sentence, since call 27 brings none of industry's.
const UNSURE: &str = "What your account may do could not be checked. Try again.";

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

    /// Whether a signed-in person alone gets it, public or not: `asker` in
    /// crates/workshop/src/web.rs lines 4533 to 4538.
    fn wants_person(&self) -> bool {
        matches!(self.handler, Handler::TicketJson | Handler::TicketEvents)
    }
}

/// Every one of them, by the route table alone.
fn followed() -> Vec<Followed> {
    let mut all = Vec::new();
    for (site, host) in SITES {
        for route in core_routes(site) {
            let is = &route.registration;
            if is.audience == Audience::FollowsRepository {
                let path = is.prefix.as_str().replace("{factory}", "acme");
                all.push(Followed {
                    host,
                    path: path.replace("{n}", "7"),
                    handler: route.handler,
                });
            }
        }
    }
    assert_eq!(all.len(), 22, "a new one is held here by itself");
    all
}

/// The program with acme and beta, whose names and repositories industry
/// knows, and a person signed in on each site.
async fn signed_in() -> (Run, Vec<(&'static str, String)>) {
    let run = Run::with(&["acme", "beta"]).await;
    let known = json!({
        "factories": ["acme", "beta"],
        "repos": {"acme": "example/acme", "beta": "example/beta"},
        "endpoints": [],
    });
    run.fake().record("GET", "/v1/known", Answer::json(&known));
    let second = "event: second\ndata: {}\n\n";
    let live = Answer::bytes(200, "text/event-stream", second);
    run.fake().record("GET", "/v1/live", live);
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

/// The calls since the first `before`: the path, and whom each names.
fn calls(run: &Run, before: usize) -> Vec<(String, Option<String>)> {
    let calls = run.fake().requests().into_iter().skip(before);
    calls
        .map(|c| {
            let who = c.header("x-industry-person").map(str::to_owned);
            (c.path, who)
        })
        .collect()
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

/// What stands behind the gate: a page, the way to the chat's site, or the 501
/// of a page that waits (`waiting.rs` has those). It is no answer of the
/// sign-in's or of the gate's.
fn hold_through(got: &Got, page: &Followed) {
    let at = format!("{}{}", page.host, page.path);
    assert!(!matches!(got.status, 401 | 403), "{at}: {}", got.body);
    assert!(!got.body.contains(UNSURE), "{at}: {}", got.body);
    assert!(!got.body.contains("/auth/signin?back="), "{at}");
    let to = got.header("location").unwrap_or_default();
    assert!(!to.contains("/auth/"), "{at}: {to}");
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

/// Nobody signed in: a public repository's page, and else the ordinary
/// sign-in, which is one and the same whatever the reason. Industry is asked
/// once, for nobody, and before the answer nothing else is.
#[tokio::test]
async fn nobody_signed_in_reads_what_is_public_and_learns_nothing_else() {
    let (run, _) = signed_in().await;
    for page in followed() {
        let at = format!("{}{}", page.host, page.path);
        says(&run, "acme", "no");
        let private = run.get(page.host, &page.path, None).await;
        hold_sign_in(&private, &at);
        let quiet = Answer::bytes(500, "text/plain", "x");
        let odd = Answer::json(&json!({"reads": "yes", "until": 1}));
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
/// does not give.
#[tokio::test]
async fn a_signed_in_person_reads_what_they_may() {
    let (mut run, cookies) = signed_in().await;
    let me = Some(handle('a'));
    let reads = ("/v1/people/reads/acme".to_owned(), me);
    let known = ("/v1/known".to_owned(), None);
    for page in followed() {
        let at = format!("{}{}", page.host, page.path);
        let cookie = Some(on(&cookies, page.host));
        for word in ["yes", "no", "unsure", "yes"] {
            says(&run, "acme", word);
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
                    assert_eq!(asked, [reads.clone(), known.clone()], "{at}");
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

/// The kinds of name industry may be unsure of: a factory whose repository it
/// knows, one that its greeting names and its list has no repository for, and a
/// name it does not know. The first two are in doubt, on every route. The last
/// has no rule, and the page itself answers a signed-in person. For nobody
/// signed in all are the ordinary sign-in. A plain no is a no all the same.
#[tokio::test]
async fn only_a_name_industry_does_not_know_is_the_page_s_to_answer() {
    let (run, cookies) = signed_in().await;
    let person = Some(on(&cookies, LANDING));
    for (path, status) in [("/factory/none", 404), ("/factory/none/live", 404)] {
        let got = run.get(LANDING, path, person).await;
        assert_eq!((got.status, got.body.as_str()), (status, "Not found.\n"));
        hold_sign_in(&run.get(LANDING, path, None).await, path);
    }
    let got = run.get(LANDING, "/factory/none/releases", person).await;
    assert_eq!((got.status, got.body.as_str()), (404, "Not found.\n"));

    says(&run, "acme", "unsure");
    for repos in [json!({"acme": "example/acme"}), json!({})] {
        let known = json!({"factories": ["acme"], "repos": repos, "endpoints": []});
        run.fake().record("GET", "/v1/known", Answer::json(&known));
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
    }
    says(&run, "acme", "no");
    let got = run.get(LANDING, "/factory/acme", person).await;
    assert_eq!(got.status, 403);

    says(&run, "acme", "unsure");
    let down = Answer::bytes(500, "text/plain", "x");
    run.fake().record("GET", "/v1/known", down);
    for path in ["/factory/acme", "/factory/none"] {
        let got = run.get(LANDING, path, person).await;
        hold_refusal(&got, 502, UNSURE);
    }
    run.stop().await;
}

/// A factory that industry knows and has no repository for has nothing here: each
/// route says so to whoever is signed in, in the words of a path that names
/// nothing, and nobody meets the sign-in. As long as anything speaks for a
/// repository, or industry does not say, it is in doubt.
#[tokio::test]
async fn a_factory_with_no_repository_has_nothing_here() {
    let (run, cookies) = signed_in().await;
    says(&run, "bare", "unsure");
    let knows = |factories: Value, repos: Value| {
        let known = json!({"factories": factories, "repos": repos, "endpoints": []});
        run.fake().record("GET", "/v1/known", Answer::json(&known));
    };
    let two = json!({"acme": "example/acme", "beta": "example/beta"});
    let mut asked = 0;
    for page in followed() {
        let Some(path) = page.of("bare") else {
            continue;
        };
        asked += 1;
        let person = Some(on(&cookies, page.host));
        knows(json!(["acme", "bare", "beta"]), two.clone());
        let got = run.get(page.host, &path, person).await;
        assert_eq!(got.status, 404, "{path}: {}", got.body);
        let data = path.starts_with("/api/") || path.ends_with(".json");
        if data {
            assert!(got.body.contains("There is nothing here by that name."));
            hold_refusal_headers(&got);
        } else {
            assert_eq!(got.body, "Not found.\n", "{path}");
        }
        hold_sign_in(&run.get(page.host, &path, None).await, &path);

        // It has a repository, and industry cannot tell of it.
        knows(json!(["bare"]), json!({"bare": "example/bare"}));
        let got = run.get(page.host, &path, person).await;
        hold_refusal(&got, 502, UNSURE);
        let down = Answer::bytes(500, "text/plain", "x");
        run.fake().record("GET", "/v1/known", down);
        let got = run.get(page.host, &path, person).await;
        hold_refusal(&got, 502, UNSURE);
    }
    assert!(asked > 5, "only {asked} name a factory in the path");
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
    assert_eq!(bar, ["/", "/signin", "/chat", "/room"]);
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

/// The bar names the factories the person may read and no other, on every
/// page: beta is not in it where industry says no, cannot tell, answers
/// nothing or takes too long, and no label tells of one left out. Industry is asked once for each factory, also for
/// the one whose page it is.
#[tokio::test]
async fn the_bar_names_the_factories_the_person_may_read() {
    let (run, cookies) = signed_in().await;
    let person = Some(on(&cookies, LANDING));
    says(&run, "acme", "yes");
    let word = |word: &str| Answer::json(&json!({ "reads": word }));
    let cases = [
        (word("yes"), true),
        (word("no"), false),
        (word("unsure"), false),
        (Answer::problem(503, "not-now", "not now"), false),
        (Answer::never(), false),
    ];
    for (answer, named) in cases {
        run.fake().record("GET", "/v1/people/reads/beta", answer);
        for path in ["/", "/room", "/factory/acme"] {
            let before = run.fake().requests().len();
            let got = run.get(LANDING, path, person).await;
            assert_eq!(got.status, 200, "{path}");
            assert_eq!(bar(&got).contains("beta"), named, "{path}: {}", bar(&got));
            assert!(bar(&got).contains("\"/factory/acme\""), "{path}");
            let several = bar(&got).contains("acme · Releases");
            assert_eq!(several, named, "{path}: {}", bar(&got));
            let mut asked = calls(&run, before);
            asked.retain(|(path, _)| path.contains("/reads/"));
            asked.sort();
            let each = ["acme", "beta"].map(|f| {
                let path = format!("/v1/people/reads/{f}");
                (path, Some(handle('a')))
            });
            assert_eq!(asked, each, "{path}");
        }
    }
    // Their sign-in is over at the provider: nobody, at once and from then on.
    run.fake()
        .record("GET", "/v1/people/reads/beta", signed_out());
    hold_sign_in(&run.get(LANDING, "/room", person).await, "/room");
    hold_sign_in(&run.get(LANDING, "/room", person).await, "/room");
    run.stop().await;
}

/// Twenty factories, each answered after three tenths of a second, are all in
/// the bar, which one after the other would be six seconds, past its limit.
/// One more that never answers takes no other out and does not hold the page.
#[tokio::test]
async fn a_bar_with_many_factories_asks_for_them_side_by_side() {
    let names: Vec<String> = (1..=21).map(|n| format!("plant-{n:02}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let run = Run::with(&names).await;
    run.signs_in("person-1", &handle('a'));
    let cookie = run.sign_in(LANDING).await;
    let yes = || Answer::json(&json!({"reads": "yes"}));
    let late = Duration::from_millis(300);
    for name in &names {
        let answer = match *name {
            "plant-07" => Answer::never(),
            "plant-08" => yes().after(Duration::from_millis(1200)),
            _ => yes().after(late),
        };
        let path = format!("/v1/people/reads/{name}");
        run.fake().record("GET", &path, answer);
    }
    let before = run.fake().requests().len();
    // The bar's own limit is two seconds, and one call's is ten.
    let limit = Duration::from_secs(3);
    let page = run.get(LANDING, "/room", Some(&cookie));
    let got = tokio::time::timeout(limit, page).await;
    let got = got.expect("a page that waits for one answer");
    for name in &names {
        let link = format!("\"/factory/{name}\"");
        assert_eq!(bar(&got).contains(&link), *name != "plant-07", "{name}");
    }
    let asked = calls(&run, before);
    let reads = asked.iter().filter(|(path, _)| path.contains("/reads/"));
    assert_eq!(reads.count(), names.len());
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
    let repos = json!({"beta": "example/beta"});
    let known = json!({"factories": ["acme", "beta"], "repos": repos, "endpoints": []});
    run.fake().record("GET", "/v1/known", Answer::json(&known));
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

/// Industry cannot say, and does not answer what the program asks then. The page
/// is refused as for any other doubt. An open stream ends, also when the next
/// question would be answered with a plain no.
#[tokio::test]
async fn a_second_question_with_no_answer_is_doubt() {
    let run = Run::with(&["acme", "beta"]).await;
    run.is_quiet();
    let repos = json!({"acme": "example/acme", "beta": "example/beta"});
    let known = json!({"factories": ["acme", "beta"], "repos": repos, "endpoints": []});
    run.fake().record("GET", "/v1/known", Answer::json(&known));
    says(&run, "acme", "yes");
    says(&run, "beta", "yes");
    run.signs_in("person-1", &handle('a'));
    let cookie = run.sign_in(LANDING).await;
    let me = Some(cookie.as_str());
    let mut doubt = open_stream(run.port, "/factory/acme/live", me).await;
    let mut lost = open_stream(run.port, "/factory/beta/live", me).await;
    says(&run, "acme", "unsure");
    says(&run, "beta", "unsure");
    run.fake().record("GET", "/v1/known", Answer::never());
    let before = heard(&run, "/v1/known");
    let page = async {
        let limit = Duration::from_secs(15);
        let page = tokio::time::timeout(limit, run.get(LANDING, "/factory/acme", me)).await;
        let page = page.expect("a page that waits for an answer");
        assert_eq!(page.status, 502);
        assert!(page.body.contains(UNSURE), "{}", page.body);
    };
    let streams = async {
        // Both streams and the page have asked, and one answer is lost for each.
        until("three asks", || heard(&run, "/v1/known") >= before + 3).await;
        run.fake().record("GET", "/v1/known", Answer::json(&known));
        says(&run, "beta", "no");
        // Ten seconds for the lost answer, and `ends` waits for eight.
        tokio::time::sleep(Duration::from_secs(4)).await;
        let both = tokio::join!(ends(&mut doubt), ends(&mut lost));
        assert_eq!(both, (true, true));
    };
    tokio::join!(page, streams);
    run.stop().await;
}

/// The gate's second question waits for no place: it goes out while the reads of
/// open pages have every one.
#[tokio::test]
async fn the_gate_asks_while_no_read_has_a_place() {
    const PLACES: usize = 128;
    let run = Run::start().await;
    run.is_quiet();
    run.signs_in("person-1", &handle('a'));
    let cookie = run.sign_in(LANDING).await;
    says(&run, "acme", "unsure");
    let reads = ["status", "known", "usage", "activity", "line"].map(|r| format!("/v1/{r}"));
    for read in &reads {
        run.fake().record("GET", read, Answer::never());
    }
    let out = || reads.iter().map(|read| heard(&run, read)).sum::<usize>();
    let get = |path: &'static str| {
        let (port, cookie) = (run.port, cookie.clone());
        tokio::spawn(async move {
            ask(port, LANDING, "GET", path, &[("cookie", cookie.as_str())]).await;
        })
    };
    let before = out();
    // Five reads for each page, so these want more places than there are.
    let mut open: Vec<_> = (0..=PLACES / 5).map(|_| get("/")).collect();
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
    let known = heard(&run, "/v1/known");
    open.push(get("/factory/acme"));
    let asked = async {
        while heard(&run, "/v1/known") == known {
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
