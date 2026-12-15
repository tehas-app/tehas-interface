//! The Achievements panel, drawn: the tabs, the head line of each, the two
//! groups of cards, the medals, and what a card never shows, from the
//! workshop's `tests/it/achievements_panel.rs`. The rules of the cards
//! themselves belong to industry's `workshop_sync::cards`, whose tests stay
//! there; these start from a built `Cards`, which `support/achievements.rs`
//! works out as industry does, and check what the page gets. The moment is a
//! parameter, so nothing here reads a clock.

use std::collections::BTreeMap;

use interface_model::achievements::{Card, Cards, Mark, Tokens};
use serde_json::{Value, json};
use tehas_interface_pages::achievements_panel::{self, GROUP_MAX, Panel};
use tehas_interface_pages::pages::TicketLinks;

use crate::support::achievements::{
    self, Closed, Kept, Lines, MIN_ACTIVE_SECONDS, closed_by, closed_items, history_lines,
};

const WEB: &str = "acme-web";
const API: &str = "acme-api";
/// The moment the fixture is drawn at: 2026-11-03T12:00:00Z.
const NOW: &str = "2026-11-03T12:00:00Z";

fn at(text: &str) -> i64 {
    achievements::time(text).expect("a time the panel reads")
}

fn now() -> i64 {
    at(NOW)
}

/// The start of a run that worked `seconds` up to [`NOW`].
fn started(seconds: i64) -> String {
    chrono::DateTime::from_timestamp(now() - seconds, 0)
        .unwrap()
        .format("%Y-%m-%dT%H:%M:%SZ")
        .to_string()
}

fn fixture() -> Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/achievements-panel.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// What the fixture gave: closed issues and history lines by factory, the
/// gate's tokens by factory and issue, and the moment the page is drawn. Named
/// so the four parts are spoken of once.
struct Reads {
    issues: BTreeMap<String, Vec<Value>>,
    /// The history lines each factory answered with, `Vec::new()` for one that
    /// said it has none at all.
    answered: BTreeMap<String, Vec<Value>>,
    tokens: BTreeMap<String, achievements::IssueTokens>,
    at: i64,
}

/// The fixture's reads, as `cards` takes them, with the moment it is drawn.
fn reads() -> Reads {
    reads_from(&fixture())
}

/// `f`, the shape of the fixture, as `cards` takes them.
fn reads_from(f: &Value) -> Reads {
    let issues = object(&f["issues"], |v| {
        v.as_array()
            .unwrap_or_else(|| panic!("a factory's issues are a list: {v}"))
            .clone()
    });
    // A factory whose history answered `null` is kept in `answered` with no
    // lines, and left out of `lines`: the two are not the same read, and the
    // panel says "no history" for one and "no lines" for the other.
    let answered = object(&f["lines"], |v| match v.as_array() {
        Some(runs) => runs.clone(),
        None => {
            assert!(v.is_null(), "a factory's lines are a list or null: {v}");
            Vec::new()
        }
    });
    let tokens = object(&f["tokens"], |v| {
        achievements::read_tokens(
            &serde_json::from_value(v.clone()).expect("the fixture's by_issue reads"),
        )
    });
    Reads {
        issues,
        answered,
        tokens,
        at: at(f["now"].as_str().unwrap()),
    }
}

/// `runs` as one factory's read of its history, leaked so a test's map can
/// hold it for as long as it likes.
fn leaked(runs: &[Value]) -> &'static Lines {
    Box::leak(Box::new(history_lines(runs.to_vec(), false)))
}

fn object<T>(v: &Value, f: impl Fn(&Value) -> T) -> BTreeMap<String, T> {
    v.as_object()
        .expect("an object")
        .iter()
        .map(|(k, v)| (k.clone(), f(v)))
        .collect()
}

/// The fixture's cards: acme-web with its history, acme-api with none.
fn fixture_cards() -> Cards {
    let Reads {
        issues,
        answered,
        tokens,
        at,
    } = reads();
    let lines: BTreeMap<String, achievements::History> = answered
        .iter()
        .filter(|(f, _)| fixture()["lines"][f.as_str()].is_array())
        .map(|(f, runs)| (f.clone(), Some(leaked(runs)) as achievements::History))
        .collect();
    achievements::cards(&closed_by(&issues), &lines, &tokens, at)
}

/// The fixture's reads as the page keeps them, both having worked.
fn fixture_kept() -> Kept {
    let Reads {
        issues,
        answered,
        at,
        ..
    } = reads();
    let mut kept = Kept::default();
    for (factory, nodes) in &issues {
        kept.set_closed(factory, Closed::read(closed_items(nodes), at), at);
    }
    for (factory, runs) in &answered {
        let none = fixture()["lines"][factory.as_str()].is_null();
        kept.set_history(factory, history_lines(runs.clone(), none), at);
    }
    kept
}

/// The landing page's panel of the fixture's cards.
fn landing(cards: &Cards, kept: &Kept) -> String {
    let repos = BTreeMap::from([(WEB.to_owned(), "acme/web".to_owned())]);
    achievements_panel::section(&Panel::Read {
        cards,
        kept: &kept.read(),
        links: &TicketLinks {
            landing: Some("https://industry.example.org".to_owned()),
            repos,
        },
        factories: &[WEB.to_owned(), API.to_owned()],
        tabs: true,
        now: now(),
    })
}

/// A factory's own panel: one factory, no tabs.
fn factory_page(cards: &Cards, kept: &Kept, name: &str) -> String {
    achievements_panel::section(&Panel::Read {
        cards,
        kept: &kept.read(),
        links: &TicketLinks {
            landing: None,
            repos: BTreeMap::new(),
        },
        factories: &[name.to_owned()],
        tabs: false,
        now: now(),
    })
}

