//! The pages as plain data in and markup out, from the workshop's
//! `tests/it/pages.rs`: the tests that call the `pages::` functions directly,
//! the landing page and its panels among them. The tests that answer through
//! the router (`workshop::web::App`), and those of the usage and activity
//! panels, stay in industry with that code.

use std::collections::{BTreeMap, BTreeSet};

use interface_model::status::View;
use interface_model::{Endpoint, Known};
use serde_json::{Value, json};
use tehas_interface_pages::{assets, pages};

use crate::support::line::line_rows;

/// The factory most tests run.
const FACTORY: &str = "acme-web";

fn seconds_now() -> i64 {
    chrono::Utc::now().timestamp()
}

fn status() -> Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/status.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn snapshot(v: &Value) -> View {
    serde_json::from_value(v.clone()).expect("a status")
}

/// `pages::landing` of the status as the gate printed it, with the line's
/// table industry computes from it.
fn landing_value(
    status: Option<&Value>,
    known: &Known,
    chat: &[String],
    opts: &pages::Landing,
) -> String {
    let status = status.map(snapshot);
    let opts = pages::Landing {
        line: status.as_ref().map(|s| line_rows(s, opts.now)),
        annexes: opts.annexes.clone(),
        now: opts.now,
        domain: opts.domain.clone(),
        usage: opts.usage.clone(),
        activity: opts.activity.clone(),
        shell: opts.shell.clone(),
    };
    pages::landing(status.as_ref(), known, chat, &opts)
}

/// `pages::features` of the status as the gate printed it.
fn features_of(status: Option<&Value>) -> String {
    pages::features(status.map(snapshot).as_ref())
}

fn known() -> Known {
    Known {
        factories: BTreeSet::from([
            "acme-web".to_owned(),
            "acme-api".to_owned(),
            "acme-docs".to_owned(),
        ]),
        repos: BTreeMap::from([("acme-web".to_owned(), "acme/acme-web".to_owned())]),
        endpoints: Vec::new(),
    }
}

/// The version both tests below hand in. `set_version` sets a `OnceLock`,
/// so one name for the whole file: whichever test gets there first, the
/// pages then read the same version and the foot writes it.
pub const VERSION_UNDER_TEST: &str = "2.2.0-alpha.1-a6";

