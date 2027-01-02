//! A factory's milestones and releases (tehas-app/tehas-interface#108): the
//! pages and their data, against the recorded answers of the pages' own tests
//! (`route-snapshots.json`) and over the fake industry.

use serde_json::{Value, json};
use tehas_interface_fake_industry::Answer;
use tehas_interface_pages::pages;

use super::sessions::Got;
use super::through_industry::{LANDING, Run, handle, signed_out};
use super::{hold_problem, unmarked};

const TICKETS: &str = "http://industry.example/f/acme/t/";

/// The recorded answer `name`.
pub(super) fn recorded(name: &str) -> Value {
    let all = include_str!("../../../pages/tests/fixtures/route-snapshots.json");
    let all: Vec<Value> = serde_json::from_str(all).expect("the recorded answers");
    let found = all.into_iter().find(|a| a["name"] == name);
    found.unwrap_or_else(|| panic!("nothing is recorded as {name}"))
}

/// What the program says of every answer for a person in place of industry's
/// `no-cache` and its entity tag: nothing of it is kept, by nobody.
pub(super) const OF_ONE: &str = "private, no-store";

/// The recorded `headers` as an answer for a person has them.
pub(super) fn of_one(headers: &mut Vec<(String, String)>) {
    headers.retain(|(name, _)| name != "etag");
    for (name, value) in headers {
        if name == "cache-control" {
            OF_ONE.clone_into(value);
        }
    }
}

/// The status and the headers of the record `name`, its factory and its domain
/// put as the ones here. The entity tag's value is no part of a record.
pub(super) fn hold_as_recorded(got: &Got, name: &str) {
    let record = recorded(name);
    assert_eq!(
        Value::from(got.status),
        record["status"],
        "{name}: {}",
        got.body
    );
    let mut want: Vec<(String, String)> =
        serde_json::from_value(record["headers"].clone()).expect("headers");
    for (_, value) in &mut want {
        *value = value.replace("http://acme-web.example.org", "http://acme.example");
    }
    // That every one of a person's says so is `waiting`'s to hold.
    if got.header("cache-control") == Some(OF_ONE) {
        of_one(&mut want);
    }
    let mut have = got.headers.clone();
    have.retain(|(name, _)| {
        !["date", "content-length", "connection", "transfer-encoding"].contains(&name.as_str())
    });
    for (name, value) in &mut have {
        if name == "etag" {
            assert!(value.len() > 10, "{value}");
            *value = "<set>".to_owned();
        }
    }
    want.sort();
    have.sort();
    assert_eq!(have, want, "{name}");
}

/// The program with acme and beta, acme alone with milestones, and the cookie
/// of person-1 on the landing site.
pub(super) async fn start() -> (Run, String) {
    signed_in(Run::with_milestones(&["acme", "beta"], &["acme"]).await).await
}

/// `run` with acme and beta known, and the cookie of person-1.
pub(super) async fn signed_in(run: Run) -> (Run, String) {
    let known = json!({
        "factories": ["acme", "beta"],
        "repos": {"acme": "example/acme", "beta": "example/beta"},
        "endpoints": [],
    });
    run.fake().record("GET", "/v1/known", Answer::json(&known));
    let yes = Answer::json(&json!({"reads": "yes"}));
    run.fake().record("GET", "/v1/people/reads/beta", yes);
    run.signs_in("person-1", &handle('a'));
    let cookie = run.sign_in(LANDING).await;
    (run, cookie)
}

/// The paths of the calls since the first `before`, and whom each names.
pub(super) fn asked(run: &Run, before: usize) -> Vec<(String, Option<String>)> {
    let calls = run.fake().requests().into_iter().skip(before);
    calls
        .map(|c| {
            let who = c.header("x-industry-person").map(str::to_owned);
            (c.path, who)
        })
        .collect()
}

#[tokio::test]
async fn the_milestones_page_is_as_recorded_under_the_person_s_bar() {
    let (run, cookie) = start().await;
    let path = "/factory/acme/milestones";
    let got = run.get(LANDING, path, Some(&cookie)).await;
    hold_as_recorded(&got, "factory milestones page");
    let main = |html: &str| {
        let from = html.find("<main").expect("the page's own part");
        html[from..html.find("</main>").expect("its end")].to_owned()
    };
    let want = pages::milestones("acme", Some(TICKETS), None);
    assert_eq!(main(&got.body), main(&want));
    assert!(got.body.contains("data-login=\"person-1\""), "{}", got.body);
    for link in [
        "/factory/acme",
        "/factory/beta",
        "/factory/acme/releases?menu",
    ] {
        assert!(got.body.contains(&format!("href=\"{link}\"")), "{link}");
    }
    run.stop().await;
}

