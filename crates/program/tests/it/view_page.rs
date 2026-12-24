//! The page of a view a plugin opens as a page, `/v/<annex>/<view>`, and the
//! bar's links to it: industry's tests of the two (`web/view_lists.rs`),
//! asked of the program over the made-up industry, and the program's own
//! rules beside them: nobody who is not signed in learns anything here, and
//! an answer that does not come opens nothing.

use std::time::Duration;

use serde_json::{Value, json};
use tehas_interface_fake_industry::Answer;
use tehas_interface_pages::{assets, pages};
use tehas_interface_views::annex_view::scope;

use super::views::{
    ANNEX, Got, LANDING, PLUGIN, Seated, TestDir, copy_in_manifest, fixture, version,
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
fn on_for(factories: &[&str]) -> Answer {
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
/// site's own, which the landing site and the factories' sites may frame.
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
        ["default-src 'self'; connect-src 'none'; \
          frame-ancestors http://industry.example http://acme.example"]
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
        Answer::problem(503, "not-now", "not now"),
        Answer::never(),
    ];
    (seated, cookie, shut)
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

/// `?factory=` answers for a factory the person may not read, or of which
/// nobody can say, as for a name nobody knows, to the byte and in both forms
/// of the 404, after the same calls (tehas-app/tehas-interface#142).
#[tokio::test]
async fn a_factory_the_person_may_not_read_is_none_at_all() {
    let d = TestDir::new("s2-query");
    let (seated, cookie, shut) = one_of_two(&d).await;
    let with = [("cookie", cookie.as_str())];
    let api = "/v/green/main?factory=acme-api";
    assert_eq!(seated.get(LANDING, api, &with).await.status, 200);
    for answer in shut {
        seated.fake.record("GET", SECOND, answer);
        for (view, says) in [("main", "Not found.\n"), ("main.json", NO_NAME)] {
            let mut told = Vec::new();
            for factory in ["acme-api", "ghost"] {
                let before = seated.fake.requests().len();
                let path = format!("/v/green/{view}?factory={factory}");
                let got = seated.get(LANDING, &path, &with).await;
                assert_eq!((got.status, got.text().as_str()), (404, says), "{path}");
                let mut headers = got.headers.clone();
                headers.retain(|(name, _)| name != "date");
                let calls = seated.fake.requests().into_iter().skip(before);
                let mut calls: Vec<String> = calls.map(|c| c.path).collect();
                calls.sort();
                told.push((headers, calls));
            }
            assert_eq!(told[0], told[1]);
        }
    }
    seated.stop().await;
}

/// The bar has no link to a view's page for a factory the person may not
/// read, and the label of the other tells of none left out
/// (tehas-app/tehas-interface#142).
#[tokio::test]
async fn the_bar_links_no_view_for_a_factory_the_person_may_not_read() {
    let d = TestDir::new("s2-links");
    let (seated, cookie, shut) = one_of_two(&d).await;
    let with = [("cookie", cookie.as_str())];
    let web = "/v/green/main?factory=acme-web";
    let got = seated.get(LANDING, "/room", &with).await;
    assert_eq!(links(&got.text()).len(), 2, "{}", got.text());
    for answer in shut {
        seated.fake.record("GET", SECOND, answer);
        let got = seated.get(LANDING, "/room", &with).await;
        assert_eq!(links(&got.text()), [link("Room", web, false)]);
        assert!(!got.text().contains("acme-api"), "{}", got.text());
    }
    seated.stop().await;
}

/// Industry refuses the read, or answers without the factories: no view, no
/// link and no page, and the other pages stand.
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
        (Answer::problem(503, "not-now", "not now"), "refused"),
    ] {
        seated.fake.record("GET", "/v1/annexes", answer);
        for path in ["/v/green/main", "/v/green/main?factory=acme"] {
            not_found(&seated.get(LANDING, path, &with).await, why);
        }
        let got = seated.get(LANDING, "/", &with).await;
        assert_eq!(got.status, 200, "{why}");
        assert_eq!(links(&got.text()), [], "{why}");
        assert!(!got.text().contains("tehas-plugin-view"), "{why}");
    }
    seated.stop().await;
}

/// A view its manifest does not open as a page is framed in the bar and has
/// no page.
#[tokio::test]
async fn a_view_that_is_not_a_page_has_no_route() {
    let d = TestDir::new("y3-dock");
    copy_in_manifest(d.path(), MIXED);
    let seated = Seated::start(d.path()).await;
    let cookie = seated.sign_in("good").await;
    let with = [("cookie", cookie.as_str())];
    let got = seated.get(LANDING, "/", &with).await;
    assert_eq!(got.text().matches("shell-nav-view").count(), 1);
    assert!(got.text().contains("view=\"second\""), "{}", got.text());
    for path in ["/v/green/second", "/v/green/second?factory=acme"] {
        not_found(&seated.get(LANDING, path, &with).await, path);
    }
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