#[test]
fn escape_escapes() {
    assert_eq!(pages::escape("<script>"), "&lt;script&gt;");
    assert_eq!(
        pages::escape(r#"a & "b" 'c'"#),
        "a &amp; &quot;b&quot; &#39;c&#39;"
    );
    assert_eq!(pages::escape("plain"), "plain");
}

#[test]
fn a_section_without_an_id_is_no_menu_item() {
    assert_eq!(
        pages::tabs("<section class=\"panel\"><h2>Factories</h2></section>"),
        ""
    );
    assert_eq!(
        pages::tabs("<section id=\"a\"><h2>A</h2></section><section><h2>B</h2></section>"),
        "<a class=\"tab\" href=\"#a\">A</a>"
    );
}

/// The Tag column is what the loop enforces, read from `status.json` every
/// 30 seconds. The settings held v0.10.2 for acme-web when the chat process
/// started; a merged change to factory.toml reaches the page without a
/// restart of the chat.
#[test]
fn the_tag_on_the_page_is_what_the_loop_reports_not_the_startup_settings() {
    let mut s = status();
    s["pools"][0]["factories"][0]["tag"] = serde_json::json!("v0.21.0");
    s["pools"][0]["factories"][0]["installed"] = serde_json::json!("v0.21.0");
    let html = landing_value(
        Some(&s),
        &known(),
        &[FACTORY.to_owned()],
        &pages::Landing {
            line: None,
            annexes: Vec::new(),
            now: 1793280030,
            domain: Some("example.org".to_owned()),
            usage: String::new(),
            activity: String::new(),
            shell: None,
        },
    );
    assert!(html.contains("v0.21.0"), "{html}");
    assert!(
        !html.contains("v0.10.2"),
        "not the startup settings: {html}"
    );
}

/// Token use is shown here alone: a factory on any tehas, old or new, has the link to
/// its page here, and none to a place on its dashboard.
#[test]
fn a_factory_on_an_old_tehas_links_its_tokens_here() {
    for installed in ["v0.25.7", "v0.30.0", "v1.0.0"] {
        let mut s = status();
        assert_eq!(s["pools"][0]["factories"][0]["name"], "acme-web");
        s["pools"][0]["factories"][0]["installed"] = serde_json::json!(installed);
        let html = landing_value(
            Some(&s),
            &known(),
            &[FACTORY.to_owned()],
            &pages::Landing {
                line: None,
                annexes: Vec::new(),
                now: 1793280030,
                domain: Some("example.org".to_owned()),
                usage: String::new(),
                activity: String::new(),
                shell: None,
            },
        );
        assert!(html.contains(&format!("at {installed}</span>")), "{html}");
        for name in ["acme-web", "acme-api"] {
            let link = format!("<a href=\"/factory/{name}\">tokens</a>");
            assert!(html.contains(&link), "{installed}: {link} not in {html}");
        }
        for never in ["#period", ">details<"] {
            assert!(!html.contains(never), "{installed}: {never} in {html}");
        }
    }
}

/// Each value of a factory's row stands under its own heading, each factory in the
/// panel of its pool.
#[test]
fn the_landing_page_draws_each_value_in_its_own_column() {
    let opts = pages::Landing {
        line: None,
        annexes: Vec::new(),
        now: 1793280030,
        domain: Some("example.org".to_owned()),
        usage: String::new(),
        activity: String::new(),
        shell: None,
    };
    let html = landing_value(Some(&status()), &known(), &[], &opts);
    let heads = "<th>Factory</th><th>Tag</th><th>Priority</th><th>Running</th>\
                 <th>Allowance</th><th>Links</th>";
    let pool = |name: &str| {
        let from = html.split_once(&format!("<h2>Pool {name}</h2>"));
        let (_, from) = from.expect("the pool has its panel");
        from.split_once("</section>").expect("it ends").0.to_owned()
    };
    let (main, spare) = (pool("main"), pool("spare"));
    assert!(
        main.contains("1 of 4 cycles running · max wait 86400 s"),
        "{main}"
    );
    assert!(
        spare.contains("0 of 1 cycles running · max wait 3600 s"),
        "{spare}"
    );
    let undecided = "<span class=\"quiet\">not decided yet</span>";
    let held = "0 cycles, plan off: held for priority (held 600 s)";
    for (panel, name, tag, rest) in [
        (
            &main,
            "acme-web",
            "v0.10.2",
            ["high", "1", "2 cycles, plan on: given"],
        ),
        (&main, "acme-api", "v0.9.0", ["low", "0", held]),
        (&spare, "acme-docs", "v0.10.1", ["normal", "0", undecided]),
    ] {
        assert!(panel.contains(heads), "{panel}");
        let row = panel
            .split("<tr>")
            .find(|r| r.contains(&format!("<b>{name}</b>")));
        let row = row.unwrap_or_else(|| panic!("no row of {name}: {panel}"));
        // The tag's cell goes on with what the factory runs, where that differs.
        assert!(
            row.contains(&format!(
                "<td data-label=\"Tag\"><span class=\"tag\">{tag}</span>"
            )),
            "{row}"
        );
        for (head, value) in ["Priority", "Running", "Allowance"].iter().zip(rest) {
            let cell = format!("<td data-label=\"{head}\">{value}</td>");
            assert!(row.contains(&cell), "{name}, {cell}: {row}");
        }
    }
}

/// Each factory an annex's page is for links to it, in a tab of its own, and no
/// other factory does.
#[test]
fn the_landing_page_links_an_annex_s_page_where_it_is_on() {
    let row = |annexes: Vec<pages::AnnexPage>| {
        let opts = pages::Landing {
            line: None,
            annexes,
            now: 1793280030,
            domain: Some("example.org".to_owned()),
            usage: String::new(),
            activity: String::new(),
            shell: None,
        };
        landing_value(Some(&status()), &known(), &[FACTORY.to_owned()], &opts)
    };
    let page = |name: &str, url: &str, on: &[&str]| pages::AnnexPage {
        name: name.to_owned(),
        url: url.to_owned(),
        factories: on.iter().map(|f| (*f).to_owned()).collect(),
    };
    let html = row(vec![
        page("obeya", "http://obeya.example.org/f/{factory}/", &[FACTORY]),
        page("memo", "http://memo.example.org/?a=\"b", &[FACTORY]),
        page("elsewhere", "http://elsewhere.example.org/", &["no-such"]),
        // A page of this site opens in its place. Another host's does not.
        page("green", "/v/green/main?factory={factory}", &[FACTORY]),
        page("other", "//other.example.org/", &[FACTORY]),
    ]);
    let links = "<a href=\"http://obeya.example.org/f/acme-web/\" target=\"_blank\" \
                 rel=\"noopener\">Obeya ↗</a>\
                 <a href=\"http://memo.example.org/?a=&quot;b\" target=\"_blank\" \
                 rel=\"noopener\">Memo ↗</a>\
                 <a href=\"/v/green/main?factory=acme-web\">Green</a>\
                 <a href=\"//other.example.org/\" target=\"_blank\" \
                 rel=\"noopener\">Other ↗</a>";
    assert!(html.contains(links), "{html}");
    assert_eq!(html.matches("http://obeya.example.org/").count(), 1);
    assert!(!html.contains("elsewhere"), "{html}");
    assert!(!row(Vec::new()).contains("Obeya"));
}

/// A reported tag is text from a factory, and it goes through `escape` like
/// everything else on the page.
#[test]
fn a_reported_tag_is_escaped() {
    let mut s = status();
    s["pools"][0]["factories"][0]["tag"] = serde_json::json!("v0.20.0");
    s["pools"][0]["factories"][0]["installed"] =
        serde_json::json!("v0.20.1<script>alert(1)</script>");
    let html = landing_value(
        Some(&s),
        &known(),
        &[FACTORY.to_owned()],
        &pages::Landing {
            line: None,
            annexes: Vec::new(),
            now: 1793280030,
            domain: Some("example.org".to_owned()),
            usage: String::new(),
            activity: String::new(),
            shell: None,
        },
    );
    assert!(
        html.contains(
            "<span class=\"problem\">at v0.20.1&lt;script&gt;alert(1)&lt;/script&gt;</span>"
        ),
        "{html}"
    );
    assert!(!html.contains("<script>alert"), "{html}");
}

#[test]
fn landing_without_a_domain_has_no_links() {
    let html = landing_value(
        Some(&status()),
        &known(),
        &[FACTORY.to_owned()],
        &pages::Landing {
            line: None,
            annexes: Vec::new(),
            now: 1793280030,
            domain: None,
            usage: String::new(),
            activity: String::new(),
            shell: None,
        },
    );
    assert!(html.contains("acme-web"));
    assert!(!html.contains("href=\"//"), "{html}");
}

#[test]
fn the_endpoints_show_each_pools_url_and_models_and_no_key() {
    let html = pages::endpoints(&[Endpoint {
        pool: "main".to_owned(),
        url: "http://gateway.tehas/main/v1".to_owned(),
        models: vec!["qwen3.8-flash-next".to_owned(), "<x>".to_owned()],
    }]);
    assert!(html.contains("<h2>Endpoints</h2>"), "{html}");
    assert!(
        html.contains("<code>http://gateway.tehas/main/v1</code>"),
        "{html}"
    );
    assert!(html.contains("qwen3.8-flash-next, &lt;x&gt;"), "{html}");
    assert!(html.contains("sudo industry developer key"), "{html}");
    assert!(!html.to_lowercase().contains("bearer"), "{html}");
}

/// The status with a part checked and a line, so the liveness and the line
/// panels are drawn between the others, and the features and a disk with
/// every step off, so the page's foot is drawn too.
fn with_liveness_and_line() -> Value {
    let mut s = status();
    s["features"] = serde_json::json!(["millwright"]);
    s["disk"] = hold(false);
    s["liveness"] = serde_json::json!([
        {"name": "workshop", "factory": null, "failing_since": null, "why": null}
    ]);
    s["lines"] = serde_json::json!([
        {"factory": "acme-web", "record": null, "problem": "no line record read"}
    ]);
    s
}

#[test]
fn the_landing_page_shows_pools_tokens_line_and_liveness_activity_endpoints_features_disk() {
    let mut k = known();
    k.endpoints = vec![Endpoint {
        pool: "main".to_owned(),
        url: "http://gateway.tehas/main/v1".to_owned(),
        models: vec!["m".to_owned()],
    }];
    let html = landing_value(
        Some(&with_liveness_and_line()),
        &k,
        &[],
        &pages::Landing {
            line: None,
            annexes: Vec::new(),
            now: seconds_now(),
            domain: None,
            usage: "<section id=\"usage-mark\"></section>".to_owned(),
            activity: "<section id=\"activity-mark\"></section>".to_owned(),
            shell: None,
        },
    );
    let at = |needle: &str| {
        html.find(needle)
            .unwrap_or_else(|| panic!("{needle}: {html}"))
    };
    assert!(at("Industry's last turn was") < at("<h2>Pool "), "{html}");
    assert!(at("<h2>Pool ") < at("usage-mark"), "{html}");
    assert!(at("usage-mark") < at("id=\"line\""), "{html}");
    assert!(at("id=\"line\"") < at("id=\"liveness\""), "{html}");
    assert!(at("id=\"liveness\"") < at("activity-mark"), "{html}");
    assert!(at("activity-mark") < at("id=\"endpoints\""), "{html}");
    assert!(at("id=\"endpoints\"") < at("id=\"features\""), "{html}");
    assert!(at("id=\"features\"") < at("id=\"disk\""), "{html}");
}

/// The line and the liveness are one row of two: both inside the pair, the
/// line first, and nothing else in it. The style sheet makes it two columns
/// on a wide screen and one at the page's narrow breakpoint.
#[test]
fn the_line_and_the_liveness_share_a_row() {
    let html = landing_value(
        Some(&with_liveness_and_line()),
        &known(),
        &[],
        &pages::Landing {
            line: None,
            annexes: Vec::new(),
            now: seconds_now(),
            domain: None,
            usage: String::new(),
            activity: String::new(),
            shell: None,
        },
    );
    let pair = html
        .split_once("<div class=\"pair\">")
        .and_then(|(_, p)| p.split_once("</section>\n</div>\n"))
        .map(|(p, _)| p)
        .unwrap_or_else(|| panic!("{html}"));
    assert_eq!(pair.matches("<section").count(), 2, "{pair}");
    let line = pair.find("id=\"line\"").unwrap_or_else(|| panic!("{pair}"));
    let live = pair
        .find("id=\"liveness\"")
        .unwrap_or_else(|| panic!("{pair}"));
    assert!(line < live, "{pair}");

    let css = include_str!("../../assets/chat.css");
    assert!(
        css.contains(
            ".landing .pair { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);"
        ),
        "two columns"
    );
    let narrow = css
        .split_once("@media (max-width: 900px) {")
        .and_then(|(_, m)| m.split_once("\n}"))
        .map(|(m, _)| m)
        .unwrap();
    assert!(
        narrow.contains(".landing .pair { grid-template-columns: minmax(0, 1fr); }"),
        "{narrow}"
    );
}

/// With only one of the two drawn, there is no row: the panel is a full
/// width one as the others are.
#[test]
fn one_of_line_and_liveness_is_no_row() {
    let mut s = with_liveness_and_line();
    s["lines"] = json!([]);
    let html = landing_value(
        Some(&s),
        &known(),
        &[],
        &pages::Landing {
            line: None,
            annexes: Vec::new(),
            now: seconds_now(),
            domain: None,
            usage: String::new(),
            activity: String::new(),
            shell: None,
        },
    );
    assert!(html.contains("id=\"liveness\""), "{html}");
    assert!(!html.contains("id=\"line\""), "{html}");
    assert!(!html.contains("class=\"pair\""), "{html}");
}

#[test]
fn each_section_with_an_id_is_a_menu_item_in_page_order() {
    let mut k = known();
    k.endpoints = vec![Endpoint {
        pool: "main".to_owned(),
        url: "http://gateway.tehas/main/v1".to_owned(),
        models: vec!["m".to_owned()],
    }];
    let html = landing_value(
        Some(&with_liveness_and_line()),
        &k,
        &[],
        &pages::Landing {
            line: None,
            annexes: Vec::new(),
            now: seconds_now(),
            domain: None,
            usage: "<section class=\"panel\" id=\"usage\"><h2>Token use</h2></section>".to_owned(),
            activity:
                "<section class=\"panel\" id=\"activity\"><h2>Millwright activity</h2></section>"
                    .to_owned(),
            shell: None,
        },
    );
    let nav = html
        .split_once("<nav class=\"topbar tabs\" aria-label=\"Sections\">")
        .and_then(|(_, n)| n.split_once("</nav>"))
        .map(|(n, _)| n)
        .unwrap_or_else(|| panic!("{html}"));
    let ids: Vec<&str> = nav
        .split("href=\"#")
        .skip(1)
        .map(|h| h.split('"').next().unwrap())
        .collect();
    assert!(ids[0].starts_with("pool-"), "{nav}");
    let pools = ids.iter().take_while(|i| i.starts_with("pool-")).count();
    assert_eq!(
        ids[pools..],
        [
            "usage",
            "line",
            "liveness",
            "activity",
            "endpoints",
            "features",
            "disk"
        ],
        "{nav}"
    );
    for id in &ids {
        assert!(html.contains(&format!("id=\"{id}\"")), "{id}: {html}");
    }
    assert!(nav.contains(">Token use</a>"), "{nav}");
    assert!(nav.contains(">Endpoints</a>"), "{nav}");
}

/// The achievements panel went with 2.3 (tehas-app/tehas-industry#3128): the
/// landing page ends its panels as before, and a factory's page holds its
/// token panel alone.
#[test]
fn no_page_draws_an_achievements_panel() {
    let usage = "<section class=\"panel\" id=\"usage\"><h2>Token use</h2></section>";
    let factory = pages::factory("acme-web", usage, None);
    assert!(factory.contains(usage), "{factory}");
    assert_eq!(factory.matches("<section").count(), 1, "{factory}");
    for html in [factory, landing_drawn(&with_liveness_and_line())] {
        assert!(!html.to_lowercase().contains("achievement"), "{html}");
        assert!(!html.contains("ach-"), "{html}");
    }
}

#[test]
fn no_endpoints_draw_nothing() {
    assert_eq!(pages::endpoints(&[]), "");
    let html = landing_value(
        Some(&status()),
        &known(),
        &[],
        &pages::Landing {
            line: None,
            annexes: Vec::new(),
            now: seconds_now(),
            domain: None,
            usage: String::new(),
            activity: String::new(),
            shell: None,
        },
    );
    assert!(!html.contains("Endpoints"), "{html}");
}

fn landing_drawn(status: &Value) -> String {
    landing_value(
        Some(status),
        &known(),
        &[],
        &pages::Landing {
            line: None,
            annexes: Vec::new(),
            now: seconds_now(),
            domain: None,
            usage: String::new(),
            activity: "<section id=\"activity-mark\"></section>".to_owned(),
            shell: None,
        },
    )
}

#[test]
fn the_landing_page_lists_industrys_features_at_the_bottom() {
    let mut s = status();
    s["features"] = serde_json::json!(["gateway", "millwright", "<x>"]);
    let html = landing_drawn(&s);
    let at = |needle: &str| {
        html.find(needle)
            .unwrap_or_else(|| panic!("{needle}: {html}"))
    };
    assert!(at("activity-mark") < at("id=\"features\""), "{html}");
    assert!(html.contains("<li><code>gateway</code></li>"), "{html}");
    assert!(html.contains("<li><code>millwright</code></li>"), "{html}");
    assert!(html.contains("<code>&lt;x&gt;</code>"), "escaped: {html}");
    assert!(html.contains("href=\"#features\">Features</a>"), "{html}");
}

#[test]
fn a_status_without_features_draws_nothing_about_them() {
    // The fixture is a status from before the list: it says nothing, and an
    // empty list says nothing either, not that everything is off.
    let old = status();
    assert!(old.get("features").is_none());
    for s in [old.clone(), {
        let mut s = old;
        s["features"] = serde_json::json!([]);
        s
    }] {
        let html = landing_drawn(&s);
        assert!(!html.contains("Features"), "{html}");
        assert!(!html.contains("id=\"features\""), "{html}");
    }
    assert_eq!(features_of(None), "");
}

#[test]
fn landing_has_a_sign_out_button_that_posts() {
    let html = landing_value(
        Some(&status()),
        &known(),
        &[FACTORY.to_owned()],
        &pages::Landing {
            line: None,
            annexes: Vec::new(),
            now: 1793280030,
            domain: None,
            usage: String::new(),
            activity: String::new(),
            shell: Some(pages::Shell::bar(Some("octo-cat"), Vec::new())),
        },
    );
    assert!(
        html.contains("<form class=\"signout\" method=\"post\" action=\"/auth/signout\">"),
        "{html}"
    );
}

/// The landing page is drawn in the shell's view, as the prototype's
/// shell holds every view (#2098): the row of its sections and its panels are
/// inside `#view`, and the page's script is not.
#[test]
fn the_landing_page_is_drawn_in_the_shells_view() {
    let html = landing_drawn(&status());
    let at = |needle: &str| {
        html.find(needle)
            .unwrap_or_else(|| panic!("{needle}: {html}"))
    };
    let view = at("<div class=\"shell-view\" id=\"view\">");
    let end = view
        + html[view..]
            .find("</main>\n</div>")
            .expect("the view ends after the page's main");
    assert!(view < at("<nav class=\"topbar tabs\""), "{html}");
    assert!(at("<main class=\"landing\">") < end, "{html}");
    assert!(!html[view..end].contains("<script"), "{html}");
}

/// Up to three factories stand in the menu by their names, and from four on in one
/// list. What an annex adds stays outside of it, also where it is of a factory.
#[test]
fn from_four_factories_on_they_stand_in_one_list() {
    let way = |label: &str, href: &str, annex: Option<&str>| pages::MenuEntry {
        label: label.to_owned(),
        href: href.to_owned(),
        current: false,
        annex: annex.map(str::to_owned),
        view: None,
    };
    let drawn_at = |here: &str, factories: usize| {
        let mut ways = vec![way("Industry", "/", None)];
        ways.extend(
            (1..=factories).map(|n| way(&format!("f{n}"), &format!("/factory/f{n}"), None)),
        );
        ways.push(way("Of an annex", "/factory/f1/more", Some("memo")));
        ways.iter_mut().for_each(|w| w.current = w.href == here);
        pages::room(Some(&pages::Shell::bar(Some("jules"), ways)))
    };
    let drawn = |factories| drawn_at("/factory/f2", factories);
    // The list is marked where the page is one of its factories', and nowhere else.
    for (here, marked) in [
        ("/factory/f4", true),
        ("/", false),
        ("/factory/f1/more", false),
        ("/none", false),
    ] {
        let html = drawn_at(here, 4);
        let summary = "<summary class=\"shell-nav-btn\" aria-current=\"true\">";
        assert_eq!(html.contains(summary), marked, "{here}: {html}");
    }
    for few in 0..=3 {
        assert!(!drawn(few).contains("<details"), "{few}");
    }
    for many in [4, 7] {
        let html = drawn(many);
        let (before, rest) = html
            .split_once("<details class=\"shell-list\">")
            .expect("a list");
        let (list, behind) = rest.split_once("</details>").expect("its end");
        assert!(
            list.starts_with("<summary class=\"shell-nav-btn\" aria-current=\"true\">"),
            "{list}"
        );
        assert_eq!(list.matches("<a ").count(), many, "{list}");
        assert!(
            before.contains(">Industry</a>") && behind.contains("Of an annex"),
            "{html}"
        );
        assert_eq!(html.matches("<details").count(), 1, "{html}");
    }
}

#[test]
fn landing_says_who_is_signed_in_before_sign_out() {
    let opts = |login: Option<&str>| pages::Landing {
        line: None,
        annexes: Vec::new(),
        now: 1793280030,
        domain: None,
        usage: String::new(),
        activity: String::new(),
        shell: Some(pages::Shell::bar(login, Vec::new())),
    };
    let html = landing_value(
        Some(&status()),
        &known(),
        &[FACTORY.to_owned()],
        &opts(Some("octo-cat")),
    );
    assert!(
        html.contains("<i>O</i>octo-cat</span>\n  <form class=\"signout\""),
        "{html}"
    );
    // A login is GitHub's, and goes on the page as text.
    let html = landing_value(Some(&status()), &known(), &[], &opts(Some("<b>")));
    assert!(html.contains("</i>&lt;b&gt;</span>"), "{html}");
    let html = landing_value(Some(&status()), &known(), &[], &opts(None));
    assert!(!html.contains("data-login"), "{html}");
    assert!(!html.contains("class=\"signout\""), "{html}");
}

fn landing_of(s: &Value) -> String {
    landing_value(
        Some(s),
        &known(),
        &[FACTORY.to_owned()],
        &pages::Landing {
            line: None,
            annexes: Vec::new(),
            now: 1793280030,
            domain: Some("example.org".to_owned()),
            usage: String::new(),
            activity: String::new(),
            shell: None,
        },
    )
}

/// A stuck factory shows as stuck with what each issue waits on, and not as
/// held, whatever its held clock kept. A blocker is the factory's text and
/// is escaped.
#[test]
fn the_landing_page_shows_a_stuck_factory_with_its_blockers() {
    let mut s = status();
    let api = &mut s["pools"][0]["factories"][1];
    api["stuck"] = json!(true);
    api["stuck_for"] = json!(1830);
    api["blockers"] = json!([
        "wait #1318: tehas:blocked holds it: #1211 is open",
        "skip #664: <b>a planning session</b> is open on it",
    ]);
    let html = landing_of(&s);
    for want in [
        "stuck 1830 s: room and issues in line, nothing started",
        "<li>wait #1318: tehas:blocked holds it: #1211 is open</li>",
        "<li>skip #664: &lt;b&gt;a planning session&lt;/b&gt; is open on it</li>",
    ] {
        assert!(html.contains(want), "{want:?} not in {html}");
    }
    assert!(!html.contains("held 600 s"), "stuck, not held: {html}");
    assert!(!html.contains("<b>a planning"), "{html}");
}

/// A stuck factory whose tehas does not say its blockers is still shown
/// stuck, and the page says where to look.
#[test]
fn a_stuck_factory_with_no_blockers_says_where_to_look() {
    let mut s = status();
    s["pools"][0]["factories"][1]["stuck"] = json!(true);
    s["pools"][0]["factories"][1]["stuck_for"] = json!(1830);
    let html = landing_of(&s);
    assert!(html.contains("stuck 1830 s"), "{html}");
    assert!(html.contains("tehas dispatch --dry-run"), "{html}");
}

/// A factory not reported stuck shows nothing stuck, as one written before
/// the field existed does.
#[test]
fn a_factory_not_stuck_shows_nothing_stuck() {
    let mut s = status();
    let html = landing_of(&s);
    assert!(!html.contains("stuck"), "{html}");
    s["pools"][0]["factories"][1]["stuck"] = json!(false);
    s["pools"][0]["factories"][1]["stuck_for"] = json!(90);
    let html = landing_of(&s);
    assert!(!html.contains("stuck"), "{html}");
    assert!(html.contains("held 600 s"), "{html}");
}

/// The landing page with `disk` as the loop wrote it under the status.
fn landing_with_disk(disk: serde_json::Value) -> String {
    let mut s = status();
    s["disk"] = disk;
    landing_value(
        Some(&s),
        &known(),
        &[FACTORY.to_owned()],
        &pages::Landing {
            line: None,
            annexes: Vec::new(),
            now: 1793280030,
            domain: None,
            usage: String::new(),
            activity: String::new(),
            shell: None,
        },
    )
}

/// A hold as `industry status --json` writes it: every field, null where
/// the loop did not know it.
fn hold(holding: bool) -> serde_json::Value {
    serde_json::json!({
        "host": "tehas",
        "holding": holding,
        "why": "the pool's disk is 86% in use with 14.0 GiB free, over the hold line",
        "at": 1793280000,
        "stale": false,
        "fs": {"source": "/srv/pool", "mount": "/mnt/pool", "total": 107374182400u64, "free": 15032385536u64},
    })
}

#[test]
fn the_page_says_whether_a_disk_hold_is_in_force() {
    let html = landing_with_disk(hold(true));
    assert!(html.contains("id=\"disk\""), "{html}");
    assert!(
        html.contains("Hold in force: every factory has a limit of 0"),
        "{html}"
    );
    assert!(html.contains("Running cycles go on"), "{html}");
    assert!(html.contains("<b>tehas</b>"), "{html}");
    assert!(html.contains("14.0 GiB free of 100.0 GiB"), "{html}");
    // At the foot of the page; the banner at the top points to it.
    assert!(html.find("id=\"pool-") < html.find("id=\"disk\""), "{html}");

    let html = landing_with_disk(hold(false));
    assert!(html.contains("No hold"), "{html}");
    assert!(!html.contains("Hold in force"), "{html}");
}

/// A block that lacks a field, or has one of the wrong kind, is no status:
/// the page never defaults `holding`, `fs` or `host` to say all is well, and
/// keeps the last status that read.
#[test]
fn a_partial_disk_hold_is_no_status() {
    let reads = |d: Value| {
        let mut s = status();
        s["disk"] = d;
        serde_json::from_value::<View>(s).is_ok()
    };
    assert!(reads(hold(true)));
    for key in ["holding", "why", "host", "stale", "fs"] {
        let mut d = hold(true);
        d.as_object_mut().unwrap().remove(key);
        assert!(!reads(d), "{key}");
    }
    for key in ["mount", "free", "total"] {
        let mut d = hold(false);
        d["fs"].as_object_mut().unwrap().remove(key);
        assert!(!reads(d), "fs.{key}");
    }
    let mut d = hold(false);
    d["holding"] = serde_json::json!("no");
    assert!(!reads(d), "a holding that is no bool");
    // A status from a loop that still carried the pause step reads.
    let mut d = hold(false);
    d["pause"] = serde_json::json!("on");
    assert!(reads(d), "the gone pause step is read past");
}

/// Null is a field the loop did not know, not a field missing: a disk the
/// guard could not read, and a host whose name was not read, are said.
#[test]
fn the_page_says_what_the_loop_did_not_know() {
    let mut d = hold(true);
    d["fs"] = serde_json::Value::Null;
    d["host"] = serde_json::Value::Null;
    d["stale"] = serde_json::json!(true);
    let html = landing_with_disk(d);
    assert!(html.contains("Hold in force"), "{html}");
    assert!(html.contains("a host whose name was not read"), "{html}");
    assert!(html.contains("The guard's finding is stale"), "{html}");
    assert!(!html.contains("free of"), "{html}");
}

/// The host's name, the mount and the reason are text from the host, and go
/// through `escape` wherever they are shown.
#[test]
fn the_disk_panel_escapes_the_host() {
    let mut d = hold(true);
    d["host"] = serde_json::json!("<img src=x onerror=alert(1)>");
    d["fs"]["mount"] = serde_json::json!("/mnt/<b>pool");
    d["why"] = serde_json::json!("full & <i>held</i>");
    let html = landing_with_disk(d);
    assert!(!html.contains("<img src=x"), "{html}");
    assert!(
        html.contains("&lt;img src=x onerror=alert(1)&gt;"),
        "{html}"
    );
    assert!(html.contains("/mnt/&lt;b&gt;pool"), "{html}");
    assert!(
        html.contains("full &amp; &lt;i&gt;held&lt;/i&gt;"),
        "{html}"
    );
}

/// A status from a loop older than the hold says nothing of the disk, and
/// the page shows no panel rather than a guess.
#[test]
fn no_disk_in_the_status_is_no_panel() {
    let html = landing_with_disk(serde_json::Value::Null);
    assert!(!html.contains("id=\"disk\""), "{html}");
}

/// The Disk panel's head says whether the guard holds.
#[test]
fn the_disk_panel_head_says_the_hold() {
    let html = landing_with_disk(hold(true));
    assert!(html.contains("<span>holding</span>"), "{html}");
    let html = landing_with_disk(hold(false));
    assert!(html.contains("<span>no hold</span>"), "{html}");
}

/// The disk guard's banner at the top of the landing page, or None when
/// there is none: the section with the guard's heading, before the pools.
fn disk_banner(disk: serde_json::Value) -> Option<String> {
    let html = landing_with_disk(disk);
    let at = html.find("<h2>The disk guard is on</h2>")?;
    let start = html[..at].rfind("<section").unwrap();
    let end = at + html[at..].find("</section>").unwrap();
    assert!(start < html.find("id=\"pool-").unwrap(), "{html}");
    assert!(html[start..at].contains("role=\"alert\""), "{html}");
    Some(html[start..end].to_owned())
}

#[test]
fn a_hold_is_a_banner_that_links_to_the_disk_panel() {
    let b = disk_banner(hold(true)).expect("a banner");
    assert!(b.contains("href=\"#disk\""), "{b}");
    assert!(
        b.contains("Hold</b>: every factory has a limit of 0"),
        "{b}"
    );
}

/// What belongs to no factory is shown to some and left out for others: where it
/// is missing the page has neither its panel nor a word on it. The hold itself is
/// everybody's, and its banner then leads nowhere.
#[test]
fn what_the_page_is_not_given_it_does_not_speak_of() {
    let page = |hold: bool| {
        let mut s = status();
        s["hold"] = serde_json::json!(hold);
        assert!(s.get("disk").is_none_or(serde_json::Value::is_null));
        let mut known = known();
        known.endpoints.clear();
        landing_value(Some(&s), &known, &[], &nothing_beside())
    };
    let held = page(true);
    let banner = held.split_once("<h2>The disk guard is on</h2>");
    let banner = banner
        .expect("a banner")
        .1
        .split_once("</section>")
        .unwrap();
    assert!(banner.0.contains("every factory has a limit of 0"));
    assert!(!banner.0.contains("<a "), "{}", banner.0);
    let free = page(false);
    assert!(!free.contains("disk guard"), "{free}");
    for html in [held, free] {
        for word in [
            "Disk panel",
            "id=\"disk\"",
            "#disk",
            "ndpoint",
            "href=\"#\"",
        ] {
            assert!(!html.contains(word), "{word}: {html}");
        }
    }
}

/// The pool says how many cycles run in the whole of it, also where the page has
/// not all of its factories, and else as many as those have.
#[test]
fn a_pool_counts_the_cycles_of_all_its_factories() {
    let mut s = status();
    for (running, says) in [(None, "1 of 4"), (Some(3), "3 of 4")] {
        if let Some(running) = running {
            s["pools"][0]["running"] = serde_json::json!(running);
        }
        let html = pages::landing(Some(&snapshot(&s)), &known(), &[], &nothing_beside());
        assert!(html.contains(&format!("{says} cycles running")), "{html}");
    }
}

/// With no pool the page says so in words that are true for whoever reads it. As
/// long as something may still come it does not say it.
#[test]
fn no_pool_is_said_once_it_is_known() {
    let mut s = status();
    s["pools"] = serde_json::json!([]);
    let mut none = known();
    none.factories.clear();
    for (known, says, waiting) in [
        (&none, "No factory here that you may read.", false),
        (&none, "No factory here that you may read.", true),
        (&known(), "No pools.", false),
        (&known(), "No pools.", true),
    ] {
        let bar = pages::Shell::bar(Some("person-1"), Vec::new());
        let shell = Some(bar.seen("whole 00000000000000aa".to_owned(), waiting));
        let opts = pages::Landing {
            shell,
            ..nothing_beside()
        };
        let html = pages::landing(Some(&snapshot(&s)), known, &[], &opts);
        for word in ["No factory here that you may read.", "No pools."] {
            assert_eq!(html.contains(word), !waiting && word == says, "{html}");
        }
        assert_eq!(html.contains("What is missing comes by itself."), waiting);
        assert!(html.contains(" data-seen=\"whole 00000000000000aa\""));
        // So it is on a bar with no value for the rights.
        let bar = pages::Shell::bar(Some("person-1"), Vec::new());
        let opts = pages::Landing {
            shell: Some(pages::Shell { waiting, ..bar }),
            ..nothing_beside()
        };
        let bare = pages::landing(Some(&snapshot(&s)), known, &[], &opts);
        assert_eq!(
            bare,
            html.replace(" data-seen=\"whole 00000000000000aa\"", "")
        );
    }
}

/// A landing page with the pools alone.
fn nothing_beside() -> pages::Landing {
    pages::Landing {
        line: None,
        annexes: Vec::new(),
        now: 1793280030,
        domain: None,
        usage: String::new(),
        activity: String::new(),
        shell: None,
    }
}

/// The gone pause step makes no banner, whatever an older loop wrote.
#[test]
fn every_disk_step_off_is_no_banner() {
    assert_eq!(disk_banner(hold(false)), None);
    for step in ["on", "unknown", "off"] {
        let mut d = hold(false);
        d["pause"] = serde_json::json!(step);
        assert_eq!(disk_banner(d), None, "{step}");
    }
    assert_eq!(disk_banner(serde_json::Value::Null), None);
}

#[test]
fn the_sign_in_page_has_no_inline_style_the_policy_would_block() {
    let html = pages::signin("/auth/signin?back=%2F", None);
    assert!(!html.contains("<style"), "{html}");
    assert!(!html.contains("style="), "{html}");
    assert!(html.contains("width=\"120\" height=\"120\""), "{html}");
}

#[test]
fn the_chat_page_hands_its_script_who_is_signed_in() {
    let html = pages::chat(Some("octo-cat"), None);
    assert!(html.contains("data-login=\"octo-cat\""), "{html}");
    let html = pages::chat(Some("\"><script>"), None);
    assert!(
        html.contains("data-login=\"&quot;&gt;&lt;script&gt;\""),
        "{html}"
    );
    let html = pages::chat(None, None);
    assert!(html.contains("data-login=\"\""), "{html}");
    assert!(!html.contains("{{login}}"), "{html}");
}

/// The ticket page has the shell's bar, none of its own, and its foot, and no frame form.
#[test]
fn the_ticket_page_has_the_shells_bar_and_its_foot() {
    let bar = pages::Shell::bar(None, Vec::new());
    let html = pages::ticket("acme-web", 7, None, Some(&bar));
    assert_eq!(html.matches("<header").count(), 1, "{html}");
    assert!(html.contains("<header class=\"shell-bar\""), "{html}");
    assert!(html.contains("<footer class=\"foot slim\">"), "{html}");
    assert!(!html.contains("data-frame"), "{html}");
    assert!(!html.contains("class=\"who\""), "{html}");
}

/// The rules of a plugin's view in the bar go by the names the vendored element
/// gives its parts, and ticket.test.html measures them by the same.
#[test]
fn the_bars_rules_name_the_parts_of_the_vendored_element() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let read = |path: &str| std::fs::read_to_string(root.join(path)).unwrap();
    let element = read("../../vendor/tehas/host/fun/kit/plugin-view.js");
    let rules = read("assets/theme-industry.css");
    let page = read("assets/ticket.test.html");
    for name in [
        "tehas-plugin-view-note",
        "tehas-plugin-view-reload",
        "data-tehas-state",
    ] {
        for (text, of) in [(&element, "element"), (&rules, "rules"), (&page, "page")] {
            assert!(text.contains(name), "no {name} in the {of}");
        }
    }
    for state in ["loading", "ready", "failed"] {
        let set = format!("this.#state(\"{state}\", ");
        assert!(element.contains(&set), "no state {state}");
    }
    assert!(element.contains(
        "Object.assign(frame.style, { border: \"0\", width: \"100%\", height: \"100%\" })"
    ));
}