/// The card of a kept read whose closed-issue read has since broken: the state
/// the page keeps its last cards in, which is when `failed` marks a card. The
/// kept read is a day old and the failure the minute since it was tried again,
/// so the card is older than the failure and is drawn as one.
fn stale() -> String {
    let mut stale = Kept::default();
    stale.set_closed(
        WEB,
        Closed::read(closed_items(&[closed(1)]), now() - 86_400),
        now() - 86_400,
    );
    stale.closed_failed(WEB, "the socket closed".to_owned(), now() - 600);
    let mut c = card(1, WEB);
    c.closed_at = now() - 86_400;
    landing(&cards_of(vec![c]), &stale)
}

/// `v` of the fixture's reads: the cards, and the page that keeps them, both
/// reads of every factory having worked.
fn drawn_with(v: &Value) -> String {
    let Reads {
        issues,
        answered,
        tokens,
        at,
    } = reads_from(v);
    let lines: BTreeMap<String, achievements::History> = answered
        .iter()
        .filter(|(f, _)| v["lines"][f.as_str()].is_array())
        .map(|(f, runs)| (f.clone(), Some(leaked(runs)) as achievements::History))
        .collect();
    let cards = achievements::cards(&closed_by(&issues), &lines, &tokens, at);
    let mut kept = Kept::default();
    for (factory, nodes) in &issues {
        kept.set_closed(factory, Closed::read(closed_items(nodes), at), at);
    }
    for (factory, runs) in &answered {
        let none = v["lines"][factory.as_str()].is_null();
        kept.set_history(factory, history_lines(runs.clone(), none), at);
    }
    landing(&cards, &kept)
}

/// A card of the tests' own, with the least that draws a line.
fn card(issue: u64, factory: &str) -> Card {
    Card {
        factory: factory.to_owned(),
        issue,
        title: format!("Ticket {issue}"),
        description: String::new(),
        closed_at: now() - 3_600,
        epic: false,
        parts: Vec::new(),
        parts_done: 0,
        hours: Some(1.0),
        seconds: Some(3_600),
        throughput: None,
        lines: None,
        parts_per_day: None,
        success: None,
        mark: Mark::None,
        tokens: None,
    }
}

fn card_of(i: u64) -> Card {
    card(i, WEB)
}

fn cards_of(list: Vec<Card>) -> Cards {
    let mut cards = Cards::default();
    for c in list {
        if c.epic {
            cards.epics.push(c);
        } else {
            cards.tickets.push(c);
        }
    }
    cards
}

fn drawn(cards: Cards) -> String {
    landing(&cards, &Kept::default())
}

// --- the section and its tabs -------------------------------------------------

#[test]
fn the_panel_is_a_section_the_menu_picks_up() {
    let html = landing(&fixture_cards(), &fixture_kept());
    assert!(
        html.starts_with("<section class=\"panel achievements\" id=\"achievements\">"),
        "{html}"
    );
    assert!(html.contains("<h2>Achievements</h2>"), "{html}");
    assert!(html.ends_with("</section>\n"), "{html}");
    // `pages::tabs` reads the id off the section's first tag and the name off
    // its first <h2>, which is the panel-head's.
    let tag = &html[..html.find('>').unwrap()];
    assert!(tag.contains("id=\"achievements\""), "{tag}");
    assert!(
        html.contains("id=\"achievements\"><div class=\"panel-head\"><h2>Achievements"),
        "{html}"
    );
}

#[test]
fn the_tabs_are_all_checked_then_each_factory() {
    let html = landing(&fixture_cards(), &fixture_kept());
    assert!(
        html.contains("<input type=\"radio\" name=\"achievements\" value=\"\" checked>All"),
        "{html}"
    );
    assert!(
        html.contains("<input type=\"radio\" name=\"achievements\" value=\"acme-web\">acme-web"),
        "{html}"
    );
    assert!(html.contains("value=\"acme-api\">acme-api"), "{html}");
    for tab in ["", WEB, API] {
        assert!(
            html.contains(&format!("data-tab=\"{tab}\"")),
            "{tab}: {html}"
        );
    }
}

#[test]
fn every_tab_holds_its_own_cards_so_the_page_works_with_no_script() {
    let html = landing(&fixture_cards(), &fixture_kept());
    // The script only hides tabs; the drawing puts every one of them in the
    // page, each under its own heading.
    assert!(html.contains("<h3>acme-web</h3>"), "{html}");
    assert!(html.contains("<h3>acme-api</h3>"), "{html}");
    // The All tab holds both factories' cards, so a card of web is drawn twice.
    assert_eq!(html.matches("Cart totals").count(), 2, "{html}");
    assert_eq!(html.matches("Checkout rework").count(), 2, "{html}");
}

#[test]
fn a_factorys_page_has_its_own_panel_and_no_tabs() {
    let (cards, kept) = (fixture_cards(), fixture_kept());
    let html = factory_page(&cards, &kept, WEB);
    assert!(!html.contains("name=\"achievements\""), "{html}");
    assert!(!html.contains("<h3>"), "{html}");
    assert!(html.contains("Cart totals"), "{html}");
    assert!(!html.contains("alert(1)"), "{html}");
    // A factory's own tab never names its factory on a card.
    assert!(!html.contains("ach-factory"), "{html}");

    let api = factory_page(&cards, &kept, API);
    assert!(api.contains("alert"), "its own title: {api}");
    assert!(!api.contains("Cart totals"), "{api}");
}

#[test]
fn the_all_tab_names_the_factory_and_a_factory_tab_does_not() {
    let html = landing(&fixture_cards(), &fixture_kept());
    assert!(
        html.contains("<span class=\"ach-factory\">acme-api</span>"),
        "{html}"
    );
    // One per card of the All tab: the epic and the two tickets of acme-web,
    // and the one of acme-api. A factory's own tab draws none.
    assert_eq!(html.matches("ach-factory").count(), 4, "{html}");
    assert!(
        !factory_page(&fixture_cards(), &fixture_kept(), WEB).contains("ach-factory"),
        "{html}"
    );
}