/// The dashboard frames it with no sign-in there, so a public repository's is
/// anybody's. It has no bar and names nobody, and only that dashboard may
/// frame it.
#[tokio::test]
async fn the_releases_page_is_as_recorded_for_everybody() {
    let (run, cookie) = start().await;
    let want = pages::releases("acme", Some(TICKETS), None);
    for who in [None, Some(cookie.as_str())] {
        let got = run.get(LANDING, "/factory/acme/releases", who).await;
        hold_as_recorded(&got, "factory releases page");
        assert_eq!(unmarked(&got.body), want);
    }
    run.stop().await;
}

/// The data goes on byte for byte. The call names the person the page is for,
/// or nobody.
#[tokio::test]
async fn the_data_is_what_industry_wrote() {
    let (run, cookie) = start().await;
    for (view, name) in [
        ("milestones", "factory milestones.json"),
        ("releases", "factory releases.json"),
    ] {
        // Spaces and an unknown field: what is read here would lose them.
        let body = recorded(name)["body"].as_str().expect("a body").to_owned();
        let body = body.replacen('{', "{ \"unknown\": 1, ", 1);
        let answer = Answer::bytes(200, "application/json", body.clone());
        let call = format!("/v1/f/acme/{view}");
        run.fake().record("GET", &call, answer);
        for (cookie, person) in [(None, None), (Some(cookie.as_str()), Some(handle('a')))] {
            let before = run.fake().requests().len();
            let path = format!("/factory/acme/{view}.json");
            let got = run.get(LANDING, &path, cookie).await;
            hold_as_recorded(&got, name);
            // Of the milestones somebody who is not signed in gets the fields that
            // are named for them.
            let whole = cookie.is_some() || view == "releases";
            assert_eq!(got.body == body, whole, "{path}: {}", got.body);
            assert_eq!(got.body.contains("unknown"), whole, "{path}");
            let reads = ("/v1/people/reads/acme".to_owned(), person.clone());
            assert_eq!(
                asked(&run, before),
                [reads, (call.clone(), person)],
                "{path}"
            );
        }
    }
    run.stop().await;
}

/// A refusal of industry's goes on with its status and its words. What says
/// nothing for the page is the quiet line.
#[tokio::test]
async fn a_refusal_goes_on_as_it_is() {
    let (run, cookie) = start().await;
    for view in ["milestones", "releases"] {
        let call = format!("/v1/f/acme/{view}");
        let path = format!("/factory/acme/{view}.json");
        for status in [403, 404, 409, 503] {
            let body =
                format!("{{\"title\": \"No {status}.\", \"status\": {status}, \"more\": 1}}");
            let answer = Answer::bytes(status, "application/problem+json", body.clone());
            run.fake().record("GET", &call, answer.odd());
            let got = run.get(LANDING, &path, Some(&cookie)).await;
            assert_eq!((got.status, got.body.as_str()), (status, body.as_str()));
            assert_eq!(got.header("content-type"), Some("application/problem+json"));
            assert_eq!(got.header("cache-control"), Some(OF_ONE));
        }
        for answer in [
            Answer::bytes(500, "text/plain", "a reason that is no page's").odd(),
            Answer::bytes(404, "text/html", "<p>a page</p>").odd(),
            Answer::bytes(200, "application/json", "{"),
        ] {
            run.fake().record("GET", &call, answer);
            let got = run.get(LANDING, &path, Some(&cookie)).await;
            hold_problem(
                &got.line(),
                503,
                "not-answering",
                "industry is not answering",
            );
        }
    }
    run.fake()
        .record("GET", "/v1/f/acme/milestones", signed_out());
    let path = "/factory/acme/milestones.json";
    let got = run.get(LANDING, path, Some(&cookie)).await;
    assert_eq!(got.status, 401);
    assert!(!run.is_in(LANDING, &cookie).await, "the login goes on");
    run.stop().await;
}

/// A page needs no answer but who may read it: with everything else quiet it is
/// drawn, and has no address for its tickets.
#[tokio::test]
async fn a_page_is_drawn_while_industry_is_quiet() {
    let (run, cookie) = start().await;
    for quiet in ["/v1/known", "/v1/annexes"] {
        let answer = Answer::bytes(503, "text/plain", "").odd();
        run.fake().record("GET", quiet, answer);
    }
    for view in ["milestones", "releases"] {
        let path = format!("/factory/acme/{view}");
        let got = run.get(LANDING, &path, Some(&cookie)).await;
        assert_eq!(got.status, 200, "{path}: {}", got.body);
        assert!(
            got.body.contains("data-tickets=\"\""),
            "{path}: {}",
            got.body
        );
    }
    run.stop().await;
}