#[test]
fn no_rule_waits_on_a_mode_nothing_sets() {
    // tehas's theme keys its dark set on `data-mode`, set by a mode button on
    // its business page. No page here has that button, so a rule on the mode
    // would never apply: it comes back only with the code that sets it.
    let assets = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets");
    let mut sets = false;
    let mut rules = Vec::new();
    for entry in std::fs::read_dir(&assets).unwrap() {
        let path = entry.unwrap().path();
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        let text = std::fs::read_to_string(&path).unwrap();
        match ext {
            "css" if text.contains("[data-mode") => rules.push(path),
            "js" | "html" if text.contains("data-mode") || text.contains("dataset.mode") => {
                sets = true;
            }
            _ => {}
        }
    }
    assert!(
        sets || rules.is_empty(),
        "rules on data-mode nothing sets: {rules:?}"
    );
}

/// The version a site serves these pages with is handed in, not built in:
/// a dependency cannot read its dependent's version (the plan's section
/// 1.3, risk R1). `set_version` names it once, over a `OnceLock`; the
/// shell's foot writes it, and industry calls it in the router's
/// constructor, which its route snapshots pin from its own side.
#[test]
fn the_version_is_handed_in_and_the_foot_writes_it() {
    pages::set_version(VERSION_UNDER_TEST);
    assert_eq!(pages::version(), VERSION_UNDER_TEST);
    let html = pages::chat(Some("octo-cat"), None);
    assert!(
        html.contains(&format!("tehas industry v{VERSION_UNDER_TEST}")),
        "{html}"
    );
}