// --- the head line ------------------------------------------------------------

#[test]
fn the_head_counts_epics_tickets_hours_tokens_and_success() {
    let html = landing(&fixture_cards(), &fixture_kept());
    let all = tab_html(&html, "");
    // Two epics (20 for web) and the tickets of both factories: 21, 22 and 7.
    assert!(
        all.contains("<b>1</b> epic and <b>3</b> tickets finished"),
        "{all}"
    );
    // web's four named runs: 1.5 h + 0.5 h + 1.0 h + 0.333 h of the plan.
    assert!(all.contains("<b>3.3</b> active hours"), "{all}");
    assert!(
        all.contains("<b>1,500</b> tokens for the 7 days (300 output, 1,200 input)"),
        "{all}"
    );
    // Three cycles: two went through (both parks on a merge, and the close).
    assert!(all.contains("<b>67%</b> of cycles went through"), "{all}");
}

#[test]
fn a_factory_with_no_history_says_so_in_place_of_hours_and_success() {
    let html = landing(&fixture_cards(), &fixture_kept());
    let api = tab_html(&html, API);
    assert!(api.contains("acme-api has no history"), "{api}");
    assert!(api.contains("are not known, and are not 0"), "{api}");
    assert!(!api.contains("active hours"), "{api}");
    assert!(!api.contains("went through"), "{api}");
    // It still counts what closed: the panel is not empty for it.
    assert!(
        api.contains("<b>0</b> epics and <b>1</b> ticket finished"),
        "{api}"
    );
}

#[test]
fn a_line_of_a_flow_the_panel_cannot_name_is_said_and_counts_nothing() {
    let html = landing(&fixture_cards(), &fixture_kept());
    let web = tab_html(&html, WEB);
    assert!(
        web.contains("could not read <b>1</b> of its history lines"),
        "{web}"
    );
}

#[test]
fn the_head_says_how_many_closed_issues_had_no_work_time() {
    let page = |issues: Vec<Value>| factory_page(&built(issues, one_run(1)), &Kept::default(), WEB);
    let one = page(vec![closed(1), closed(2)]);
    assert!(
        one.contains("<b>0</b> epics and <b>1</b> ticket finished"),
        "only the issue with work time is credited: {one}"
    );
    assert!(
        one.contains("<b>1</b> closed issue had no work time and is not counted."),
        "{one}"
    );
    let two = page(vec![closed(1), closed(2), closed(3)]);
    assert!(
        two.contains("<b>2</b> closed issues had no work time and are not counted."),
        "{two}"
    );
    let none = page(vec![closed(1)]);
    assert!(!none.contains("no work time"), "silent at 0: {none}");
}

#[test]
fn a_factory_the_page_has_never_read_says_so() {
    let cards = cards_of(vec![card(1, API)]);
    let mut kept = Kept::default();
    kept.set_closed(WEB, Closed::read(Vec::new(), now()), now());
    // The tab exists but the read holds nothing of it.
    let repos = BTreeMap::new();
    let html = achievements_panel::section(&Panel::Read {
        cards: &cards,
        kept: &kept.read(),
        links: &TicketLinks {
            landing: None,
            repos,
        },
        factories: &["stranger".to_owned()],
        tabs: true,
        now: now(),
    });
    assert!(html.contains("stranger has not been read yet"), "{html}");
}

// --- the groups ---------------------------------------------------------------

#[test]
fn epics_come_first_then_tickets_each_with_its_own_heading_and_count() {
    let html = landing(&fixture_cards(), &fixture_kept());
    let web = tab_html(&html, WEB);
    let at = |needle: &str| {
        web.find(needle)
            .unwrap_or_else(|| panic!("{needle}: {web}"))
    };
    assert!(at("Epics") < at("Tickets"), "{web}");
    assert!(
        at("<h4 class=\"ach-group\">Epics") < at("Checkout rework"),
        "{web}"
    );
    assert!(
        web.contains("<h4 class=\"ach-group\">Epics <span class=\"ach-count\">1</span>"),
        "{web}"
    );
    assert!(
        web.contains("<h4 class=\"ach-group\">Tickets <span class=\"ach-count\">2</span>"),
        "{web}"
    );
}

#[test]
fn a_group_with_none_says_so() {
    let cards = cards_of(vec![card(1, WEB)]);
    let html = drawn(cards);
    assert!(
        html.contains("No epics finished in the last 7 days."),
        "{html}"
    );
    // acme-api has no card: its tab says so of both groups.
    assert_eq!(
        html.matches("No epics finished in the last 7 days.")
            .count(),
        3,
        "{html}"
    );
    assert_eq!(
        html.matches("No tickets finished in the last 7 days.")
            .count(),
        1,
        "{html}"
    );
    // An empty group names no count: zero of nothing is not a count of cards.
    assert!(
        !html.contains("<h4 class=\"ach-group\">Epics <span"),
        "{html}"
    );
}

#[test]
fn a_group_shows_at_most_twenty_four_then_names_the_rest() {
    let many: Vec<Card> = (1..=GROUP_MAX as u64 + 9).map(card_of).collect();
    let html = drawn(cards_of(many));
    // GROUP_MAX in the All tab and GROUP_MAX again in web's own tab: the cap is
    // one group of one tab, not one per page.
    // Every card here is acme-web's, so its own tab draws the group again and
    // acme-api's draws nothing: the cap is one group of one tab, not one page.
    assert_eq!(
        html.matches("<li class=\"ach-card").count(),
        GROUP_MAX * 2,
        "{html}"
    );
    assert_eq!(html.matches("and 9 more tickets").count(), 2, "{html}");
    // The count names all of them, not the 24 drawn.
    assert_eq!(
        html.matches("<span class=\"ach-count\">33</span>").count(),
        2,
        "{html}"
    );
}

