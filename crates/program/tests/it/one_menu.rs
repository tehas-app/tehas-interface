//! One menu on every page: the same bar with the same ways in the same order, the
//! person and the way out at one place in it, and nothing of it a second time on the
//! page. Asked of the running program, of one page of each kind.

use tehas_interface_pages::assets::FILES;

use super::through_industry::{CHAT, HOST};
use super::view_page::{PAGE_VIEW, on_for};
use super::views::{ANNEX, Got, LANDING, Seated, TestDir, copy_in_manifest};

/// Who is signed in, as the made-up sign-in names them.
const PERSON: &str = "person-1";

/// The releases as the program's own way leads to them, and as the dashboard frames them.
const RELEASES: &str = "/factory/acme/releases?menu";
const FRAMED: &str = "/factory/acme/releases";

/// An annex's plugin with one view that is a page and one that stands in the menu itself.
const PAGE_AND_MENU: &[u8] = br#"{"label":"Room","views":[{"id":"main","entry":"dist/view/index.html","open":"page","order":450},{"id":"wall","entry":"dist/view/index.html","order":460}]}"#;

/// One page of each kind: its name, its site, and its address.
const PAGES: [(&str, &str, &str); 11] = [
    ("front page", LANDING, "/"),
    ("chat", CHAT, "/chat/acme"),
    ("ticket", CHAT, "/acme/ticket/42"),
    ("ticket on the landing site", LANDING, "/f/acme/t/42"),
    ("ticket on the host site", HOST, "/ticket/42"),
    ("factory", LANDING, "/factory/acme"),
    ("milestones", LANDING, "/factory/acme/milestones"),
    ("releases", LANDING, RELEASES),
    ("room", LANDING, "/room"),
    ("view of an annex", LANDING, "/v/green/main?factory=acme"),
    ("sign-in, signed in", LANDING, "/signin"),
];

/// The pages of one factory, which have the row of its pages.
const OF_ACME: [&str; 6] = [
    "ticket",
    "ticket on the landing site",
    "ticket on the host site",
    "factory",
    "milestones",
    "releases",
];

/// The program with an annex that has a view of its own, and somebody signed in.
async fn seated(d: &TestDir) -> (Seated, String) {
    copy_in_manifest(d.path(), PAGE_VIEW);
    let seated = Seated::with(d.path(), &["acme", "beta"], on_for(&["acme"])).await;
    let cookie = seated.sign_in("good").await;
    (seated, cookie)
}

/// The page at `path` of `site`, opened by whom the landing's `cookie` names. The
/// browser says nothing of itself, as none does on a plain http site.
async fn opened(seated: &Seated, site: &str, path: &str, cookie: &str) -> (Got, String) {
    let own = match site {
        LANDING => cookie.to_owned(),
        _ => seated.session_on(site, cookie).await,
    };
    let got = seated.get(site, path, &[("cookie", &own)]).await;
    (got, own)
}

/// What stands between `from` and the next `to`.
fn between<'a>(html: &'a str, from: &str, to: &str) -> Option<&'a str> {
    Some(html.split_once(from)?.1.split_once(to)?.0)
}

/// The ways of the run that begins with `from`: what each says, and where it leads,
/// without the landing site's own address.
fn ways(html: &str, from: &str) -> Vec<(String, String)> {
    let Some(run) = between(html, from, "</nav>") else {
        return Vec::new();
    };
    let way = |a: &str| {
        let (tag, rest) = a.split_once('>')?;
        let href = between(tag, "href=\"", "\"")?;
        let href = href.strip_prefix("http://industry.example").unwrap_or(href);
        let said = rest.split_once("</a>")?.0;
        let said = said.replace("<small class=\"shell-nav-of\">", "");
        Some((said.replace("</small>", ""), href.to_owned()))
    };
    run.split("<a ").filter_map(way).collect()
}

fn menu(html: &str) -> Vec<(String, String)> {
    ways(html, "<nav class=\"shell-nav\"")
}

