//! The pages as plain data in and markup out, from the workshop's
//! `tests/it/pages.rs` at v2.1.0-beta.2: the tests that call the moved
//! `pages::` functions directly. The tests that answer through the router
//! (`workshop::web::App`) and the tests that draw the staying half
//! (`landing`, its `Landing` and `ObeyaLinks`, `pool_panel`, `factory_row`,
//! `endpoints`, `features`, `disk_panel`, and the panels of usage, record
//! and alerts) stay in industry with those functions. Every dropped test is
//! named in the pull request that moved this file (tehas-interface#9).

use tehas_interface_pages::pages;

/// The version both tests below hand in. `set_version` sets a `OnceLock`,
/// so one name for the whole file: whichever test gets there first, the
/// pages then read the same version and the foot writes it.
const VERSION_UNDER_TEST: &str = "2.2.0-alpha.1-a6";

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

#[test]
fn the_framed_ticket_page_has_no_top_bar_and_no_foot() {
    let html = pages::ticket_frame("acme-web", 7, "https://acme.example.org");
    assert!(
        html.contains(" data-frame=\"1\" data-parent=\"https://acme.example.org\">"),
        "{html}"
    );
    assert!(!html.contains("class=\"topbar\""), "{html}");
    assert!(!html.contains("class=\"foot"), "{html}");
    assert!(html.contains("data-login=\"\""), "{html}");
    let html = pages::ticket("acme-web", 7, None, None);
    assert!(html.contains("class=\"topbar\""), "{html}");
    assert!(html.contains("<footer class=\"foot slim\">"), "{html}");
    assert!(!html.contains("data-frame"), "{html}");
    assert!(!html.contains("class=\"who\""), "{html}");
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
/// own syntax is left for a browser to see. (Written for here: industry's
/// test drew the landing page too and read `pages::VERSION` — `landing`
/// and its `Landing` stay in industry, and the version is handed in with
/// `set_version`, so the drawn set is the seven pages the Interface owns.)
#[test]
fn every_page_writes_what_it_is_given_as_text() {
    pages::set_version(VERSION_UNDER_TEST);
    let bad = "\"><b>'&";
    let text = "&quot;&gt;&lt;b&gt;&#39;&amp;";
    let pages = [
        pages::chat(Some(bad), None),
        pages::signin(bad, None),
        pages::ticket(bad, 7, Some(bad), None),
        pages::ticket_at(pages::TicketHome::Host, bad, 7, Some(bad), None),
        pages::ticket_frame(bad, 7, bad),
        pages::factory(bad, "", "", true, None),
        pages::milestones(bad, Some(bad), None),
    ];
    for html in pages {
        assert!(html.contains(text), "{html}");
        assert!(!html.contains(bad), "{html}");
        assert!(!html.contains("{{") && !html.contains("{%"), "{html}");
        assert!(
            html.contains(&format!("tehas industry v{}", pages::version()))
                || html.contains("data-frame=\"1\""),
            "{html}"
        );
    }
}