#[test]
fn exactly_the_most_a_group_holds_names_no_rest() {
    let many: Vec<Card> = (1..=GROUP_MAX as u64).map(|i| card(i, WEB)).collect();
    let html = drawn(cards_of(many));
    assert!(!html.contains("more tickets"), "{html}");
}

// --- a card -------------------------------------------------------------------

#[test]
fn an_epic_names_its_parts_done_of_all_its_parts() {
    let mut epic = card(20, WEB);
    epic.epic = true;
    epic.parts = vec![21, 22];
    epic.parts_done = 1;
    let html = drawn(cards_of(vec![epic]));
    assert!(html.contains("epic, 1 of 2 parts"), "{html}");
    assert!(html.contains("class=\"ach-card is-epic\""), "{html}");
}

#[test]
fn the_title_links_to_the_issue_only_when_the_settings_name_the_repository() {
    let html = landing(&fixture_cards(), &fixture_kept());
    assert!(
        html.contains(
            "<a class=\"ach-issue\" href=\"https://industry.example.org/f/acme-web/t/21\""
        ),
        "{html}"
    );
    // acme-api has no repository in the settings: the number stands alone.
    assert!(
        html.contains("<span class=\"ach-issue\">#7</span>"),
        "{html}"
    );
}

#[test]
fn every_value_of_a_card_is_escaped() {
    let mut c = card(1, WEB);
    c.title = "<script>alert(1)</script>".to_owned();
    c.description = "a \"quoted\" <b>body</b>".to_owned();
    let html = drawn(cards_of(vec![c]));
    for never in ["<script>", "<b>body</b>", "alert(1)</script>"] {
        assert!(!html.contains(never), "{never}: {html}");
    }
    assert!(html.contains("&lt;script&gt;"), "{html}");
    assert!(html.contains("&lt;b&gt;body&lt;/b&gt;"), "{html}");
}

#[test]
fn a_markdown_body_reaches_the_card_as_prose_and_a_link_keeps_its_text() {
    let html = landing(&fixture_cards(), &fixture_kept());
    // acme-api's body is one paragraph with a link: the words, not the target.
    let api = tab_html(&html, API);
    assert!(
        api.contains("Said &quot;plainly&quot;, with a link and nothing else."),
        "{api}"
    );
    assert!(!api.contains("example.org"), "{api}");
    // A body that is only a heading and a list of parts holds no prose.
    assert!(
        !tab_html(&html, WEB).contains("More words nobody reads"),
        "{html}"
    );
}

#[test]
fn hours_are_one_decimal_and_the_lines_and_hours_stand_under_the_rate() {
    let mut c = card(1, WEB);
    c.seconds = Some(3 * 3_600 + 30 * 60);
    c.hours = Some(3.5);
    c.parts_per_day = None;
    c.throughput = Some(420.0);
    c.lines = Some(1_260);
    let html = drawn(cards_of(vec![c]));
    assert!(
        html.contains("<dt>Active</dt><dd><b>3.5 h</b></dd>"),
        "{html}"
    );
    assert!(html.contains("<b>420</b> lines/h"), "{html}");
    assert!(html.contains("1,260 lines in 3.5 h"), "{html}");
}

#[test]
fn a_rate_below_ten_reads_with_one_decimal() {
    let mut c = card(1, WEB);
    c.parts_per_day = None;
    c.throughput = Some(9.4);
    c.lines = Some(28);
    let html = drawn(cards_of(vec![c]));
    assert!(html.contains("<b>9.4</b> lines/h"), "{html}");
}

#[test]
fn an_epic_rates_its_parts_per_active_day() {
    let mut epic = card(20, WEB);
    epic.epic = true;
    epic.parts = vec![21, 22];
    epic.parts_done = 2;
    epic.seconds = Some(2 * 86_400);
    epic.hours = Some(48.0);
    epic.parts_per_day = Some(1.0);
    epic.throughput = Some(10.0);
    epic.lines = None;
    let html = drawn(cards_of(vec![epic]));
    assert!(html.contains("<b>1.0</b> parts/day"), "{html}");
    assert!(html.contains("2 of 2 parts in 48.0 h"), "{html}");
}

#[test]
fn below_six_minutes_of_active_time_no_rate_is_shown() {
    let mut c = card(1, WEB);
    c.seconds = Some(MIN_ACTIVE_SECONDS - 1);
    c.throughput = None; // the rule leaves it out; the drawing must too
    let html = drawn(cards_of(vec![c]));
    assert!(!html.contains("Throughput"), "{html}");
}

#[test]
fn a_card_with_no_history_shows_no_hours_and_no_rate() {
    let mut c = card(1, WEB);
    c.hours = None;
    c.seconds = None;
    c.throughput = None;
    let html = drawn(cards_of(vec![c]));
    assert!(!html.contains("Active"), "{html}");
    assert!(!html.contains("0.0 h"), "{html}");
}

#[test]
fn the_medal_carries_its_word_so_it_does_not_rest_on_colour() {
    for (mark, word, class) in [
        (Mark::Gold, "Gold", "ach-gold"),
        (Mark::Silver, "Silver", "ach-silver"),
        (Mark::Bronze, "Bronze", "ach-bronze"),
    ] {
        let mut c = card(1, WEB);
        c.success = Some(50);
        c.mark = mark;
        let html = drawn(cards_of(vec![c]));
        assert!(
            html.contains(&format!("class=\"ach-mark {class}\"")),
            "{html}"
        );
        assert!(
            html.contains(&format!(
                "<span class=\"ach-mark {class}\"><i aria-hidden=\"true\"></i>{word}</span>"
            )),
            "{html}"
        );
        assert!(html.contains("<b>50%</b>"), "{html}");
    }
    // No mark: the percent alone, with no word beside it.
    let mut c = card(1, WEB);
    c.success = Some(20);
    c.mark = Mark::None;
    let html = drawn(cards_of(vec![c]));
    assert!(
        html.contains("ach-mark ach-none-mark\"><i aria-hidden=\"true\"></i></span>"),
        "{html}"
    );
}