/// A factory with no milestones has none of the four, and neither has a name
/// that is no factory. Industry is not asked for them.
#[tokio::test]
async fn a_factory_without_milestones_has_no_such_page() {
    let (run, cookie) = start().await;
    for name in ["beta", "none"] {
        for view in ["milestones", "releases"] {
            let before = run.fake().requests().len();
            let path = format!("/factory/{name}/{view}");
            let got = run.get(LANDING, &path, Some(&cookie)).await;
            assert_eq!(
                (got.status, got.body.as_str()),
                (404, "Not found.\n"),
                "{path}"
            );
            let got = run
                .get(LANDING, &format!("{path}.json"), Some(&cookie))
                .await;
            hold_as_recorded(&got, "factory milestones.json empty name");
            let view = format!("/v1/f/{name}/{view}");
            let asked = asked(&run, before);
            assert!(asked.iter().all(|(path, _)| *path != view), "{asked:?}");
        }
    }
    run.stop().await;
}

/// A factory whose dashboard has no address of its own: nobody frames its releases, so
/// the address for that is none, and the one that the row links has them.
#[tokio::test]
async fn releases_need_no_dashboard_where_nobody_frames_them() {
    let run = Run::with_milestones(&["acme", "beta"], &["acme", "beta"]).await;
    run.signs_in("person-1", &handle('a'));
    let cookie = run.sign_in(LANDING).await;
    let known = super::through_industry::known(&["acme", "beta"]);
    run.fake().record("GET", "/v1/known", known);
    let yes = Answer::json(&json!({"reads": "yes"}));
    run.fake().record("GET", "/v1/people/reads/beta", yes);
    for (path, status) in [
        ("/factory/beta/releases", 404),
        ("/factory/beta/releases?menu", 200),
    ] {
        let got = run.get(LANDING, path, Some(&cookie)).await;
        assert_eq!(got.status, status, "{path}: {}", got.body);
        assert!(!got.body.contains("Dashboard"), "{path}: {}", got.body);
    }
    run.stop().await;
}

/// Who has to sign in on the way to the releases comes back to the address they asked
/// for: with the menu where it asked for that, and of any other query to the path alone.
#[tokio::test]
async fn the_sign_in_leads_back_to_the_releases_with_their_menu() {
    for (asked, leads) in [
        ("?menu", "?menu"),
        ("?a=b&menu&c", "?menu"),
        ("?menus", ""),
        ("?a=b", ""),
        ("", ""),
    ] {
        let run = Run::with_milestones(&["acme", "beta"], &["acme"]).await;
        run.signs_in("person-1", &handle('a'));
        let reads = |word: &str| {
            let answer = Answer::json(&json!({"reads": word}));
            run.fake().record("GET", "/v1/people/reads/acme", answer);
        };
        reads("no");
        let path = "/factory/acme/releases";
        let card = run.get(LANDING, &format!("{path}{asked}"), None).await;
        let (_, way) = card
            .body
            .split_once("href=\"/auth/signin?back=")
            .expect("the card");
        let way = way.split('"').next().expect("its way");
        let got = run
            .get(LANDING, &format!("/auth/signin?back={way}"), None)
            .await;
        assert_eq!(got.status, 303, "{asked}: {}", got.body);
        let link = run.last("/v1/people/link");
        let state = link["state"].as_str().expect("a state").to_owned();
        let nonce = got.cookie(tehas_interface_auth::NONCE);
        let back = run
            .come_back(LANDING, "made-up-code", &(state, nonce))
            .await;
        let to = back.header("location").expect("the way back").to_owned();
        assert_eq!(to, format!("http://{LANDING}{path}{leads}"), "{asked}");
        reads("yes");
        let cookie = back.cookie(tehas_interface_auth::COOKIE);
        let page = run
            .get(LANDING, &format!("{path}{leads}"), Some(&cookie))
            .await;
        assert_eq!(page.status, 200, "{asked}: {}", page.body);
        let has_menu = ["shell-nav", "person-1", "/auth/signout"].map(|w| page.body.contains(w));
        assert_eq!(has_menu, [!leads.is_empty(); 3], "{asked}: {}", page.body);
        run.stop().await;
    }
}