/// Every page is a template, and what it is given goes on the page as text,
/// escaped as a panel built in code escapes it. Nothing of the template's
/// own syntax is left for a browser to see. (Industry's test read
/// `pages::VERSION`; here the version is handed in with `set_version`.)
#[test]
fn every_page_writes_what_it_is_given_as_text() {
    pages::set_version(VERSION_UNDER_TEST);
    let bad = "\"><b>'&";
    let text = "&quot;&gt;&lt;b&gt;&#39;&amp;";
    let opts = pages::Landing {
        line: None,
        annexes: Vec::new(),
        now: 1793280030,
        domain: Some(bad.to_owned()),
        usage: String::new(),
        activity: String::new(),
        shell: Some(pages::Shell::bar(Some(bad), Vec::new())),
    };
    let pages = [
        pages::chat(Some(bad), None),
        pages::signin(bad, None),
        pages::ticket(bad, 7, Some(bad), None),
        pages::ticket_at(pages::TicketHome::Host, bad, 7, Some(bad), None),
        pages::factory(bad, "", None),
        pages::milestones(bad, Some(bad), None),
        landing_value(Some(&status()), &known(), &[FACTORY.to_owned()], &opts),
    ];
    for html in pages {
        assert!(html.contains(text), "{html}");
        assert!(!html.contains(bad), "{html}");
        assert!(!html.contains("{{") && !html.contains("{%"), "{html}");
        assert!(
            html.contains(&format!("tehas industry v{}", pages::version())),
            "{html}"
        );
    }
}