#[test]
fn tokens_are_shown_only_when_they_are_recorded() {
    let mut c = card(1, WEB);
    let html = drawn(cards_of(vec![c.clone()]));
    assert!(!html.contains("Tokens"), "{html}");
    c.tokens = Some(Tokens {
        input: 1200,
        output: 300,
    });
    let html = drawn(cards_of(vec![c]));
    assert!(
        html.contains("<dt>Tokens</dt><dd>300 output, 1,200 input</dd>"),
        "{html}"
    );
}

#[test]
fn an_epic_shows_no_tokens_when_one_part_has_none() {
    // The rule of `cards`: an epic sums its parts only when every part has a
    // row, so the drawing never shows a sum that is a guess.
    let cards = fixture_cards();
    let epic = cards
        .epics
        .iter()
        .find(|c| c.issue == 20)
        .expect("the fixture's epic");
    assert_eq!(epic.tokens, None, "22 has no row");
    let html = landing(&cards, &fixture_kept());
    let block = epic_card(&html, 20);
    assert!(!block.contains("<dt>Tokens</dt>"), "{block}");
}

#[test]
fn a_card_says_how_long_ago_it_was_closed() {
    let html = landing(&fixture_cards(), &fixture_kept());
    let block = epic_card(&html, 20);
    // Closed 2026-11-02T09:00:00Z, drawn at 12:00:00Z the next day: 27 hours.
    assert!(
        block.contains("datetime=\"2026-11-02T09:00:00Z\""),
        "{block}"
    );
    assert!(block.contains("27 h ago"), "{block}");
}

#[test]
fn a_failed_read_keeps_the_cards_and_says_when() {
    let Reads { issues, .. } = reads();
    let mut kept = fixture_kept();
    let failed = now() - 600;
    kept.closed_failed(
        WEB,
        "GitHub answered 502 to the closed issues query".to_owned(),
        failed,
    );
    let html = landing(&fixture_cards(), &kept);
    // The head names the failure and its age.
    assert!(
        html.contains("acme-web's closed issues did not read (10 min ago)"),
        "{html}"
    );
    assert!(
        html.contains("acme-web's closed issues did not read (10 min ago)"),
        "{html}"
    );
    // The cards of that factory say their read failed, and the other's do not.
    assert!(
        epic_card(&html, 20).contains("read failed 10 min ago"),
        "{html}"
    );
    assert!(!epic_card(&html, 7).contains("read failed"), "{html}");
    // The issues are still the last they gave.
    assert!(html.contains("Checkout rework"), "{html}");
    assert!(!issues.is_empty());
}

#[test]
fn a_card_closed_after_the_failure_says_nothing_about_it() {
    let mut kept = fixture_kept();
    // The read failed before the card was closed, so the card is not stale.
    kept.closed_failed(WEB, "the socket closed".to_owned(), now() - 86_400 * 30);
    let html = landing(&fixture_cards(), &kept);
    assert!(!epic_card(&html, 20).contains("read failed"), "{html}");
}

#[test]
fn a_history_that_did_not_answer_keeps_its_hours_and_says_the_read_broke() {
    let mut kept = fixture_kept();
    kept.history_failed(
        API,
        "the gate's factory history exited 77".to_owned(),
        now() - 7_200,
    );
    let html = landing(&fixture_cards(), &kept);
    assert!(
        // Every value the page shows is escaped, the gate's reason with the rest.
        html.contains(
            "acme-api's history did not read (2 h ago): the gate&#39;s factory history exited 77."
        ),
        "{html}"
    );
    // The note names the broken read and its age; the tab keeps the state the
    // last good answer gave, which for the fixture's acme-api is no history.
    let api = tab_html(&html, API);
    assert!(api.contains("acme-api has no history"), "{api}");
}

/// Without `[archive]` the history is never read: each tab says it is not set
/// up, which is neither a factory with no history nor a read that broke.
#[test]
fn with_the_history_off_each_tab_says_history_is_not_set_up() {
    let Reads {
        issues, tokens, at, ..
    } = reads();
    let cards = achievements::cards(&closed_by(&issues), &BTreeMap::new(), &tokens, at);
    let mut kept = Kept {
        history_off: true,
        ..Kept::default()
    };
    for (factory, nodes) in &issues {
        kept.set_closed(factory, Closed::read(closed_items(nodes), at), at);
    }
    let html = landing(&cards, &kept);
    for name in [WEB, API] {
        let tab = tab_html(&html, name);
        assert!(
            tab.contains(&format!(
                "History is not set up: industry.toml has no [archive], so {name}'s hours"
            )),
            "{tab}"
        );
        assert!(!tab.contains("has no history"), "{tab}");
        assert!(!tab.contains("active hours"), "{tab}");
    }
    assert!(!html.contains("did not read"), "{html}");
}

// --- before the first read ----------------------------------------------------

#[test]
fn before_the_first_read_the_panel_says_so_and_shows_no_tabs() {
    let html = achievements_panel::section(&Panel::Unread);
    assert!(html.contains("have not been read yet"), "{html}");
    assert!(html.contains("every 10 minutes"), "{html}");
    assert!(!html.contains("ach-switch"), "{html}");
    assert!(!html.contains("ach-tab"), "{html}");
    assert!(html.contains("<h2>Achievements</h2>"), "{html}");
}

#[test]
fn nothing_names_a_read_time_when_nothing_was_read() {
    let html = drawn(Cards::default());
    assert!(!html.contains("Read "), "{html}");
}

