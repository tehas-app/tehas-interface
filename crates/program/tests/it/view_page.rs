//! The page of a view a plugin opens as a page, `/v/<annex>/<view>`, and the
//! bar's links to it: industry's tests of the two (`web/view_lists.rs`),
//! asked of the program over the made-up industry, and the program's own
//! rules beside them: nobody who is not signed in learns anything here, and
//! an answer that does not come opens nothing.

use std::time::Duration;

use serde_json::{Value, json};
use tehas_interface_fake_industry::Answer;
use tehas_interface_pages::routes::{Site, core_routes};
use tehas_interface_pages::{assets, pages};
use tehas_interface_routes::{Method, Methods};
use tehas_interface_views::annex_view::scope;

use super::through_industry::{CHAT, HOST};
use super::views::{
    ANNEX, Got, LANDING, PINNED, PLUGIN, Seated, TestDir, copy_in_manifest, fixture, version,
};

/// `main` opens as a page, and `second` in the dock.
const MIXED: &[u8] = br#"{"label":"Room","views":[{"id":"main","entry":"dist/view/index.html","open":"page","order":450},{"id":"second","entry":"dist/view/second.html","open":"dock"}]}"#;
/// The one view opens as a page.
pub(super) const PAGE_VIEW: &[u8] = br#"{"label":"Room","views":[{"id":"main","entry":"dist/view/index.html","open":"page","order":450}]}"#;
/// The 404 of a path with a segment that ends in `.json`.
const NO_NAME: &str = "{\"type\":\"urn:tehas:industry:not-found\",\
    \"title\":\"There is nothing here by that name.\",\"status\":404}";
/// The view site of [`ANNEX`], as `hello` and endpoint 30 name it.
const ORIGIN: &str = "http://green-view.example";

/// Endpoint 30's answer, the annex on for `factories`.
pub(super) fn on_for(factories: &[&str]) -> Answer {
    let mut answer: Value = fixture("annexes.json");
    answer["annexes"][0]["factories"] = json!(factories);
    Answer::json(&answer)
}