/// How often the page has what each page has once: a bar, the logo's word, the
/// person's name to read, and the way out.
fn once(html: &str) -> [(&'static str, usize); 4] {
    let count = |what: &str| html.matches(what).count();
    // The sign-in's card has the logo on it, and that is no bar.
    let card = between(html, "<div class=\"signin-card\">", "</div>").unwrap_or("");
    let logos = count("/tehas-logotype.svg") - card.matches("/tehas-logotype.svg").count();
    [
        ("bars", count("<header")),
        ("logos", logos),
        (
            "names",
            count(&format!("</i>{PERSON}<")) + count(&format!("class=\"who\">{PERSON}<")),
        ),
        ("ways out", count("action=\"/auth/signout\"")),
    ]
}

#[tokio::test]
async fn every_page_has_one_bar_one_name_and_one_way_out() {
    let d = TestDir::new("one-bar");
    let (seated, cookie) = seated(&d).await;
    let mut wrong = Vec::new();
    for (name, site, path) in PAGES {
        let (got, _) = opened(&seated, site, path, &cookie).await;
        assert_eq!(got.status, 200, "{name}: {}", got.text());
        let has = once(&got.text());
        if has.iter().any(|(_, n)| *n != 1) {
            wrong.push(format!("{name}: {has:?}"));
        }
    }
    // A page's script draws no second one: the chat's did.
    for file in FILES.iter().filter(|f| f.path.ends_with(".js")) {
        let text = String::from_utf8_lossy(file.bytes);
        if text.contains("tehas-logotype.svg") || text.contains("/auth/signout") {
            wrong.push(format!("{} draws a bar of its own", file.path));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    seated.stop().await;
}

#[tokio::test]
async fn every_page_has_the_same_ways_in_the_same_order() {
    let d = TestDir::new("one-menu");
    let (seated, cookie) = seated(&d).await;
    let way = |said: &str, to: &str| (said.to_owned(), to.to_owned());
    let want = [
        way("Industry", "/"),
        way("Chat", "/chat"),
        way("acme", "/factory/acme"),
        way("beta", "/factory/beta"),
        way("Room from green", "/v/green/main?factory=acme"),
    ];
    let mut wrong = Vec::new();
    for (name, site, path) in PAGES {
        let (got, _) = opened(&seated, site, path, &cookie).await;
        let has = menu(&got.text());
        // The sign-in's own page names no annex.
        let want = if path == "/signin" {
            &want[..4]
        } else {
            &want[..]
        };
        if has != want {
            wrong.push(format!("{name}: {has:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    seated.stop().await;
}

#[tokio::test]
async fn the_pages_of_a_factory_have_one_row_and_each_is_marked() {
    let d = TestDir::new("one-row");
    let (seated, cookie) = seated(&d).await;
    let way = |said: &str, to: &str| (said.to_owned(), to.to_owned());
    let want = [
        way("Overview", "/factory/acme"),
        way("Milestones", "/factory/acme/milestones"),
        way("Releases", RELEASES),
        way("Chat", "/chat/acme"),
        way("Dashboard \u{2197}", "http://acme.example/"),
    ];
    for (name, site, path) in PAGES {
        let (got, _) = opened(&seated, site, path, &cookie).await;
        let html = got.text();
        let row = ways(&html, "<nav class=\"topbar tabs factory-row\"");
        let want = if OF_ACME.contains(&name) {
            &want[..]
        } else {
            &[]
        };
        assert_eq!(row, want, "{name}");
        // The bar says where the person is, on each page that a way leads to.
        let bar = between(&html, "<nav class=\"shell-nav\"", "</nav>").expect("a bar");
        let marked = bar.matches("aria-current=").count();
        let has_none = ["room", "sign-in, signed in"].contains(&name);
        assert_eq!(marked, usize::from(!has_none), "{name}: {bar}");
    }
    seated.stop().await;
}

#[tokio::test]
async fn the_way_out_ends_the_sign_in_from_every_page() {
    let d = TestDir::new("way-out");
    let (seated, _) = seated(&d).await;
    for (name, site, path) in PAGES {
        let cookie = seated.sign_in("good").await;
        let (got, own) = opened(&seated, site, path, &cookie).await;
        let html = got.text();
        let form = between(&html, "<form class=\"signout\" ", ">");
        assert_eq!(
            form,
            Some("method=\"post\" action=\"/auth/signout\""),
            "{name}"
        );
        assert!(html.contains(PERSON), "{name}: {html}");
        let origin = format!("http://{site}");
        let with = [("cookie", own.as_str()), ("origin", origin.as_str())];
        let out = seated.ask(site, "POST", "/auth/signout", &with).await;
        assert_eq!(out.status, 303, "{name}: {}", out.text());
        let after = seated.get(LANDING, "/", &[("cookie", &cookie)]).await;
        assert!(!after.text().contains(PERSON), "{name}: {}", after.text());
    }
    seated.stop().await;
}

/// Nobody is named where nobody is signed in: the same first ways, and the way in
/// where the person would stand.
#[tokio::test]
async fn nobody_has_the_same_bar_with_the_way_in() {
    let d = TestDir::new("way-in");
    let (seated, _) = seated(&d).await;
    for path in ["/", "/signin", "/room", "/factory/acme"] {
        let html = seated.get(LANDING, path, &[]).await.text();
        let said: Vec<_> = menu(&html).into_iter().map(|(said, _)| said).collect();
        assert_eq!(said, ["Industry", "Chat"], "{path}");
        assert_eq!(
            html.matches("class=\"shell-signin\" href=\"/signin\"")
                .count(),
            1,
            "{path}"
        );
        assert!(!html.contains("/auth/signout\""), "{path}: {html}");
    }
    seated.stop().await;
}

/// A view that stands in the menu itself is a frame of the annex's view site, and the
/// browser draws it only where the page's policy names its address. So each page with
/// the bar says what its own menu frames.
#[tokio::test]
async fn every_page_lets_the_views_of_its_menu_be_framed() {
    let d = TestDir::new("framed-in-menu");
    copy_in_manifest(d.path(), PAGE_AND_MENU);
    let seated = Seated::with(d.path(), &["acme", "beta"], on_for(&["acme"])).await;
    let cookie = seated.sign_in("good").await;
    for (name, site, path) in PAGES {
        let (got, _) = opened(&seated, site, path, &cookie).await;
        let html = got.text();
        assert_eq!(got.status, 200, "{name}: {html}");
        let menu = between(&html, "<nav class=\"shell-nav\"", "</nav>").expect("a menu");
        let framed = menu.split("<tehas-plugin-view ").skip(1);
        let framed: Vec<&str> = framed.filter_map(|v| between(v, " src=\"", "\"")).collect();
        // On another site, and on the sign-in's page, it has none: there it is a link or nothing.
        let wanted = usize::from(site == LANDING && path != "/signin");
        assert_eq!(framed.len(), wanted, "{name}: {menu}");
        let policy = got.header("content-security-policy").unwrap_or_default();
        let named = policy.split("frame-src ").nth(1).unwrap_or_default();
        let named: Vec<&str> = named
            .split(';')
            .next()
            .unwrap_or_default()
            .split(' ')
            .collect();
        for src in framed {
            let may = named.iter().any(|at| !at.is_empty() && src.starts_with(at));
            assert!(may, "{name}: {src} is not in {policy}");
        }
    }
    // A frame of Releases has no menu, so its policy names no view.
    let with = [("cookie", cookie.as_str())];
    let got = seated.get(LANDING, FRAMED, &with).await;
    let policy = got.header("content-security-policy").unwrap_or_default();
    assert!(!policy.contains("frame-src"), "{policy}");
    seated.stop().await;
}

/// What a browser says of where an answer goes: nothing on a plain http site, and else a
/// page, a frame, or a script that takes the page anew.
const GOES: [Option<&str>; 4] = [None, Some("document"), Some("iframe"), Some("empty")];

/// The releases at `path` for whom `cookie` names, as each browser asks for them.
async fn as_each_asks(seated: &Seated, path: &str, cookie: &str) -> Vec<(String, Got)> {
    let mut all = Vec::new();
    for goes in GOES {
        let mut with = vec![("cookie", cookie)];
        with.extend(goes.map(|goes| ("sec-fetch-dest", goes)));
        let got = seated.get(LANDING, path, &with).await;
        assert_eq!(got.status, 200, "{goes:?}: {}", got.text());
        all.push((format!("{path} {goes:?}"), got));
    }
    all
}

/// The dashboard frames the bare address of Releases and has a bar of its own, so
/// there is none there, whatever the browser says of itself.
#[tokio::test]
async fn releases_for_the_dashboard_have_no_bar_and_name_nobody() {
    let d = TestDir::new("framed");
    let (seated, cookie) = seated(&d).await;
    for (who, got) in as_each_asks(&seated, FRAMED, &cookie).await {
        let html = got.text();
        for word in [
            "<header",
            "shell-nav",
            PERSON,
            "/auth/signout",
            "factory-row",
        ] {
            assert!(!html.contains(word), "{who}, {word}: {html}");
        }
        let policy = got.header("content-security-policy").unwrap_or_default();
        assert!(
            policy.contains("frame-ancestors http://acme.example"),
            "{policy}"
        );
    }
    seated.stop().await;
}

/// The program's own way to Releases leads to them with the menu, in a browser that
/// says nothing of itself too, and for the script that takes the page anew. That page
/// has a person's name and Sign out, so no site may frame it.
#[tokio::test]
async fn releases_with_the_menu_have_it_in_every_browser_and_in_no_frame() {
    let d = TestDir::new("releases-menu");
    let (seated, cookie) = seated(&d).await;
    for (who, got) in as_each_asks(&seated, RELEASES, &cookie).await {
        let html = got.text();
        assert!(once(&html).iter().all(|(_, n)| *n == 1), "{who}: {html}");
        // By this the page knows that what it took anew is still its person's.
        assert!(
            html.contains(&format!("data-login=\"{PERSON}\"")),
            "{who}: {html}"
        );
        let policy = got.header("content-security-policy").unwrap_or_default();
        assert!(policy.contains("frame-ancestors 'none'"), "{who}: {policy}");
        let stored = got.header("cache-control").unwrap_or_default();
        assert!(stored.contains("no-store"), "{who}: {stored}");
    }
    // Another word in the query is not that one.
    for query in ["?menus", "?x=menu", "?"] {
        let path = format!("{FRAMED}{query}");
        let got = seated.get(LANDING, &path, &[("cookie", &cookie)]).await;
        assert!(!got.text().contains(PERSON), "{query}: {}", got.text());
    }
    seated.stop().await;
}

/// What the plugin of Obeya says of itself in its v2.1.1 and its v2.2.0-beta.1, where
/// Obeya has no list of views: its room is a page, which the menu links.
const OBEYAS: &[u8] =
    br#"{"label":"Obeya","views":[{"id":"room","entry":"dist/view/index.html","open":"page"}]}"#;

/// The menu has no Room of its own, so the annex that has one keeps the way to it, on
/// each page, and it opens.
#[tokio::test]
async fn an_annexs_room_has_its_way_on_every_page() {
    let d = TestDir::new("room-way");
    copy_in_manifest(d.path(), OBEYAS);
    let seated = Seated::with(d.path(), &["acme", "beta"], on_for(&["acme"])).await;
    let cookie = seated.sign_in("good").await;
    let room = format!("/v/{ANNEX}/room?factory=acme");
    let want = (format!("Obeya from {ANNEX}"), room.clone());
    for (name, site, path) in PAGES {
        let path = if name == "view of an annex" {
            &*room
        } else {
            path
        };
        let (got, _) = opened(&seated, site, path, &cookie).await;
        assert_eq!(got.status, 200, "{name}: {}", got.text());
        let ways = menu(&got.text());
        // The sign-in's own page names no annex.
        let has = usize::from(path != "/signin");
        let count = ways.iter().filter(|way| **way == want).count();
        assert_eq!(count, has, "{name}: {ways:?}");
        assert!(ways.iter().all(|(_, to)| to != "/room"), "{name}: {ways:?}");
    }
    let (got, _) = opened(&seated, LANDING, &room, &cookie).await;
    assert!(got.text().contains("<tehas-plugin-view "), "{}", got.text());
    seated.stop().await;
}