#[test]
fn the_note_of_a_fresh_read_is_one_sentence_and_no_more() {
    // Every read of the page worked and the page is drawn at the moment they
    // came in, so the note is that sentence alone: it must open and close like
    // one, and not run into the age the way a fragment without its period does.
    let mut kept = Kept::default();
    kept.set_closed(WEB, Closed::read(closed_items(&[closed(1)]), now()), now());
    kept.set_history(WEB, history_lines(Vec::new(), false), now());
    let html = landing(&fixture_cards(), &kept);
    assert!(
        html.contains("<p class=\"usage-note\">Read 0 s ago.</p>"),
        "{html}"
    );
}

#[test]
fn the_note_of_an_old_read_names_the_age_and_no_failure() {
    let mut kept = Kept::default();
    kept.set_closed(
        WEB,
        Closed::read(closed_items(&[closed(1)]), now() - 7_200),
        now() - 7_200,
    );
    kept.set_history(WEB, history_lines(Vec::new(), false), now() - 7_200);
    let html = landing(&fixture_cards(), &kept);
    assert!(
        html.contains("<p class=\"usage-note\">Read 2 h ago.</p>"),
        "{html}"
    );
}

/// The note names the older of the two reads: neither number is newer than
/// the page's claim.
#[test]
fn the_note_names_the_older_of_the_two_reads() {
    let mut kept = Kept::default();
    kept.set_closed(
        WEB,
        Closed::read(closed_items(&[closed(1)]), now()),
        now() - 3_600,
    );
    kept.set_history(WEB, history_lines(Vec::new(), false), now() - 7_200);
    let html = landing(&fixture_cards(), &kept);
    assert!(
        html.contains("<p class=\"usage-note\">Read 2 h ago.</p>"),
        "{html}"
    );
    kept.set_history(WEB, history_lines(Vec::new(), false), now());
    let html = landing(&fixture_cards(), &kept);
    assert!(
        html.contains("<p class=\"usage-note\">Read 60 min ago.</p>"),
        "{html}"
    );
}

// --- helpers ------------------------------------------------------------------

/// One tab's markup, up to the next.
fn tab_html<'a>(html: &'a str, key: &str) -> &'a str {
    let start = html
        .find(&format!("data-tab=\"{key}\""))
        .unwrap_or_else(|| panic!("no tab {key}: {html}"));
    let rest = &html[start..];
    let end = rest[1..].find("data-tab=\"").map_or(rest.len(), |e| e + 1);
    &rest[..end]
}

/// One card's `<li>`.
fn epic_card(html: &str, issue: u64) -> String {
    let mark = format!("#{issue}</a>");
    let plain = format!("#{issue}</span>");
    let at = html
        .find(&mark)
        .or_else(|| html.find(&plain))
        .unwrap_or_else(|| panic!("no card {issue}: {html}"));
    let start = html[..at].rfind("<li ").unwrap();
    let end = html[at..].find("</li>").unwrap() + at + 5;
    html[start..end].to_owned()
}

#[test]
fn a_factory_head_lines_only_its_own_rows_of_by_issue() {
    // The gate's `by_issue` is by factory and issue, so the tokens of a tab
    // are its own factory's rows and no other's: a head that added a second
    // factory's rows would print a figure this factory never spent.
    let mut f = fixture();
    f["tokens"][API] = json!({ "7": { "input": 4000, "output": 900 } });
    let html = drawn_with(&f);
    let web = tab_html(&html, WEB);
    assert!(
        web.contains("<b>1,500</b> tokens for the 7 days (300 output, 1,200 input)"),
        "{web}"
    );
    // acme-api's 4,900, and neither of the two figures it is made of: the All
    // tab is where both factories belong.
    for never in ["4,900", "4,000", "900"] {
        assert!(!web.contains(never), "{never} in {web}");
    }
    let all = tab_html(&html, "");
    assert!(
        all.contains("<b>6,400</b> tokens for the 7 days (1,200 output, 5,200 input)"),
        "{all}"
    );
    // The other factory's tab holds its own tokens, not this one's. The head
    // line of a factory with no history does not print tokens at all, so the
    // card is where its own rows show.
    let api = tab_html(&html, API);
    assert!(
        api.contains("<dt>Tokens</dt><dd>900 output, 4,000 input</dd>"),
        "{api}"
    );
    for never in ["6,400", "1,500", "1,200 input"] {
        assert!(!api.contains(never), "{never} in {api}");
    }
}

fn closed(n: u64) -> Value {
    json!({"__typename": "Issue", "number": n, "title": "T", "state": "CLOSED",
           "stateReason": "COMPLETED", "closedAt": NOW, "body": "",
           "labels": {"nodes": []}, "subIssues": {"nodes": []},
           "closedByPullRequestsReferences": {"nodes": []}})
}

#[test]
fn the_head_of_a_factory_is_its_own_and_the_all_tab_adds_them() {
    // Heads are built by the rule, which the cards' tests own; the drawing says
    // what a head of nothing is: nothing finished, and no hours, not an empty
    // panel with no word at all.
    let Reads {
        issues,
        answered,
        tokens,
        at,
    } = reads();
    let none: BTreeMap<String, achievements::History> = BTreeMap::new();
    let only_api: BTreeMap<String, Vec<Value>> =
        BTreeMap::from([(API.to_owned(), issues[API].clone())]);
    let cards = achievements::cards(&closed_by(&only_api), &none, &BTreeMap::new(), at);
    // No history given at all: the factory cannot say it worked on anything, so
    // every closed issue is drawn and the head counts them.
    assert!(cards.epics.is_empty());
    assert_eq!(cards.tickets.len(), 1);
    let html = landing(&cards, &Kept::default());
    assert!(
        html.contains("<b>0</b> epics and <b>1</b> ticket finished"),
        "{html}"
    );
    // Nothing was read of acme-web, so its tab says so rather than showing a
    // blank grid.
    assert!(html.contains("acme-web has not been read yet"), "{html}");
    assert!(!answered.is_empty());
    assert!(tokens.contains_key(WEB));
}