/// The pages whose scripts say the adapter's name hand it to them on the
/// body: it is the label industry hands in, its shipped entry's (from
/// industry's `the_shell_gives_the_scripts_the_label`, over the label
/// handed in with `set_adapter` in place of the entry industry reads).
#[test]
fn the_shell_gives_the_scripts_the_label() {
    crate::support::adapter();
    assert_eq!(pages::adapter_label(), crate::support::ADAPTER_LABEL);
    let body = format!("<body data-adapter=\"{}\">", pages::adapter_label());
    let host = pages::TicketHome::Host;
    for (page, html) in [
        ("chat", pages::chat(None, None)),
        ("ticket", pages::ticket("acme-web", 7, None, None)),
        (
            "ticket_at",
            pages::ticket_at(host, "acme-web", 7, None, None),
        ),
        ("milestones", pages::milestones("acme-web", None, None)),
        ("releases", pages::releases("acme-web", None, None)),
    ] {
        assert!(html.contains(&body), "{page}: {html}");
    }
}

/// The sign-in page's button names the adapter by the label handed in, as
/// the person signs in with it.
#[test]
fn the_sign_in_page_names_the_entrys_label() {
    crate::support::adapter();
    let html = pages::signin("/auth/signin?back=%2F", None);
    let button = format!("Sign in with {}</a>", pages::adapter_label());
    assert!(html.contains(&button), "{html}");
}