/// Industry's page policy, word for word from its source as it was copied
/// here, and its words for the frames.
fn industrys_policy() -> String {
    let source = include_str!("../../../pages/tests/fixtures/industry/web.rs.txt");
    let (_, rest) = source.split_once("\nconst POLICY: &str = \"").expect("it");
    let (policy, _) = rest.split_once("\";").expect("its end");
    let policy: String = policy.split("\\\n").map(str::trim_start).collect();
    assert!(source.contains(r#"format!("{POLICY}; frame-src {}", paths.join(" "))"#));
    policy
}

fn not_found(got: &Got, why: &str) {
    assert_eq!(got.status, 404, "{why}: {}", got.text());
    assert_eq!(got.text(), "Not found.\n", "{why}");
}

/// The bar's links to a view's page: the label, the address, and whether it
/// is the page the person is on. Each says which annex it is of.
fn links(html: &str) -> Vec<(String, String, bool)> {
    let bar = html
        .split_once("<nav class=\"shell-nav\"")
        .expect("a bar")
        .1;
    let bar = bar.split_once("</nav>").expect("its end").0;
    let link = |a: &str| {
        let (tag, rest) = a.split_once('>')?;
        let href = tag.split_once("href=\"")?.1.strip_suffix('"')?;
        let label = rest.split_once("</a>")?.0;
        let to_view = href.starts_with("/v/");
        to_view.then(|| {
            let of = " <small class=\"shell-nav-of\">from green</small>";
            let label = label.strip_suffix(of).expect("the annex's name");
            (
                label.to_owned(),
                href.to_owned(),
                tag.contains("aria-current"),
            )
        })
    };
    bar.split("<a ").filter_map(link).collect()
}

fn link(label: &str, href: &str, current: bool) -> (String, String, bool) {
    (label.to_owned(), href.to_owned(), current)
}

/// One frame the size of the page, told the factory it was opened for when
/// the annex is on for it, and nothing of the person.
#[tokio::test]
async fn a_page_view_has_its_own_route_with_one_frame_told_its_factory() {
    let d = TestDir::new("y3-page");
    copy_in_manifest(d.path(), PAGE_VIEW);
    let known = ["acme-web", "acme-api"];
    // The annex is on for one factory that the program does not know.
    let seated = Seated::with(d.path(), &known, on_for(&["acme-web", "elsewhere"])).await;
    let cookie = seated.sign_in("good").await;
    let with = [("cookie", cookie.as_str())];
    let v = version(PAGE_VIEW);
    let got = seated
        .get(LANDING, "/v/green/main?factory=acme-web", &with)
        .await;
    assert_eq!(got.status, 200, "{}", got.text());
    let html = got.text();
    let element = |part: &str| {
        format!(
            "<tehas-plugin-view class=\"plugin-page-view\" name=\"{PLUGIN}\" \
             src=\"{ORIGIN}/_v/{v}/plugin/{PLUGIN}/dist/view/index.html\" data-annex=\"{ANNEX}\" \
             view=\"main\" theme=\"{}\" locale=\"{}\"{part} aria-label=\"Room\"></tehas-plugin-view>",
            pages::VIEW_THEME,
            pages::VIEW_LOCALE
        )
    };
    assert_eq!(
        html.matches(&element(" part=\"acme-web\"")).count(),
        1,
        "{html}"
    );
    assert_eq!(html.matches("<tehas-plugin-view").count(), 1, "{html}");
    for script in [assets::PLUGIN_VIEW_JS, assets::SHELL_RELAY_WIRE_JS] {
        assert!(html.contains(script), "{script}: {html}");
    }
    let session = cookie.split_once('=').expect("a cookie").1;
    assert!(!html.contains(session), "the session is in the page");
    assert_eq!(got.header("set-cookie"), None);
    // With no factory named, the element is told none.
    let got = seated.get(LANDING, "/v/green/main", &with).await;
    assert_eq!(got.status, 200, "{}", got.text());
    assert!(got.text().contains(&element("")), "{}", got.text());
    // Not on for it, not known to the program, known to nobody, and empty:
    // one answer, so it tells nobody which. Nor does the case of a name, or
    // an escape, find one.
    let mut answers = Vec::new();
    for factory in [
        "acme-api",
        "elsewhere",
        "ghost",
        "",
        "ACME-WEB",
        "acme%2Dweb",
    ] {
        let path = format!("/v/green/main?factory={factory}");
        let got = seated.get(LANDING, &path, &with).await;
        not_found(&got, &path);
        let mut headers = got.headers.clone();
        headers.retain(|(name, _)| name != "date");
        answers.push(headers);
    }
    assert!(answers.iter().all(|a| *a == answers[0]), "{answers:?}");
    for path in [
        "/v/green/wall",
        "/v/green/Main",
        "/v/green/m%61in",
        "/v/other/main",
        "/v/green/main/more",
        "/v/green/main/",
        "/v/green/",
        "/v/green",
    ] {
        not_found(&seated.get(LANDING, path, &with).await, path);
    }
    let post = seated.ask(LANDING, "POST", "/v/green/main", &with).await;
    not_found(&post, "a press");
    seated.stop().await;
}

/// The page may be framed by nobody, and frames the plugin's versioned path
/// alone: industry's policy word for word. The file it frames keeps the view
/// site's own, which the landing site alone may frame.
#[tokio::test]
async fn the_page_has_industrys_policy_word_for_word() {
    let d = TestDir::new("y3-policy");
    copy_in_manifest(d.path(), MIXED);
    let seated = Seated::start(d.path()).await;
    let cookie = seated.sign_in("good").await;
    let with = [("cookie", cookie.as_str())];
    let industrys = industrys_policy();
    assert!(
        industrys.ends_with("; frame-ancestors 'none'"),
        "{industrys}"
    );
    let v = version(MIXED);
    let framing = format!("{industrys}; frame-src {ORIGIN}/_v/{v}/plugin/{PLUGIN}/");
    assert_eq!(
        scope(ORIGIN, &v, PLUGIN),
        format!("{ORIGIN}/_v/{v}/plugin/{PLUGIN}/")
    );
    let policies = |got: &Got| -> Vec<String> {
        let named = |(name, _): &&(String, String)| name == "content-security-policy";
        let all = got.headers.iter().filter(named);
        all.map(|(_, value)| value.clone()).collect()
    };
    let page = "/v/green/main?factory=acme";
    let got = seated.get(LANDING, page, &with).await;
    assert_eq!(got.status, 200, "{}", got.text());
    assert_eq!(policies(&got), [framing.as_str()]);
    // The dock's view is in the bar and the page's in the page; one plugin,
    // so one path, and the scripts load once.
    let html = got.text();
    assert_eq!(html.matches("<tehas-plugin-view").count(), 2, "{html}");
    let script = format!("src=\"{}\"", assets::PLUGIN_VIEW_JS);
    assert_eq!(html.matches(&script).count(), 1, "{html}");
    let file = format!("/_v/{v}/plugin/{PLUGIN}/dist/view/index.html");
    let got = seated.get("green-view.example", &file, &[]).await;
    assert_eq!(
        policies(&got),
        [
            "default-src 'self' http://green-view.example; connect-src 'none'; \
          frame-ancestors http://industry.example; \
          form-action 'none'; base-uri 'none'"
        ]
    );
    seated.stop().await;
    // With no view in the bar but one that opens as a page, the other pages
    // frame nothing.
    let d = TestDir::new("y3-policy-plain");
    copy_in_manifest(d.path(), PAGE_VIEW);
    let seated = Seated::start(d.path()).await;
    let cookie = seated.sign_in("good").await;
    let with = [("cookie", cookie.as_str())];
    let got = seated.get(LANDING, "/", &with).await;
    assert_eq!(policies(&got), [industrys.as_str()]);
    let got = seated.get(LANDING, "/v/green/main", &with).await;
    let v = version(PAGE_VIEW);
    let framing = format!("{industrys}; frame-src {ORIGIN}/_v/{v}/plugin/{PLUGIN}/");
    assert_eq!(policies(&got), [framing.as_str()]);
    seated.stop().await;
}

/// The manifest of Obeya's room, which opens as a page.
const ROOM_VIEW: &[u8] =
    br#"{"label":"Room","views":[{"id":"room","entry":"dist/view/index.html","open":"page"}]}"#;

/// The copy with `manifest`, as the one of annex `annex`.
fn copy_in_as(dir: &std::path::Path, manifest: &'static [u8], annex: &str) {
    copy_in_manifest(dir, manifest);
    for end in ["", ".set.json"] {
        let at = |name: &str| dir.join(format!("{name}{end}"));
        std::fs::rename(at(ANNEX), at(annex)).unwrap();
    }
    // The set names the annex it is of.
    for set in [format!("{annex}/vouched.json"), format!("{annex}.set.json")] {
        let set = dir.join(set);
        let text = std::fs::read_to_string(&set).unwrap();
        std::fs::write(&set, text.replace(ANNEX, annex)).unwrap();
    }
}

/// A link opens Obeya's room at one ticket or at the milestones, by the fragment of
/// the frame's address, and at its front for any other place, of which nothing is
/// in the page. Another annex's view is told no place.
#[tokio::test]
async fn a_link_opens_obeyas_room_at_a_ticket_or_at_the_milestones() {
    let d = TestDir::new("room-at");
    copy_in_as(d.path(), ROOM_VIEW, "obeya");
    let mut answer: Value = fixture("annexes.json");
    answer["annexes"][0]["name"] = json!("obeya");
    answer["annexes"][0]["factories"] = json!(["acme-web"]);
    let seated = Seated::with(d.path(), &["acme-web"], Answer::json(&answer)).await;
    let cookie = seated.sign_in("good").await;
    let with = [("cookie", cookie.as_str())];
    let mut policies = Vec::new();
    for (at, place) in [
        ("", "/"),
        ("&at=ticket-431", "/t/431?view=ticket"),
        ("&at=milestones", "/?view=milestones"),
        ("&at=milestones&at=ticket-431", "/?view=milestones"),
        ("&at=ticket-0", "/"),
        ("&at=", "/"),
        ("&at=commands-zzz", "/"),
        ("&at=//zzz.example/", "/"),
        ("&at=ticket-431%22%3E%3Czzz", "/"),
    ] {
        let path = format!("/v/obeya/room?factory=acme-web{at}");
        let got = seated.get(LANDING, &path, &with).await;
        assert_eq!(got.status, 200, "{path}: {}", got.text());
        let html = got.text();
        let element = html.split_once("<tehas-plugin-view").expect("a frame").1;
        let src = element.split_once(" src=\"").expect("its address").1;
        let src = src.split_once('"').expect("its end").0;
        let (file, fragment) = src.split_once('#').expect("a place");
        assert!(file.ends_with("/dist/view/index.html"), "{path}: {src}");
        assert_eq!(fragment, place, "{path}");
        assert!(element.contains(" part=\"acme-web\""), "{path}: {html}");
        assert!(!html.contains("zzz"), "{path}: {html}");
        policies.push(got.header("content-security-policy").map(str::to_owned));
    }
    assert!(policies[0].is_some());
    assert!(policies.iter().all(|p| *p == policies[0]), "{policies:?}");
    seated.stop().await;

    let d = TestDir::new("other-at");
    copy_in_manifest(d.path(), PAGE_VIEW);
    let seated = Seated::with(d.path(), &["acme-web"], on_for(&["acme-web"])).await;
    let cookie = seated.sign_in("good").await;
    let path = "/v/green/main?factory=acme-web&at=ticket-431";
    let got = seated
        .get(LANDING, path, &[("cookie", cookie.as_str())])
        .await;
    assert_eq!(got.status, 200, "{}", got.text());
    assert!(
        got.text().contains("/dist/view/index.html\""),
        "{}",
        got.text()
    );
    seated.stop().await;
}

/// A person who is not signed in lands at the place their link named, once they
/// are: the sign-in keeps the link's whole path on this site.
#[tokio::test]
async fn a_link_to_a_ticket_outlives_a_sign_in_on_the_way() {
    let d = TestDir::new("room-back");
    copy_in_as(d.path(), ROOM_VIEW, "obeya");
    let mut answer: Value = fixture("annexes.json");
    answer["annexes"][0]["name"] = json!("obeya");
    answer["annexes"][0]["factories"] = json!(["acme-web"]);
    let seated = Seated::with(d.path(), &["acme-web"], Answer::json(&answer)).await;
    let link = "/v/obeya/room?factory=acme-web&at=ticket-431";
    let got = seated.get(LANDING, link, &[]).await;
    let html = got.text();
    let href = html
        .split_once("href=\"/auth/signin?back=")
        .expect("a way in")
        .1;
    let href = format!(
        "/auth/signin?back={}",
        href.split_once('"').expect("its end").0
    );
    let (cookie, to) = seated.sign_in_by(&href, "good").await;
    let to = to.strip_prefix(&format!("http://{LANDING}"));
    assert_eq!(to, Some(link));
    let got = seated
        .get(LANDING, link, &[("cookie", cookie.as_str())])
        .await;
    assert_eq!(got.status, 200, "{}", got.text());
    assert!(
        got.text().contains("#/t/431?view=ticket\""),
        "{}",
        got.text()
    );
    // The query of a view's page alone is kept, and one that no way back takes is
    // left out, with the page's path still in it.
    let long = format!("/v/obeya/room?factory=acme-web&at={}", "x".repeat(600));
    for (asked, back) in [
        ("/factory/ghost?at=ticket-431", "%2Ffactory%2Fghost"),
        (long.as_str(), "%2Fv%2Fobeya%2Froom"),
        ("/v/obeya/room", "%2Fv%2Fobeya%2Froom"),
    ] {
        let html = seated.get(LANDING, asked, &[]).await.text();
        let href = format!("href=\"/auth/signin?back={back}\"");
        assert!(html.contains(&href), "{asked}: {html}");
    }
    seated.stop().await;
}

/// A factory's row on the landing page links Obeya's room where that opens for
/// the factory, and in no other state: the annex is off for it or for nobody that
/// may read it, its view is not given, is of another tag or opens in the dock. No
/// address of Obeya's own takes its place, and another annex's view has no such
/// link.
#[tokio::test]
async fn a_factorys_row_links_obeyas_room_where_it_opens() {
    const ROOM: &str = "/v/obeya/room?factory=acme-web";
    const VIEW: &[u8] = ROOM_VIEW;
    const DOCK: &[u8] =
        br#"{"label":"Room","views":[{"id":"room","entry":"dist/view/index.html","open":"dock"}]}"#;
    const LABEL: &[u8] =
        br#"{"label":"Chat","views":[{"id":"room","entry":"dist/view/index.html","open":"page"}]}"#;
    let known = ["acme-web", "acme-api"];
    let first = &known[..1];
    for (why, view, annex, pin, on, may, linked) in [
        (
            "it opens",
            Some(VIEW),
            "obeya",
            PINNED,
            first,
            &known[..],
            true,
        ),
        (
            "it is off",
            Some(VIEW),
            "obeya",
            PINNED,
            &known[1..],
            &known,
            false,
        ),
        (
            "may not read",
            Some(VIEW),
            "obeya",
            PINNED,
            first,
            &known[1..],
            false,
        ),
        (
            "a label of the core's",
            Some(LABEL),
            "obeya",
            PINNED,
            first,
            &known,
            true,
        ),
        ("not given", None, "obeya", PINNED, first, &known, false),
        (
            "another tag",
            Some(VIEW),
            "obeya",
            "v9.9.9",
            first,
            &known,
            false,
        ),
        (
            "in the dock",
            Some(DOCK),
            "obeya",
            PINNED,
            first,
            &known,
            false,
        ),
        (
            "another annex",
            Some(VIEW),
            "green",
            PINNED,
            first,
            &known,
            false,
        ),
    ] {
        let d = TestDir::new("row-room");
        if let Some(view) = view {
            copy_in_as(d.path(), view, annex);
        }
        let mut answer: Value = fixture("annexes.json");
        let one = &mut answer["annexes"][0];
        one["name"] = json!(annex);
        one["origin"] = json!("http://old.example");
        one["factories"] = json!(on);
        one["pinned"] = json!(pin);
        if annex == "obeya" {
            one["page"] = json!("/f/{factory}/");
        }
        let seated = Seated::with(d.path(), &known, Answer::json(&answer)).await;
        let read = super::through_industry::known(may);
        seated.fake.record("GET", "/v1/known", read);
        for f in known.iter().filter(|f| !may.contains(f)) {
            let no = Answer::json(&json!({ "reads": "no" }));
            let reads = format!("/v1/people/reads/{f}");
            seated.fake.record("GET", &reads, no);
        }
        let cookie = seated.sign_in("good").await;
        let with = [("cookie", cookie.as_str())];
        let got = seated.get(LANDING, "/", &with).await;
        assert_eq!(got.status, 200, "{why}: {}", got.text());
        let html = got.text();
        let row = html.split_once("<main").expect("a page").1;
        assert!(row.contains("<b>acme-api</b>"), "{why}: {row}");
        let link = format!("<a href=\"{ROOM}\">Obeya</a>");
        assert_eq!(
            row.matches(&link).count(),
            usize::from(linked),
            "{why}: {row}"
        );
        // Where it is off here it is on for the other factory.
        let other = row.matches("/v/obeya/room?factory=acme-api").count();
        assert_eq!(other, usize::from(why == "it is off"), "{why}: {row}");
        assert_eq!(
            row.matches("/v/").count(),
            usize::from(linked) + other,
            "{why}: {row}"
        );
        assert!(!row.contains("old.example"), "{why}: {row}");
        if annex == "obeya" {
            let opens = seated.get(LANDING, ROOM, &with).await;
            assert_eq!(opens.status == 200, linked, "{why}: {}", opens.status);
        }
        seated.stop().await;
    }
}

/// The bar never frames a page view: it links to it once for each factory
/// that both sides name, and has no entry where there is none.
#[tokio::test]
async fn the_bar_links_a_page_view_for_each_factory_it_is_on_for() {
    let d = TestDir::new("y3-links");
    copy_in_manifest(d.path(), PAGE_VIEW);
    let known = ["acme-ops", "acme-web", "acme-api"];
    let seated = Seated::with(d.path(), &known, on_for(&[])).await;
    let cookie = seated.sign_in("good").await;
    let with = [("cookie", cookie.as_str())];
    let (ops, web) = (
        "/v/green/main?factory=acme-ops",
        "/v/green/main?factory=acme-web",
    );
    let several = [
        link("acme-ops · Room", ops, false),
        link("acme-web · Room", web, false),
    ];
    for (on, at, wanted) in [
        (&[][..], "/", vec![]),
        (&["elsewhere"], "/", vec![]),
        (
            &["acme-web", "acme-ops", "elsewhere"],
            "/",
            several.to_vec(),
        ),
        (&["acme-web", "acme-ops"], "/v/green/main", several.to_vec()),
        (&["acme-web"], "/", vec![link("Room", web, false)]),
        (&["acme-web"], "/room", vec![link("Room", web, false)]),
        (&["acme-web"], web, vec![link("Room", web, true)]),
    ] {
        seated.fake.record("GET", "/v1/annexes", on_for(on));
        let got = seated.get(LANDING, at, &with).await;
        assert_eq!(got.status, 200, "{on:?} {at}");
        assert_eq!(links(&got.text()), wanted, "{on:?} {at}");
        assert!(!got.text().contains("shell-nav-view"), "{on:?} {at}");
    }
    seated.stop().await;
}

/// The program with a view that is on for two factories, of which the person
/// may read the first; the cookie of their session; and the answers of
/// industry by which they may not read the second.
async fn one_of_two(d: &TestDir) -> (Seated, String, [Answer; 4]) {
    copy_in_manifest(d.path(), PAGE_VIEW);
    let known = ["acme-web", "acme-api"];
    let seated = Seated::with(d.path(), &known, on_for(&known)).await;
    let cookie = seated.sign_in("good").await;
    let word = |word: &str| Answer::json(&json!({ "reads": word }));
    let shut = [
        word("no"),
        word("unsure"),
        Answer::problem(503, "not-now", "not now").odd(),
        Answer::never(),
    ];
    (seated, cookie, shut)
}

/// Industry gives the person the first of [`one_of_two`] and no other.
fn gives_the_first_alone(seated: &Seated) {
    let known = super::through_industry::known(&["acme-web"]);
    seated.fake.record("GET", "/v1/known", known);
    let annexes = on_for(&["acme-web"]);
    seated.fake.record("GET", "/v1/annexes", annexes);
}

/// The read of the second of [`one_of_two`].
const SECOND: &str = "/v1/people/reads/acme-api";

/// The page of a view, with no factory named or with one the person may read,
/// has the name of one they may not read nowhere (tehas-app/tehas-interface#142).
#[tokio::test]
async fn the_page_of_a_view_names_no_factory_the_person_may_not_read() {
    let d = TestDir::new("s2-page");
    let (seated, cookie, shut) = one_of_two(&d).await;
    let with = [("cookie", cookie.as_str())];
    gives_the_first_alone(&seated);
    for answer in shut {
        seated.fake.record("GET", SECOND, answer);
        for (path, part) in [
            ("/v/green/main", None),
            ("/v/green/main?factory=acme-web", Some(" part=\"acme-web\"")),
        ] {
            let got = seated.get(LANDING, path, &with).await;
            assert_eq!(got.status, 200, "{path}");
            let html = got.text();
            assert!(!html.contains("acme-api"), "{path}: {html}");
            let element = html.split("<tehas-plugin-view").nth(1).expect("a view");
            let element = element.split_once('>').expect("its end").0;
            match part {
                None => assert!(!element.contains("part="), "{element}"),
                Some(part) => assert!(element.contains(part), "{element}"),
            }
        }
    }
    seated.stop().await;
}

/// `?factory=` answers for a factory the person may not read as for a name
/// nobody knows, to the byte, in both forms of the 404 and after the same calls
/// (tehas-app/tehas-interface#142). Where industry does not answer, that is the answer.
#[tokio::test]
async fn a_factory_the_person_may_not_read_is_none_at_all() {
    let d = TestDir::new("s2-query");
    let (seated, cookie, [no, unsure, refused, never]) = one_of_two(&d).await;
    let with = [("cookie", cookie.as_str())];
    let api = "/v/green/main?factory=acme-api";
    assert_eq!(seated.get(LANDING, api, &with).await.status, 200);
    seated.fake.record("GET", SECOND, no);
    let ghost = "/v1/people/reads/ghost";
    let none = Answer::json(&json!({ "reads": "none" }));
    seated.fake.record("GET", ghost, none);
    gives_the_first_alone(&seated);
    for (view, says) in [("main", "Not found.\n"), ("main.json", NO_NAME)] {
        let mut told = Vec::new();
        for factory in ["acme-api", "ghost"] {
            let before = seated.fake.requests().len();
            let path = format!("/v/green/{view}?factory={factory}");
            let got = seated.get(LANDING, &path, &with).await;
            assert_eq!((got.status, got.text().as_str()), (404, says), "{path}");
            let mut headers = got.headers.clone();
            headers.retain(|(name, _)| name != "date");
            let calls: Vec<_> = seated.fake.requests().into_iter().skip(before).collect();
            let own = format!("/v1/people/reads/{factory}");
            assert_eq!(calls[0].path, own, "{path}");
            let mut rest: Vec<String> = calls[1..].iter().map(|c| c.path.clone()).collect();
            rest.sort();
            told.push((headers, rest));
        }
        assert_eq!(told[0], told[1]);
    }
    // Nor is a doubt about it told, once industry has every word that it waits for.
    for answer in [unsure, refused, never] {
        seated.fake.record("GET", SECOND, answer);
        not_found(&seated.get(LANDING, api, &with).await, api);
    }
    // Where it does not answer at all, that is the answer, whatever view is named.
    // Of a factory that they may read it is known that there is no such view.
    for path in [SECOND, ghost, "/v1/known"] {
        let gone = Answer::problem(503, "not-now", "not now").odd();
        seated.fake.record("GET", path, gone);
    }
    for (view, factory) in [
        ("main", "acme-api"),
        ("main", "ghost"),
        ("none", "acme-api"),
    ] {
        let path = format!("/v/green/{view}?factory={factory}");
        assert_eq!(
            seated.get(LANDING, &path, &with).await.status,
            502,
            "{path}"
        );
    }
    let none = "/v/green/none?factory=acme-web";
    not_found(&seated.get(LANDING, none, &with).await, none);
    seated.stop().await;
}

/// While industry is still finding out what the person may read, the page of a view
/// has one answer for a factory that nobody has a word of or that they may not read,
/// for a name that is none, and for a view that is none: after the same questions and
/// the same time.
#[tokio::test]
async fn a_view_s_page_tells_of_no_name_while_a_right_is_awaited() {
    const OPEN: &str = "waiting 00000000000000bb";
    const KNOWN: Duration = Duration::from_millis(500);
    let d = TestDir::new("y3-awaited");
    let (seated, cookie, shut) = one_of_two(&d).await;
    let with = [("cookie", cookie.as_str())];
    let open = super::through_industry::known(&["acme-web"]).seen(OPEN);
    seated.fake.record("GET", "/v1/known", open.after(KNOWN));
    let none = Answer::json(&json!({ "reads": "none" }));
    seated.fake.record("GET", "/v1/people/reads/ghost", none);
    let mut told = Vec::new();
    for answer in shut {
        seated.fake.record("GET", SECOND, answer);
        for (view, factory) in [
            ("main", "acme-api"),
            ("ghost", "acme-api"),
            ("main", "ghost"),
        ] {
            let before = seated.fake.requests().len();
            let from = std::time::Instant::now();
            let path = format!("/v/green/{view}?factory={factory}");
            let got = seated.get(LANDING, &path, &with).await;
            let took = from.elapsed();
            // The question what they may read, and then the bar's own.
            let least = 2 * KNOWN;
            assert!(took >= least && took < 4 * least, "{path}: {took:?}");
            let text = got.text();
            assert!(
                text.contains("is still being checked. Try again."),
                "{text}"
            );
            let mut headers = got.headers.clone();
            headers.retain(|(name, _)| name != "date");
            let calls = seated.fake.requests().into_iter().skip(before);
            let mut calls: Vec<_> = calls.map(|c| c.path.replace(factory, "~")).collect();
            calls.sort();
            told.push((got.status, headers, text, calls));
        }
    }
    assert_eq!(told[0].0, 502);
    assert!(told.iter().all(|one| *one == told[0]), "{told:?}");
    // A yes opens the page.
    let web = "/v/green/main?factory=acme-web";
    assert_eq!(seated.get(LANDING, web, &with).await.status, 200);
    seated.stop().await;
}

/// The bar has no link to a view's page for a factory the person may not
/// read, and the label of the other tells of none left out
/// (tehas-app/tehas-interface#142).
#[tokio::test]
async fn the_bar_links_no_view_for_a_factory_the_person_may_not_read() {
    let d = TestDir::new("s2-links");
    let (seated, cookie, _) = one_of_two(&d).await;
    let with = [("cookie", cookie.as_str())];
    let web = "/v/green/main?factory=acme-web";
    let got = seated.get(LANDING, "/room", &with).await;
    assert_eq!(links(&got.text()).len(), 2, "{}", got.text());
    // The annex goes on naming both. What the person may read decides alone.
    let known = super::through_industry::known(&["acme-web"]);
    seated.fake.record("GET", "/v1/known", known);
    let got = seated.get(LANDING, "/room", &with).await;
    assert_eq!(links(&got.text()), [link("Room", web, false)]);
    assert!(!got.text().contains("acme-api"), "{}", got.text());
    seated.stop().await;
}

/// Industry refuses the read, or answers without the factories: no view and no
/// link, the page of a view says that industry is not answering and not that
/// there is none, and the other pages stand.
#[tokio::test]
async fn an_answer_that_does_not_come_opens_nothing() {
    let d = TestDir::new("y3-quiet");
    copy_in_manifest(d.path(), MIXED);
    let seated = Seated::start(d.path()).await;
    let cookie = seated.sign_in("good").await;
    let with = [("cookie", cookie.as_str())];
    let mut old: Value = fixture("annexes.json");
    let annex = old["annexes"][0].as_object_mut().expect("an annex");
    annex.remove("factories").expect("the factories");
    for (answer, why) in [
        (Answer::json(&old), "no factories"),
        (Answer::problem(503, "not-now", "not now").odd(), "refused"),
    ] {
        seated.fake.record("GET", "/v1/annexes", answer);
        for path in ["/v/green/main", "/v/green/main?factory=acme"] {
            let got = seated.get(LANDING, path, &with).await;
            assert_eq!(got.status, 503, "{why}: {}", got.text());
            assert!(got.text().contains("industry is not answering"), "{why}");
        }
        let got = seated.get(LANDING, "/", &with).await;
        assert_eq!(got.status, 200, "{why}");
        assert_eq!(links(&got.text()), [], "{why}");
        assert!(!got.text().contains("tehas-plugin-view"), "{why}");
    }
    seated.stop().await;
}

/// A view its manifest does not open as a page is framed in the bar of the landing
/// site, and its page has that one frame, told no factory. A factory in the
/// address finds nothing. It opens for whom the bar draws the view.
#[tokio::test]
async fn a_view_of_the_dock_opens_for_whom_the_bar_draws_it() {
    let d = TestDir::new("y3-dock");
    copy_in_manifest(d.path(), MIXED);
    let seated = Seated::start(d.path()).await;
    let cookie = seated.sign_in("good").await;
    let with = [("cookie", cookie.as_str())];
    let got = seated.get(LANDING, "/", &with).await;
    assert_eq!(got.text().matches("shell-nav-view").count(), 1);
    assert!(got.text().contains("view=\"second\""), "{}", got.text());
    let at = "/v/green/second";
    let got = seated.get(LANDING, at, &with).await;
    assert_eq!(got.status, 200, "{}", got.text());
    let html = got.text();
    let own = html
        .split("<tehas-plugin-view class=\"plugin-page-view\"")
        .collect::<Vec<_>>();
    assert_eq!(own.len(), 2, "{html}");
    let element = own[1].split_once('>').expect("its end").0;
    assert!(element.contains(" view=\"second\""), "{element}");
    assert!(!element.contains(" part="), "{element}");
    let policy = got.header("content-security-policy").expect("a policy");
    let v = version(MIXED);
    let framing = format!("; frame-src {ORIGIN}/_v/{v}/plugin/{PLUGIN}/");
    assert!(policy.ends_with(&framing), "{policy}");
    assert_eq!(policy.matches("frame-src").count(), 1, "{policy}");
    for factory in ["acme", "ghost", ""] {
        let path = format!("{at}?factory={factory}");
        not_found(&seated.get(LANDING, &path, &with).await, &path);
    }
    for host in [CHAT, HOST] {
        let got = seated.get(host, at, &with).await;
        assert_ne!(got.status, 200, "{host}");
        assert!(!got.text().contains("tehas-plugin-view"), "{host}");
    }
    // Who may read none of the factories its annex is on for does not meet it.
    seated.fake.record("GET", "/v1/annexes", on_for(&[]));
    let got = seated.get(LANDING, "/", &with).await.text();
    for word in ["shell-nav-view", "green"] {
        assert!(!got.contains(word), "{word}: {got}");
    }
    let none = seated.get(LANDING, "/v/green/ghost", &with).await;
    let shut = seated.get(LANDING, at, &with).await;
    not_found(&shut, at);
    let but_date = |got: &Got| {
        let mut headers = got.headers.clone();
        headers.retain(|(name, _)| name != "date");
        headers
    };
    assert_eq!(but_date(&shut), but_date(&none));
    // Nor where industry is still finding out which factories those are: that is
    // the answer then, and the same for a name that is none.
    let open = on_for(&[]).seen("waiting 00000000000000bb");
    seated.fake.record("GET", "/v1/annexes", open);
    let mut told = Vec::new();
    for path in [at, "/v/green/ghost"] {
        let got = seated.get(LANDING, path, &with).await;
        assert_eq!(got.status, 502, "{path}: {}", got.text());
        assert!(!got.text().contains("green"), "{path}: {}", got.text());
        told.push((but_date(&got), got.text()));
    }
    assert_eq!(told[0], told[1]);
    seated.stop().await;
}

/// The address of a view's page typed by hand, with no factory in it: it opens for
/// who may read a factory that the annex is on for. For who may read none there is
/// nothing, as at a name that is none, and while industry is still finding out what
/// they may read the answer is that, at both alike.
#[tokio::test]
async fn an_address_typed_by_hand_opens_for_who_may_read_a_factory_of_the_annex() {
    use super::through_industry::known;
    const OPEN: &str = "waiting 00000000000000bb";
    let d = TestDir::new("y3-typed");
    copy_in_manifest(d.path(), PAGE_VIEW);
    let all = ["acme-web", "acme-api"];
    let seated = Seated::with(d.path(), &all, on_for(&all)).await;
    let cookie = seated.sign_in("good").await;
    let with = [("cookie", cookie.as_str())];
    let one = &all[..1];
    let gone = || Answer::problem(503, "not-now", "not now").odd();
    let mut opened = Vec::new();
    for (why, annexes, may, status) in [
        ("one of the two", on_for(one), known(one), 200),
        ("both", on_for(&all), known(&all), 200),
        (
            "one, and more are asked",
            on_for(one).seen(OPEN),
            known(one).seen(OPEN),
            200,
        ),
        ("none", on_for(&[]), known(&[]), 404),
        ("another", on_for(&[]), known(one), 404),
        (
            "none, whatever the annex says",
            on_for(one),
            known(&[]),
            404,
        ),
        (
            "a factory with no chat",
            on_for(&["elsewhere"]),
            known(&["elsewhere"]),
            404,
        ),
        (
            "still asked",
            on_for(&[]).seen(OPEN),
            known(&[]).seen(OPEN),
            502,
        ),
        (
            "the annexes still asked",
            on_for(&[]).seen(OPEN),
            known(one),
            502,
        ),
        (
            "the factories still asked",
            on_for(one),
            known(&[]).seen(OPEN),
            502,
        ),
        ("the factories not said", on_for(one), gone(), 502),
    ] {
        seated.fake.record("GET", "/v1/annexes", annexes);
        seated.fake.record("GET", "/v1/known", may);
        let mut told = Vec::new();
        for path in ["/v/green/main", "/v/green/ghost", "/v/ghost/main"] {
            let got = seated.get(LANDING, path, &with).await;
            let mut headers = got.headers.clone();
            headers.retain(|(name, _)| name != "date");
            told.push((got.status, headers, got.text()));
        }
        assert_eq!(told[0].0, status, "{why}: {}", told[0].2);
        assert_eq!(told[1], told[2], "{why}");
        if status == 200 {
            assert_ne!(told[1].0, 200, "{why}");
        } else {
            assert_eq!(told[0], told[1], "{why}");
        }
        // With a factory in the address a name that is no view is none, or has the
        // answer that the view has while it cannot be opened yet.
        let [there, ghost] = ["main", "ghost"].map(|v| format!("/v/green/{v}?factory=acme-web"));
        let there = seated.get(LANDING, &there, &with).await;
        let ghost = seated.get(LANDING, &ghost, &with).await;
        if there.status == 200 {
            opened.push(why);
            not_found(&ghost, why);
        } else {
            let told = [&there, &ghost].map(|got| (got.status, got.text()));
            assert_eq!(told[0], told[1], "{why}");
        }
        // The landing page shows the way to it, or there is none.
        let landing = seated.get(LANDING, "/room", &with).await;
        let shown = !links(&landing.text()).is_empty();
        assert_eq!(shown, status == 200, "{why}: {}", landing.text());
        // A visitor is asked to sign in, whichever it is.
        let bare = seated.get(LANDING, "/v/green/main", &[]).await;
        let ghost = seated.get(LANDING, "/v/green/ghost", &[]).await;
        assert_eq!(bare.status, ghost.status, "{why}");
        assert_eq!(
            bare.text().replace("green%2Fmain", "green%2Fghost"),
            ghost.text(),
            "{why}"
        );
        assert!(!bare.text().contains("tehas-plugin-view"), "{why}");
    }
    let named = [
        "one of the two",
        "both",
        "one, and more are asked",
        "none, whatever the annex says",
        "the factories still asked",
        "the factories not said",
    ];
    assert_eq!(opened, named);
    seated.stop().await;
}

/// A view whose label is a word of the core's own pages stands in no bar and has
/// no page.
#[tokio::test]
async fn a_view_the_bar_leaves_out_has_no_page() {
    const TAKEN: &[u8] = br#"{"label":"Releases","views":[{"id":"main","entry":"dist/view/index.html","open":"page"},{"id":"second","entry":"dist/view/second.html","open":"dock"}]}"#;
    let d = TestDir::new("y3-taken");
    copy_in_manifest(d.path(), TAKEN);
    let seated = Seated::start(d.path()).await;
    let cookie = seated.sign_in("good").await;
    let with = [("cookie", cookie.as_str())];
    let got = seated.get(LANDING, "/", &with).await;
    assert!(!got.text().contains("shell-nav-view"), "{}", got.text());
    assert_eq!(links(&got.text()), [], "{}", got.text());
    let at = "/v/green/second";
    for path in [at, "/v/green/main", "/v/green/main?factory=acme"] {
        not_found(&seated.get(LANDING, path, &with).await, path);
    }
    let chat = seated.session_on(CHAT, &cookie).await;
    let got = seated.get(CHAT, "/chat/acme", &[("cookie", &chat)]).await;
    assert!(!got.text().contains(at), "{}", got.text());
    seated.stop().await;
}

/// The chat's page and a ticket's page link a view of the dock where the landing
/// site frames it: they frame nothing and load no script for it. Who the bar draws
/// no view for has no link.
#[tokio::test]
async fn the_bar_of_the_chat_and_of_a_ticket_links_a_view_of_the_dock() {
    let d = TestDir::new("y3-linked");
    copy_in_manifest(d.path(), MIXED);
    let seated = Seated::with(d.path(), &["acme"], on_for(&["acme"])).await;
    seated.fake.record_people("acme");
    let landing = seated.sign_in("good").await;
    let pages = [(CHAT, "/chat/acme"), (HOST, "/ticket/7")];
    let marks = [
        "tehas-plugin-view",
        "shell-said",
        assets::PLUGIN_VIEW_JS,
        assets::SHELL_RELAY_WIRE_JS,
    ];
    let to = format!("http://{LANDING}/v/green/second");
    let entry = format!(
        "<a class=\"shell-nav-btn\" href=\"{to}\">Room · second \
         <small class=\"shell-nav-of\">from green</small></a>"
    );
    for (host, path) in pages {
        let cookie = seated.session_on(host, &landing).await;
        let with = [("cookie", cookie.as_str())];
        seated.fake.record("GET", "/v1/annexes", on_for(&["acme"]));
        let got = seated.get(host, path, &with).await;
        assert_eq!(got.status, 200, "{host}: {}", got.text());
        let html = got.text();
        assert_eq!(html.matches(&entry).count(), 1, "{host}: {html}");
        let page = format!("href=\"http://{LANDING}/v/green/main?factory=acme\"");
        assert_eq!(html.matches(&page).count(), 1, "{host}: {html}");
        for mark in marks {
            assert!(!html.contains(mark), "{host} {mark}: {html}");
        }
        let policy = got.header("content-security-policy").expect("a policy");
        assert_eq!(policy, industrys_policy(), "{host}");
        // A visitor, whom the chat asks for a sign-in, and who may read none
        // of the annex's factories.
        let bare = seated.get(host, path, &[]).await;
        let status = if host == CHAT { 303 } else { 200 };
        assert_eq!(bare.status, status, "{host}: {}", bare.text());
        seated.fake.record("GET", "/v1/annexes", on_for(&[]));
        let none = seated.get(host, path, &with).await;
        assert_eq!(none.status, 200, "{host}: {}", none.text());
        for got in [bare, none] {
            let html = got.text();
            assert!(!html.contains("/v/green"), "{host}: {html}");
            assert!(!html.contains("from green"), "{host}: {html}");
        }
    }
    seated.stop().await;
}

/// No page of the chat's or of a host site frames an annex's view, whatever a
/// plugin declares of it: every path of the two sites that a `GET` has, from the
/// table of the routes, with a person and with nobody, and a view's own address
/// there. A page that comes to the table is under this from then on.
#[tokio::test]
async fn no_page_of_the_chat_s_or_a_host_site_frames_a_view() {
    let d = TestDir::new("y3-no-frame");
    copy_in_manifest(d.path(), MIXED);
    let seated = Seated::with(d.path(), &["acme"], on_for(&["acme"])).await;
    seated.fake.record_people("acme");
    let landing = seated.sign_in("good").await;
    let mut pages = Vec::new();
    for (site, host) in [(Site::Chat, CHAT), (Site::Host, HOST)] {
        let cookie = seated.session_on(host, &landing).await;
        let one = |m: &Methods| m == &Methods::from_iter([Method::Get]);
        let paths = core_routes(site).into_iter().map(|r| r.registration);
        let paths = paths.filter(|r| one(&r.methods) && !r.stream);
        let paths = paths.map(|r| r.prefix.to_string());
        let paths = paths.map(|p| {
            p.replace("{factory}", "acme")
                .replace("{n}", "7")
                .replace("{id}", "1")
        });
        // A name that is not filled in leads to no page, which frames nothing.
        let paths = paths.inspect(|p| assert!(!p.contains('{'), "no value for a name in {p}"));
        let views = ["/v/green/main?factory=acme", "/v/green/second"];
        for path in paths.chain(views.map(str::to_owned)) {
            for with in [&[("cookie", cookie.as_str())][..], &[]] {
                let got = seated.get(host, &path, with).await;
                let html = got.text();
                let at = format!("{host}{path}");
                for mark in ["<tehas-plugin-view", "<iframe", ORIGIN] {
                    assert!(!html.contains(mark), "{at} {mark}: {html}");
                }
                for (name, value) in &got.headers {
                    let framing = value.contains("frame-src") || value.contains(ORIGIN);
                    assert!(!framing, "{at}: {name}: {value}");
                }
                if got.status == 200 && html.contains("<nav class=\"shell-nav\"") {
                    pages.push(at);
                }
            }
        }
    }
    pages.dedup();
    let drawn = ["/", "/chat", "/chat/acme", "/acme/ticket/7"].map(|p| format!("{CHAT}{p}"));
    let drawn: Vec<String> = drawn
        .into_iter()
        .chain([format!("{HOST}/ticket/7")])
        .collect();
    assert_eq!(pages, drawn);
    seated.stop().await;
}

/// Nobody signed in gets the sign-in for a view that is there and for one
/// that is not, with nothing of either in it, and industry is not asked.
#[tokio::test]
async fn who_is_not_signed_in_learns_nothing_of_a_view() {
    let d = TestDir::new("y3-nobody");
    copy_in_manifest(d.path(), PAGE_VIEW);
    let seated = Seated::start(d.path()).await;
    let bare = seated.get(LANDING, "/factory/ghost", &[]).await;
    let stale = [("cookie", "industry_session=not-a-session")];
    for path in ["/v/green/main", "/v/green/ghost", "/v/ghost/main"] {
        for query in ["", "?factory=acme", "?factory=ghost"] {
            for with in [&[][..], &stale[..]] {
                let at = format!("{path}{query}");
                let got = seated.get(LANDING, &at, with).await;
                let html = got.text();
                assert_eq!(got.status, bare.status, "{at}");
                assert!(html.contains("href=\"/auth/signin?back="), "{at}: {html}");
                assert!(!html.contains("tehas-plugin-view"), "{at}: {html}");
                assert!(!html.contains(ORIGIN) && !html.contains("Room\""), "{at}");
                assert_eq!(links(&html), [], "{at}");
                let policy = got.header("content-security-policy").unwrap_or_default();
                assert!(!policy.contains("frame-src"), "{at}: {policy}");
            }
        }
    }
    let asked = seated.fake.requests();
    assert!(!asked.iter().any(|a| a.path == "/v1/annexes"), "{asked:?}");
    seated.stop().await;
}

/// The page is there for as long as the session is, with a policy of its own.
/// Before the sign-in and after the sign-out the same address asks for a
/// sign-in, under the policy of every page, which frames nothing.
#[tokio::test]
async fn the_page_is_there_while_the_session_is() {
    let d = TestDir::new("s1-view");
    copy_in_manifest(d.path(), PAGE_VIEW);
    let seated = Seated::start(d.path()).await;
    let page = "/v/green/main?factory=acme";
    let asks = |got: &Got, when: &str| {
        let html = got.text();
        assert!(html.contains("href=\"/auth/signin?back="), "{when}: {html}");
        assert!(!html.contains("tehas-plugin-view"), "{when}: {html}");
        let policy = got.header("content-security-policy");
        assert_eq!(policy, Some(industrys_policy().as_str()), "{when}");
    };
    asks(&seated.get(LANDING, page, &[]).await, "before the sign-in");
    let cookie = seated.sign_in("good").await;
    let with = [("cookie", cookie.as_str())];
    let got = seated.get(LANDING, page, &with).await;
    assert_eq!(got.status, 200, "{}", got.text());
    let v = version(PAGE_VIEW);
    let framing = format!(
        "{}; frame-src {ORIGIN}/_v/{v}/plugin/{PLUGIN}/",
        industrys_policy()
    );
    let policy = got.header("content-security-policy");
    assert_eq!(policy, Some(framing.as_str()));
    let origin = format!("http://{LANDING}");
    let press = [("cookie", cookie.as_str()), ("origin", origin.as_str())];
    let out = seated.ask(LANDING, "POST", "/auth/signout", &press).await;
    assert!(out.status < 400, "{}: {}", out.status, out.text());
    asks(
        &seated.get(LANDING, page, &with).await,
        "after the sign-out",
    );
    seated.stop().await;
}

/// A sign-out while the page is made: the sign-in page goes out in its place.
#[tokio::test]
async fn a_sign_out_while_the_page_is_made_gives_the_sign_in() {
    let d = TestDir::new("y3-page-late");
    copy_in_manifest(d.path(), PAGE_VIEW);
    let seated = Seated::start(d.path()).await;
    let cookie = seated.sign_in("good").await;
    let with = [("cookie", cookie.as_str())];
    let path = "/v/green/main?factory=acme";
    let got = seated.get(LANDING, path, &with).await;
    assert!(
        got.status == 200 && got.text().contains("tehas-plugin-view"),
        "no view"
    );
    let late = on_for(&["acme"]).after(Duration::from_millis(1500));
    seated.fake.record("GET", "/v1/annexes", late);
    let before = seated.fake.arrived("GET", "/v1/annexes");
    let press = [
        ("cookie", cookie.as_str()),
        ("origin", "http://industry.example"),
    ];
    let out = async {
        while seated.fake.arrived("GET", "/v1/annexes") == before {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        seated.ask(LANDING, "POST", "/auth/signout", &press).await
    };
    let both = async { tokio::join!(seated.get(LANDING, path, &with), out) };
    let both = tokio::time::timeout(Duration::from_secs(20), both).await;
    let (got, out) = both.expect("industry was not asked, or no answer came");
    assert_eq!(out.status, 303, "{}", out.text());
    let text = got.text();
    assert!(got.status == 200 && text.contains("href=\"/auth/signin?back="));
    assert!(!text.contains("tehas-plugin-view"), "{text}");
    seated.stop().await;
}

/// The bar over the sign-in's page has no annex's view, framed or linked, while
/// every other page's has.
#[tokio::test]
async fn the_sign_in_s_page_has_no_view() {
    let d = TestDir::new("y3-sign-in");
    copy_in_manifest(d.path(), MIXED);
    let seated = Seated::start(d.path()).await;
    let cookie = seated.sign_in("good").await;
    let with = [("cookie", cookie.as_str())];
    for (path, has) in [("/room", true), ("/signin", false)] {
        let got = seated.get(LANDING, path, &with).await;
        assert_eq!(got.status, 200, "{path}");
        let html = got.text();
        assert_eq!(html.contains("<tehas-plugin-view"), has, "{path}: {html}");
        assert_eq!(!links(&html).is_empty(), has, "{path}: {html}");
    }
    seated.stop().await;
}