#[test]
/// The whole panel of one factory's page, printed for reading: a person's eye
/// is the only check that the words say what the fixture holds.
fn a_factorys_whole_panel_reads_as_one_factory() {
    let html = factory_page(&fixture_cards(), &fixture_kept(), WEB);
    println!("{html}");
    // No tabs at all on a factory's page, and its cards name no factory.
    assert!(!html.contains("ach-switch"), "{html}");
    assert!(!html.contains("ach-factory"), "{html}");
    // acme-web's own numbers, taken from its head alone: acme-api's one ticket
    // would make it read "1 ticket", and its tokens would join the sum.
    assert!(
        html.contains("<b>1</b> epic and <b>2</b> tickets finished"),
        "{html}"
    );
    assert!(html.contains("<b>3.3</b> active hours"), "{html}");
    assert!(
        !html.contains("A &lt;script&gt;alert(1)&lt;/script&gt;"),
        "the other factory's ticket: {html}"
    );
}

// --- what the panel is not ----------------------------------------------------

#[test]
fn a_panel_draws_every_class_and_a_dead_rule_is_caught() {
    // A rule of the panel's own that styles nothing drawn is a rule nobody
    // reads, and the one place the two lists can be set beside each other.
    // Every group of the fixture is drawn, so each of these appears once at
    // least; a class the drawing drops is caught here.
    let css = std::fs::read_to_string(assets().join("chat.css")).expect("chat.css");
    let mut html = landing(&fixture_cards(), &fixture_kept());
    // Three states the fixture alone does not reach: more cards than a group
    // draws, a card of a read that has broken, and a card with no medal.
    let html_of_many = drawn(cards_of(
        (1..=GROUP_MAX as u64 + 1).map(|i| card(i, WEB)).collect(),
    ));
    assert!(html_of_many.contains("ach-more"), "and N more");
    html.push_str(&html_of_many);
    html.push_str(&stale());
    assert!(html.contains("ach-stale"), "a card whose read failed");
    let mut unmarked = card(2, WEB);
    unmarked.mark = Mark::None;
    unmarked.success = Some(20);
    html.push_str(&drawn(cards_of(vec![unmarked])));
    let rules = classes_of(&css);
    assert!(!rules.is_empty(), "no .ach-* rule to check");
    for class in rules {
        assert!(
            html.contains(&format!("{class}\"")) || html.contains(&format!("{class} ")),
            ".{class} is drawn by nothing",
        );
    }
}

#[test]
fn the_switch_and_its_rules_stand_together() {
    // The script shows one tab at a time by putting `is-switched` on the panel,
    // and the sheet has no other way to hide a tab: `.ach-tab[hidden]` is what
    // makes `view.hidden` bite, and the two `.is-switched` rules hide the switch
    // before the script has run and the tab heading once it has. Drop any one
    // and a page with the script shows an empty panel with no error. The
    // `classes_of` walk cannot see them (no `ach-` token on the state class), so
    // this is the seam named in its doc, not a live rule that test reads.
    let css = std::fs::read_to_string(assets().join("chat.css")).expect("chat.css");
    for rule in [
        ".achievements:not(.is-switched) .ach-switch",
        ".achievements.is-switched .ach-tab h3",
        ".ach-tab[hidden]",
    ] {
        assert!(css.contains(rule), "{rule} is not in the sheet: {css}");
    }
    // And the precondition the toggle tests for: `body` gives a checked All
    // radio only when it draws the switch, so `again` and the class agree.
    let html = landing(&fixture_cards(), &fixture_kept());
    assert!(
        html.contains("class=\"usage-switch ach-switch\"")
            && html.contains("name=\"achievements\" value=\"\" checked>All"),
        "a panel with a switch must check All: {html}"
    );
}

/// Every `.ach-*` selector of a style sheet. A class is kept when its first
/// token is `ach-*`, so the drawing's state classes (`is-epic`) and the
/// script's attribute selector are checked by the base class they follow.
///
/// What it does not reach, and so what `the_switch_and_its_rules_stand_together`
/// pins by hand: the two `.is-switched` rules and `.ach-tab[hidden]`, which the
/// script's toggle depends on but which carry no `ach-` token for this walk.
///
/// What it does not do, and what keeps the check honest: a selector spans one
/// line (a rule that opens across lines is read as none), comments are not
/// stripped (a class named only in a comment would go unclaimed, not masked),
/// and a rule of a media query contributes its own class. The classes are then
/// matched as whole strings, so `.ach-mark i` asks the drawing for `ach-mark`
/// and nothing about the `i` under it: the drawing's own tests hold what each
/// element is.
fn classes_of(css: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in css.lines() {
        // A line holding no `{` opens nothing and is no selector: that leaves
        // out the `@media (max-width: 900px) {` of a media query, which holds
        // no class of the panel anyway, and any line of a rule's declarations.
        let Some(rule) = line.split('{').next().map(str::trim) else {
            continue;
        };
        if !rule.contains("ach-") {
            continue;
        }
        for part in rule.split([',', ' ', '>']) {
            let name = part.split([':', '[']).next().unwrap_or("");
            // A compound selector is checked by its `.ach-*` token: the state
            // class (`is-epic`) and the script's `[hidden]` belong to it.
            for token in name.split('.') {
                if let Some(rest) = token.strip_prefix("ach-")
                    && !out.iter().any(|seen: &String| seen == rest)
                {
                    out.push(format!("ach-{rest}"));
                }
            }
        }
    }
    out
}

/// The assets the pages link, so the style sheet is read beside the HTML the
/// panel draws.
fn assets() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets")
}

#[test]
fn a_merged_pull_request_gives_the_changed_lines_and_the_rate() {
    // The chain the ticket's throughput line is made of: a merged PR with a
    // diff, enough active time, and the two figures the card prints.
    let cards = built(vec![closed_with_pr(1, 120, 40)], vec![run(1, 3_600)]);
    let c = cards.tickets.iter().find(|c| c.issue == 1).expect("a card");
    let rate = c;
    assert_eq!(rate.lines, Some(160));
    assert_eq!(rate.throughput, Some(160.0), "160 lines in one hour");
    let html = landing(&cards, &Kept::default());
    assert!(html.contains("160 lines in 1.0 h"), "{html}");
}