/// The milestones page says it reads the adapter by its label while its
/// script has not drawn yet.
#[test]
fn the_milestones_page_reads_the_adapter_by_its_label() {
    crate::support::adapter();
    let html = pages::milestones("acme-web", None, None);
    let reading = format!(
        "<div class=\"pad\">Reading {}.</div>",
        pages::adapter_label()
    );
    assert_eq!(html.matches(&reading).count(), 2, "{html}");
}

/// The texts that name the adapter take its label, and the rest a fixed
/// word: no line but a comment writes a provider's name in the files that
/// hold them (industry's list, over the files of it that are here: the
/// pages' templates and scripts, and the ticket page's parts).
#[test]
fn the_labelled_texts_name_no_provider() {
    let mut named = Vec::new();
    for (file, text) in [
        ("ticket_parts.rs", include_str!("../../src/ticket_parts.rs")),
        ("signin.html", include_str!("../../assets/signin.html")),
        (
            "milestones.html",
            include_str!("../../assets/milestones.html"),
        ),
        ("milestones.js", include_str!("../../assets/milestones.js")),
        (
            "industry-ticket.render.js",
            include_str!("../../assets/industry-ticket.render.js"),
        ),
        (
            "industry-chat-queue.model.js",
            include_str!("../../assets/industry-chat-queue.model.js"),
        ),
        (
            "industry-chat-talk.model.js",
            include_str!("../../assets/industry-chat-talk.model.js"),
        ),
    ] {
        for (n, line) in text.lines().enumerate() {
            if line.contains("GitHub") && !line.trim_start().starts_with("//") {
                named.push(format!("{file}:{}: {}", n + 1, line.trim()));
            }
        }
    }
    assert!(named.is_empty(), "{}:\n{}", named.len(), named.join("\n"));
}

/// The view site the frames below load from, and the version it serves.
const VIEW_ORIGIN: &str = "http://plant-a-view.tehas";
const VIEW_VERSION: &str = "0123456789abcdef";

/// The frame of the annex `plant-a`'s plugin `room`, its view `room`.
fn room_frame() -> pages::PluginFrame {
    pages::PluginFrame {
        name: "room".to_owned(),
        origin: VIEW_ORIGIN.to_owned(),
        version: VIEW_VERSION.to_owned(),
        src: format!("{VIEW_ORIGIN}/_v/{VIEW_VERSION}/plugin/room/dist/view/room.html"),
        annex: "plant-a".to_owned(),
        view: "room".to_owned(),
    }
}

/// A bar for `jules` that frames the room's view.
fn framing_room() -> pages::Shell {
    let frame = room_frame();
    pages::Shell::bar(
        Some("jules"),
        vec![pages::MenuEntry {
            label: "Room".to_owned(),
            href: frame.src.clone(),
            current: false,
            annex: None,
            view: Some(frame),
        }],
    )
}

/// The bar tells each framed view the annex its relay names, its view,
/// the theme and the locale, and no factory, as the bar is no factory's;
/// it loads the relay with the element, and hands the element nothing of
/// the person (industry's test of the same name, over a bar built here in
/// place of the one industry's view lists make).
#[test]
fn the_shell_bar_tells_each_framed_view_its_context_and_gives_it_the_relay() {
    let page = pages::room(Some(&framing_room()));
    let element = format!(
        "<tehas-plugin-view class=\"shell-nav-view\" name=\"room\" \
         src=\"{VIEW_ORIGIN}/_v/{VIEW_VERSION}/plugin/room/dist/view/room.html\" \
         data-annex=\"plant-a\" view=\"room\" theme=\"{}\" locale=\"{}\" \
         aria-label=\"Room\"></tehas-plugin-view>",
        pages::VIEW_THEME,
        pages::VIEW_LOCALE
    );
    assert!(page.contains(&element), "{page}");
    for script in [assets::PLUGIN_VIEW_JS, assets::SHELL_RELAY_WIRE_JS] {
        let tag = format!("<script type=\"module\" src=\"{script}\"></script>");
        assert_eq!(page.matches(&tag).count(), 1, "{script}: {page}");
    }
    assert!(!page.contains(" part="), "{page}");
    assert!(!page.contains("driver"), "{page}");
    let plain = pages::room(Some(&pages::Shell::bar(Some("jules"), Vec::new())));
    assert!(!plain.contains(assets::SHELL_RELAY_WIRE_JS), "{plain}");
    assert!(!plain.contains("plugin-view"), "{plain}");
    // The theme is the one the pages load, by its file's name, and the
    // locale the pages' own lang.
    assert_eq!(
        format!("theme-{}.css", pages::VIEW_THEME),
        interface_site::theme::THEME_NAME
    );
    assert!(
        page.contains(&format!("<html lang=\"{}\">", pages::VIEW_LOCALE)),
        "{page}"
    );
}