#[test]
fn a_ticket_with_no_merged_pull_request_draws_no_throughput_line() {
    // `rate.lines` is `Some(changed)` exactly when a throughput is drawn, so
    // `under`'s "no merged pull request" arm is not reachable through the
    // drawing: a ticket with no merged PR has no lines, no throughput, and no
    // throughput line at all. This pins that, so the word is not made
    // always-true (or always-absent) by a reader of #375/#376 that misreads
    // `merged` — the line is simply not drawn, which is what the invariant
    // `throughput.is_some() == lines.is_some()` guarantees.
    let cards = built(vec![closed(1)], vec![run(1, 3_600)]);
    let c = cards.tickets.iter().find(|c| c.issue == 1).expect("a card");
    let rate = c;
    assert_eq!(rate.lines, None, "no pull request, no lines");
    assert_eq!(rate.throughput, None, "no lines, no throughput");
    let html = landing(&cards, &Kept::default());
    assert!(
        !html.contains("Throughput"),
        "a ticket with no lines draws no throughput line: {html}"
    );
    assert!(!html.contains("no merged pull request"), "{html}");
    // A merged PR of zero changed lines is the same case through the reader: no
    // lines to divide, so no line is drawn — not "0 lines", which would imply a
    // rate that is not there.
    let cards = built(vec![closed_with_pr(2, 0, 0)], vec![run(2, 3_600)]);
    let c = cards.tickets.iter().find(|c| c.issue == 2).expect("a card");
    let rate = c;
    assert_eq!(rate.lines, None, "a merged PR of no diff is no lines");
    assert_eq!(rate.throughput, None, "no diff, no rate");
    let html = landing(&cards, &Kept::default());
    assert!(!html.contains("0 lines"), "no phantom zero rate: {html}");
    assert!(!html.contains("Throughput"), "{html}");
}

/// A closed node whose one pull request was merged with a diff of `additions`
/// and `deletions`: the four keys `changed_lines` reads, and nothing else.
fn closed_with_pr(n: u64, additions: u64, deletions: u64) -> Value {
    let mut node = closed(n);
    node["closedByPullRequestsReferences"]["nodes"] = json!([
        {"number": 9, "merged": true, "mergedAt": NOW, "additions": additions, "deletions": deletions}
    ]);
    node
}

#[test]
fn a_broken_closed_read_says_why_and_the_reason_is_escaped() {
    // The note says why the closed-issue read broke, as the history one did:
    // the reason is text the panel did not write, so it is escaped.
    let mut kept = Kept::default();
    kept.set_closed(
        WEB,
        Closed::read(closed_items(&[closed(1)]), now() - 86_400),
        now() - 86_400,
    );
    kept.closed_failed(WEB, "the gate said \"<nope>\"".to_owned(), now() - 600);
    let mut c = card(1, WEB);
    c.closed_at = now() - 86_400;
    let html = landing(&cards_of(vec![c]), &kept);
    assert!(
        html.contains(
            "acme-web's closed issues did not read (10 min ago): the gate said &quot;&lt;nope&gt;&quot;"
        ),
        "{html}"
    );
    // The card itself still marks itself as one the page is keeping.
    assert!(html.contains("read failed 10 min ago"), "{html}");
}

#[test]
fn a_long_failure_reason_is_cut_and_the_page_stays_a_page() {
    let mut kept = Kept::default();
    kept.set_closed(
        WEB,
        Closed::read(closed_items(&[closed(1)]), now() - 600),
        now() - 600,
    );
    kept.history_failed(WEB, "/x".repeat(4_000), now() - 600);
    let html = landing(&cards_of(vec![card(1, WEB)]), &kept);
    assert!(html.contains("/x/x/x"), "{html}");
    let note = html
        .split("<p class=\"usage-note\">")
        .nth(1)
        .expect("the note")
        .split("</p>")
        .next()
        .unwrap();
    assert!(
        note.chars().count() < 600,
        "the note is {} long",
        note.chars().count()
    );
}

/// The cards of closed issues seen against the history lines the gate gave.
fn built(issues: Vec<Value>, runs: Vec<Value>) -> Cards {
    let mut by = BTreeMap::new();
    by.insert(WEB.to_owned(), issues);
    let mut lines = BTreeMap::new();
    lines.insert(WEB.to_owned(), Some(leaked(&runs[..])));
    achievements::cards(&closed_by(&by), &lines, &BTreeMap::new(), now())
}

fn one_run(n: u64) -> Vec<Value> {
    vec![run(n, 3_600)]
}

/// A cycle that ended, and worked `s` seconds of the window.
fn run(n: u64, s: i64) -> Value {
    json!({"kind": "work", "issue": n, "started": started(s), "outcome": "closed", "ended": NOW})
}

#[test]
fn with_the_landing_site_known_the_title_links_to_the_ticket_page() {
    let cards = cards_of(vec![card(1, WEB)]);
    let repos = BTreeMap::from([(WEB.to_owned(), "acme/web".to_owned())]);
    let html = achievements_panel::section(&Panel::Read {
        cards: &cards,
        kept: &Kept::default().read(),
        links: &TicketLinks {
            landing: Some("https://industry.example.org/".to_owned()),
            repos,
        },
        factories: &[WEB.to_owned()],
        tabs: false,
        now: now(),
    });
    // The ticket's page in the shell, on the landing site, and not the
    // factory site's old address, which only redirects there (#2098).
    let page = format!("href=\"https://industry.example.org/f/{WEB}/t/1\"");
    assert!(html.contains(&page), "{html}");
    assert!(!html.contains("/host/ticket/"), "{html}");
    assert!(!html.contains("github.com"), "{html}");
}