/// An annex's entry has the annex's name after its label, as text, and a framed
/// one in the frame's label too. One of the core's own has none.
#[test]
fn an_entry_of_an_annex_says_whose_it_is() {
    let entry = |label: &str, annex: Option<&str>| pages::MenuEntry {
        label: label.to_owned(),
        href: "/x".to_owned(),
        current: false,
        annex: annex.map(str::to_owned),
        view: None,
    };
    let framed = pages::MenuEntry {
        view: Some(room_frame()),
        ..entry("Room", Some("a<b"))
    };
    let entries = vec![entry("Chat", None), entry("Memos", Some("a<b")), framed];
    let page = pages::room(Some(&pages::Shell::bar(Some("jules"), entries)));
    let named = "<small class=\"shell-nav-of\">from a&lt;b</small>";
    for drawn in [
        "href=\"/x\">Chat</a>".to_owned(),
        format!("href=\"/x\">Memos {named}</a>"),
        format!("aria-label=\"Room from a&lt;b\"></tehas-plugin-view>{named}</span>"),
        "<span class=\"shell-nav-framed\"><tehas-plugin-view ".to_owned(),
    ] {
        assert_eq!(page.matches(&drawn).count(), 1, "{drawn}: {page}");
    }
    assert_eq!(page.matches("shell-nav-of").count(), 2, "{page}");
}

/// A view an annex's plugin opens as a page is one frame the size of the
/// page, told its annex, its view, the theme, the locale and the factory it
/// was opened for, under its label; with no factory it is told none (from
/// industry's view page test, over the page drawn here).
#[test]
fn a_view_page_frames_the_view_with_its_context() {
    let frame = room_frame();
    let bar = pages::Shell::bar(Some("jules"), Vec::new());
    let html = pages::view_page(&frame, "Room", Some("acme-web"), Some(&bar));
    let element = format!(
        "<tehas-plugin-view class=\"plugin-page-view\" name=\"room\" \
         src=\"{VIEW_ORIGIN}/_v/{VIEW_VERSION}/plugin/room/dist/view/room.html\" \
         data-annex=\"plant-a\" view=\"room\" theme=\"{}\" locale=\"{}\" part=\"acme-web\" \
         aria-label=\"Room\"></tehas-plugin-view>",
        pages::VIEW_THEME,
        pages::VIEW_LOCALE
    );
    assert_eq!(html.matches(&element).count(), 1, "{html}");
    assert_eq!(html.matches("plugin-page-view").count(), 1, "{html}");
    assert!(html.contains("<main class=\"plugin-page\">"), "{html}");
    assert!(
        html.contains("<title>Room · tehas industry</title>"),
        "{html}"
    );
    let header = "<header class=\"shell-bar\" data-login=\"jules\">";
    assert!(html.contains(header), "{html}");
    // The bar frames nothing, so the page loads the element's script and
    // the relay itself, once each.
    for script in [assets::PLUGIN_VIEW_JS, assets::SHELL_RELAY_WIRE_JS] {
        let tag = format!("<script type=\"module\" src=\"{script}\"></script>");
        assert_eq!(html.matches(&tag).count(), 1, "{script}: {html}");
    }
    // Nothing of the person goes to the element.
    let at = html.find("<tehas-plugin-view").unwrap();
    let end = at + html[at..].find("</tehas-plugin-view>").unwrap();
    assert!(!html[at..end].contains("jules"), "{html}");
    let html = pages::view_page(&frame, "Room", None, Some(&bar));
    assert!(html.contains("class=\"plugin-page-view\""), "{html}");
    assert!(!html.contains(" part="), "{html}");
    let html = pages::view_page(&frame, "Room", None, None);
    assert!(!html.contains("shell-bar"), "{html}");
    assert!(html.contains(assets::SHELL_RELAY_WIRE_JS), "{html}");
}

/// Where the bar frames a view already, it loads the element's script and
/// the relay, and the view page does not load them a second time.
#[test]
fn a_view_page_under_a_framing_bar_loads_the_scripts_once() {
    let frame = room_frame();
    let html = pages::view_page(&frame, "Room", Some("acme-web"), Some(&framing_room()));
    for script in [assets::PLUGIN_VIEW_JS, assets::SHELL_RELAY_WIRE_JS] {
        let tag = format!("<script type=\"module\" src=\"{script}\"></script>");
        assert_eq!(html.matches(&tag).count(), 1, "{script}: {html}");
    }
    assert_eq!(html.matches("plugin-page-view").count(), 1, "{html}");
    assert_eq!(html.matches("shell-nav-view").count(), 1, "{html}");
}

/// What a view page is given goes on it as text.
#[test]
fn a_view_page_writes_what_it_is_given_as_text() {
    let bad = "\"><b>'&";
    let text = "&quot;&gt;&lt;b&gt;&#39;&amp;";
    let frame = pages::PluginFrame {
        name: bad.to_owned(),
        origin: bad.to_owned(),
        version: bad.to_owned(),
        src: bad.to_owned(),
        annex: bad.to_owned(),
        view: bad.to_owned(),
    };
    let html = pages::view_page(&frame, bad, Some(bad), None);
    assert!(html.contains(text), "{html}");
    assert!(!html.contains(bad), "{html}");
    assert!(!html.contains("{{") && !html.contains("{%"), "{html}");
}

/// The relay's script is served by its hashed name, and the theme holds the
/// rules of a view opened as a page.
#[test]
fn the_relay_is_served_and_the_theme_sizes_a_view_page() {
    let (kind, bytes) = pages::asset(assets::SHELL_RELAY_WIRE_JS).unwrap();
    assert_eq!(kind, "text/javascript; charset=utf-8");
    assert_eq!(bytes, include_bytes!("../../assets/shell-relay.wire.js"));
    assert!(pages::hashed(assets::SHELL_RELAY_WIRE_JS));
    let (_, css) = pages::asset(assets::THEME_INDUSTRY_CSS).unwrap();
    let css = std::str::from_utf8(css).unwrap();
    assert!(css.contains(".plugin-page {"), "{css}");
    assert!(css.contains(".plugin-page-view {"), "{css}");
}
