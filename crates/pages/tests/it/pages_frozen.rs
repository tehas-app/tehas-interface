//! The frozen pages: the whole HTML of every page and panel that a function of this
//! crate draws, for fixed inputs, held to `tests/fixtures/pages-frozen.json` byte for
//! byte. To write the file again, for a change that means to change what a person
//! sees: `UPDATE_FROZEN=1 cargo test -p tehas-interface-pages --test it pages_frozen::`.
//!
//! The cases and their inputs are those of tehas-industry's own test of its frozen
//! pages (tehas-app/tehas-interface#20), under the same names, and three more. What industry's server
//! put around a drawing is the program's here: its test of the same name holds the
//! headers, the menu and the data beside a panel, and asks the running program for
//! the pages of [`signed_in`] and of [`signed_out`].
//!
//! What makes the bytes the same on every run: each moment is counted from [`NOW`],
//! and every input is written here, in `tests/recorded/frozen.rs` or in a fixture.
//! The foot's version is masked where it is the one that was handed in.
//!
//! What no case here reaches: in the Markdown, the depth limit of marks inside marks,
//! since there are fewer kinds than the limit, and a link found inside a link's text,
//! since that text ends at the first `]`; and the chart's axis with no round number
//! above its highest bar, which saturation rules out.

use interface_model::activity::Kept;
use interface_model::reading::FailureKind;
use interface_model::status::View;
use interface_model::usage::{Book, LiveLine, Usage};
use interface_model::{Known, TicketLinks};
use interface_site::markdown::{self, Refs};
use serde_json::{Map, Value, json};
use tehas_interface_pages::pages::{
    self, FactoryRow, MenuEntry, PluginFrame, RowEntry, Shell, TicketHome,
};
use tehas_interface_pages::{activity_panel, ticket_parts, usage};

use crate::frozen::{
    API, BAD, DAY, HOUR, MIN, NOW, ODD, WEB, acts, all_known, full_status, full_usage, hold, known,
    line, lines, live_lines, numbers_in_turn,
};
use crate::pages::VERSION_UNDER_TEST;
use crate::support::adapter;
use crate::support::line::line_rows;

const FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/pages-frozen.json"
);

/// The landing site's origin.
const LANDING: &str = "http://industry.example.org";

/// `page` with the version masked where the foot writes it, and only where it is the
/// one that was handed in: a foot with another one, or none, is no foot of the record.
fn masked(page: &str) -> String {
    page.replace(
        &format!("tehas industry v{VERSION_UNDER_TEST}</footer>"),
        "tehas industry v{version}</footer>",
    )
}

/// The drawings by the names of their cases.
#[derive(Default)]
struct Drawn(Map<String, Value>);

impl Drawn {
    fn put(&mut self, name: &str, html: &str) {
        let page = lines(&masked(html));
        let was = self.0.insert(name.to_owned(), page);
        assert!(was.is_none(), "two cases are called {name}");
    }
}

#[test]
fn every_page_and_panel_is_drawn_as_frozen() {
    pages::set_version(VERSION_UNDER_TEST);
    adapter();
    let mut d = Drawn::default();
    signed_in(&mut d);
    signed_out(&mut d);
    not_read(&mut d);
    statuses(&mut d);
    token_use(&mut d);
    fewer(&mut d);
    each_page(&mut d);
    parts_of_a_ticket(&mut d);
    markdown_drawn(&mut d);
    hold(FIXTURE, &d.0);
}

// The panels and the pages around them, as the program puts them together.

/// The token use as it was read last.
#[derive(Default)]
struct Numbers {
    read: Option<(Usage, i64)>,
    /// The colours of the models, kept from one answer to the next.
    book: Book,
    failed: bool,
    live: Option<LiveLine>,
}

impl Numbers {
    /// `answer`, read at `at`.
    fn set(&mut self, answer: Value, at: i64) {
        let read: Usage = serde_json::from_value(answer).expect("the numbers");
        usage::keep_colours(&mut self.book, &read);
        self.read = Some((read, at));
        self.failed = false;
    }

    /// `then` on the panel, of `factory` alone where one is named.
    fn panel<T>(&self, factory: Option<&str>, then: impl Fn(&usage::Panel<'_>) -> T) -> T {
        let Some((read, at)) = &self.read else {
            return then(match self.failed {
                true => &usage::Panel::Unavailable,
                false => &usage::Panel::Unread,
            });
        };
        let (mut read, mut book, mut live) = (read.clone(), self.book.clone(), self.live.clone());
        if let Some(factory) = factory {
            read = read.narrow(factory);
            usage::keep_colours(&mut book, &read);
            live = live.map(|l| usage::live_of(&l, factory));
        }
        then(&usage::Panel::Read {
            usage: &read,
            book: &book,
            age: NOW - at,
            failed: self.failed,
            live: live.as_ref(),
        })
    }

    /// The two blocks of a second of the live stream at `path`.
    fn second(&self, d: &mut Drawn, name: &str, path: &str, factory: Option<&str>) {
        let blocks = self.panel(factory, usage::live_parts);
        let (flight, graph) = blocks.expect("numbers");
        d.put(&format!("{path} flight, {name}"), &flight);
        d.put(&format!("{path} html, {name}"), &graph);
    }
}

/// What a landing page is drawn from: nothing read, for nobody, of an industry
/// whose settings name nothing, but for what a case says.
struct Landing {
    status: Option<Value>,
    known: Known,
    chats: &'static [&'static str],
    numbers: Numbers,
    activity: Kept,
    links: Option<String>,
    domain: Option<&'static str>,
    shell: Shell,
}

impl Default for Landing {
    fn default() -> Landing {
        Landing {
            status: None,
            known: Known::default(),
            chats: &[WEB, API],
            numbers: Numbers::default(),
            activity: Kept::default(),
            links: None,
            domain: Some("example.org"),
            shell: nobodys("/"),
        }
    }
}

impl Landing {
    fn put(&self, d: &mut Drawn, name: &str) {
        let status = self
            .status
            .as_ref()
            .map(|v| -> View { serde_json::from_value(v.clone()).expect("a status") });
        let links = TicketLinks {
            landing: self.links.clone(),
            repos: self.known.repos.clone(),
        };
        let factories = &self.known.factories;
        let opts = pages::Landing {
            now: NOW,
            domain: self.domain.map(str::to_owned),
            usage: self.numbers.panel(None, usage::section),
            activity: activity_panel::section(&self.activity, factories, &links, NOW),
            line: status.as_ref().map(|s| line_rows(s, NOW)),
            annexes: Vec::new(),
            shell: Some(self.shell.clone()),
        };
        let chats: Vec<String> = self.chats.iter().map(|f| (*f).to_owned()).collect();
        let html = pages::landing(status.as_ref(), &self.known, &chats, &opts);
        d.put(&format!("landing, {name}"), &html);
    }
}

fn entry(label: &str, href: &str, current: bool, view: Option<PluginFrame>) -> MenuEntry {
    MenuEntry {
        label: label.to_owned(),
        href: href.to_owned(),
        current,
        annex: None,
        view,
    }
}

/// The bar over `at` with these entries, each with `site` in front.
fn bar(login: Option<&str>, at: &str, site: &str, entries: &[(&str, &str)]) -> Shell {
    let of =
        |(label, href): &(&str, &str)| entry(label, &format!("{site}{href}"), *href == at, None);
    Shell::bar(login, entries.iter().map(of).collect())
}

/// The bar over `at` of who is not signed in.
fn nobodys(at: &str) -> Shell {
    let entries = [("Industry", "/"), ("Chat", "/chat")];
    Shell {
        sign_in: Some("/signin".to_owned()),
        ..bar(None, at, "", &entries)
    }
}

/// The bar over `at` of a person who may read both factories.
fn persons(at: &str, site: &str) -> Shell {
    let entries = [
        ("Industry", "/"),
        ("Chat", "/chat"),
        (API, "/factory/acme-api"),
        (WEB, "/factory/acme-web"),
    ];
    bar(Some("jules"), at, site, &entries).of_account(Some("1"))
}

/// That bar over the page `at` of `factory`, with the row of its pages: one of the two
/// has milestones, releases and a dashboard.
fn persons_of(factory: &str, at: &str, site: &str) -> Shell {
    let home = format!("/factory/{factory}");
    let mut shell = persons(&home, site);
    let way = |label: &str, page: &str| RowEntry {
        label: label.to_owned(),
        href: format!("{site}{page}"),
        current: page == at,
        annex: None,
        out: false,
    };
    let mut entries = vec![way("Overview", &home)];
    if factory == WEB {
        entries.push(way("Milestones", &format!("{home}/milestones")));
        entries.push(RowEntry {
            href: format!("{site}{home}/releases?menu"),
            ..way("Releases", &format!("{home}/releases"))
        });
    }
    entries.push(way("Chat", &format!("/chat/{factory}")));
    if factory == WEB {
        entries.push(RowEntry {
            href: "https://acme-web.example.org/".to_owned(),
            current: false,
            out: true,
            ..way("Dashboard \u{2197}", "")
        });
    }
    shell.row = Some(FactoryRow {
        factory: factory.to_owned(),
        entries,
    });
    shell
}

// Every page and panel.

/// Every page for a person, all of it read.
fn signed_in(d: &mut Drawn) {
    let login = Some("jules");
    let mut numbers = Numbers::default();
    numbers.set(full_usage(), NOW - 20);
    let activity = Kept {
        acts: Some(acts()),
        failed: None,
    };
    let all = Landing {
        status: Some(full_status()),
        known: all_known(),
        numbers,
        activity: activity.clone(),
        links: Some(LANDING.to_owned()),
        shell: persons("/", ""),
        ..Landing::default()
    };
    all.put(d, "everything read");
    d.put(
        "/usage.json panel, everything read",
        &all.numbers.panel(None, usage::body),
    );
    for (name, factory) in [("with its", WEB), ("without", API)] {
        let shell = persons_of(factory, &format!("/factory/{factory}"), "");
        let section = all.numbers.panel(Some(factory), usage::section);
        let html = pages::factory(factory, &section, Some(&shell));
        d.put(&format!("factory, {name} history"), &html);
    }
    let panel = all.numbers.panel(Some(WEB), usage::body);
    d.put(
        "/factory/acme-web/usage.json panel, with its history",
        &panel,
    );
    let tickets = format!("{LANDING}/f/acme-web/t/");
    let nowhere = persons("", "");
    let milestones = persons_of(WEB, "/factory/acme-web/milestones", "");
    let releases = persons_of(WEB, "/factory/acme-web/releases", "");
    for (name, html) in [
        (
            "milestones",
            pages::milestones(WEB, Some(&tickets), Some(&milestones)),
        ),
        (
            "releases, framed",
            pages::releases(WEB, Some(&tickets), None),
        ),
        (
            "releases, with the menu",
            pages::releases(WEB, Some(&tickets), Some(&releases)),
        ),
        (
            "sign-in's own page",
            pages::signin("/auth/signin", Some(&nowhere)),
        ),
        ("room", pages::room(Some(&persons("/room", "")))),
        ("chat", pages::chat(login, Some(&persons("/chat", LANDING)))),
    ] {
        d.put(name, &html);
    }

    let here = persons_of(WEB, "", "");
    let away = persons_of(WEB, "", LANDING);
    for (name, home, shell) in [
        ("ticket in the shell", TicketHome::Chat, &here),
        ("ticket on the chat's site", TicketHome::Chat, &away),
        ("ticket on its host site", TicketHome::Host, &away),
    ] {
        d.put(name, &pages::ticket_at(home, WEB, 42, login, Some(shell)));
    }

    // An origin that ends in `/` gives a ticket's link no second one.
    let entries = [
        ("Industry", "/"),
        ("Chat", "/chat"),
        (WEB, "/factory/acme-web"),
    ];
    let slashed = Landing {
        known: known(),
        chats: &[WEB],
        activity: Kept {
            acts: Some(acts()[..1].to_vec()),
            failed: None,
        },
        links: Some(format!("{LANDING}/")),
        shell: bar(login, "/", "", &entries).of_account(Some("1")),
        ..Landing::default()
    };
    slashed.put(d, "on an origin that ends in a slash");
}

/// What somebody who is not signed in gets in a page's place.
fn signed_out(d: &mut Drawn) {
    for (path, back) in [
        ("/", "/auth/signin?back=%2F"),
        (
            "/factory/acme-web?a=%3Cb%3E&c=1",
            "/auth/signin?back=%2Ffactory%2Facme-web",
        ),
        ("/signin", "/auth/signin?back=%2Fsignin"),
    ] {
        let html = pages::signin(back, Some(&nobodys(path)));
        d.put(&format!("signed out, {path}"), &html);
    }
}

/// Nothing read yet, and reads that failed before one worked.
fn not_read(d: &mut Drawn) {
    let mut page = Landing::default();
    page.put(d, "nothing read, no sign-in");
    d.put(
        "/usage.json panel, not read",
        &page.numbers.panel(None, usage::body),
    );
    page.known = known();
    page.numbers.failed = true;
    page.activity.failed = Some(activity_panel::why(FailureKind::Other).to_owned());
    page.put(d, "every first read failed");
    let section = page.numbers.panel(Some(WEB), usage::section);
    let html = pages::factory(WEB, &section, Some(&nobodys("")));
    d.put("factory, nothing read", &html);
    d.put("room, no sign-in", &pages::room(Some(&nobodys("/room"))));
    d.put(
        "chat, no sign-in",
        &pages::chat(None, Some(&nobodys("/chat"))),
    );

    // What the host's name gives: the title and the links beside a factory.
    let one = json!({"api": 2, "at": NOW, "pools": [{"name": "main", "ceiling": 1, "max_wait": 60,
        "factories": [{"name": WEB, "priority": "high", "tag": "v2.1.0", "running": 0, "held": 0}]}]});
    for (chats, name) in [(&[WEB][..], "with a chat"), (&[], "with no chat")] {
        for (on, domain) in [("a port", Some("example.org:8443")), ("a name alone", None)] {
            let page = Landing {
                status: Some(one.clone()),
                chats,
                domain,
                ..Landing::default()
            };
            page.put(d, &format!("on {on}, {name}"));
        }
    }
}

/// The panels drawn from the status alone, each state on a landing page with
/// nothing else on it.
fn statuses(d: &mut Drawn) {
    for (name, v) in each_status() {
        let page = Landing {
            status: Some(v),
            ..Landing::default()
        };
        page.put(d, name);
    }
}

/// Each state of the status, by its name.
fn each_status() -> Vec<(&'static str, Value)> {
    let failing = |name: &str, since: i64| json!({"name": name, "failing_since": since});
    let annex = |name: &str, reachable: Value, fault: Value, list: Value| {
        json!({"name": name, "factories": [], "release": null, "reachable": reachable,
               "view_list_at": list, "fault": fault, "plugins": [], "plugins_fault": null})
    };
    let disk = |holding: bool, stale: bool, host: Value, fs: Value| {
        json!({"host": host, "holding": holding, "why": format!("the pool: {BAD}"),
               "at": NOW, "stale": stale, "fs": fs})
    };
    [
        (
            "no pools, a turn ahead of the clock",
            json!({"at": NOW + 9}),
        ),
        (
            "every part working",
            json!({"liveness": [{"name": "workshop"}]}),
        ),
        (
            "parts failing for seconds, minutes, hours and days",
            json!({"liveness": [failing("a", NOW - 119), failing("b", NOW - 120),
                                failing("c", NOW - 2 * HOUR), failing("d", NOW - 2 * DAY),
                                failing("e", NOW + 60)]}),
        ),
        (
            "annexes, each way to be reached",
            json!({"annexes": [annex("a", json!(true), json!(null), json!(NOW)),
                               annex("b", json!(true), json!("late"), json!(null)),
                               annex("c", json!(false), json!(null), json!(null)),
                               annex("d", json!(null), json!("<b>"), json!(null)),
                               annex("e", json!(null), json!(null), json!(NOW - 3 * DAY))]}),
        ),
        (
            "the line alone, fresh",
            json!({"lines": [line(WEB, NOW - MIN)]}),
        ),
        (
            "a line with a record and a problem",
            json!({"lines": [{"factory": WEB, "record": line(WEB, NOW)["record"],
                              "problem": "half <read>"}]}),
        ),
        (
            "no hold on a host not known",
            json!({"disk": disk(false, false, json!(null), json!(null))}),
        ),
        (
            "a hold, its finding stale",
            json!({"disk": disk(true, true, json!(BAD), json!({"source": "/p",
                "mount": "/mnt/<pool>", "total": 2_199_023_255_552_u64, "free": 900}))}),
        ),
    ]
    .map(|(name, over)| {
        let mut v = json!({"api": 2, "at": NOW, "pools": []});
        for (k, x) in over.as_object().unwrap() {
            v[k] = x.clone();
        }
        (name, v)
    })
    .into()
}

/// The token panel in each state of its answer, and the blocks of a second.
fn token_use(d: &mut Drawn) {
    let mut n = Numbers::default();
    for state in numbers_in_turn() {
        n.set(state.answer, state.at);
        n.failed = state.failed;
        if let Some(name) = state.name {
            let name = format!("/usage.json panel, {name}");
            d.put(&name, &n.panel(None, usage::body));
        }
    }
    n.set(full_usage(), NOW);
    let live = |line: &Value| Some(serde_json::from_value(line.clone()).expect("a live line"));
    let all = live_lines();
    for (name, line) in &all {
        n.live = live(line);
        n.second(d, name, "/live", None);
    }
    n.live = live(&all[0].1);
    n.second(d, "its own line alone", "/factory/acme-web/live", Some(WEB));
    let page = Landing {
        known: known(),
        numbers: n,
        ..Landing::default()
    };
    page.put(d, "with a live line");
}

/// A landing page whose activity did not read after it once did, and one of
/// a single factory, which has no switch between factories.
fn fewer(d: &mut Drawn) {
    let page = Landing {
        known: known(),
        activity: Kept {
            acts: Some(Vec::new()),
            failed: Some(activity_panel::why(FailureKind::Locked).to_owned()),
        },
        ..Landing::default()
    };
    page.put(d, "the last reads failed");
    let page = Landing {
        known: Known {
            factories: [WEB.to_owned()].into(),
            ..Known::default()
        },
        ..Landing::default()
    };
    page.put(d, "one factory");
}

/// Each page's own function under a person's bar, whose menu frames a plugin's
/// view, and those a site serves with no bar, as in a frame or on the way to
/// the sign-in.
fn each_page(d: &mut Drawn) {
    // Industry's test had no case of these three, which stand in a page's place.
    let failed = pages::signin_failed(BAD, &format!("/auth/signin?back={BAD}"));
    d.put("a sign-in that failed", &failed);
    d.put("a page with no place to be drawn", &pages::busy(BAD));
    d.put("a page still being checked", &pages::checking(BAD));
    let frame = PluginFrame {
        name: BAD.to_owned(),
        origin: "https://obeya-view.example.org".to_owned(),
        version: "v1".to_owned(),
        src: format!("https://obeya-view.example.org/_v/v1/{BAD}"),
        annex: BAD.to_owned(),
        view: BAD.to_owned(),
    };
    let person = Shell::bar(
        Some("äiti<b>"),
        vec![
            entry("Industry", "/", true, None),
            entry(BAD, &format!("/{BAD}"), false, None),
            entry(BAD, "/framed", true, Some(frame.clone())),
        ],
    );
    let (shell, login) = (Some(&person), person.login.as_deref());
    let host = TicketHome::Host;
    let signin = format!("/a?b={BAD}");
    for (name, html) in [
        ("chat", pages::chat(login, shell)),
        ("ticket", pages::ticket(ODD, 7, login, shell)),
        ("ticket, host", pages::ticket_at(host, WEB, 7, login, shell)),
        ("sign-in", pages::signin(&signin, shell)),
        ("room", pages::room(shell)),
        ("factory", pages::factory(ODD, "<i>use</i>", shell)),
        ("milestones", pages::milestones(ODD, Some(BAD), shell)),
        ("milestones, GitHub's", pages::milestones(WEB, None, shell)),
        ("releases", pages::releases(ODD, Some(BAD), shell)),
        ("view", pages::view_page(&frame, BAD, Some(ODD), shell)),
    ] {
        d.put(&format!("drawn, {name}, a person's bar"), &html);
    }
    for (name, html) in [
        ("chat", pages::chat(None, None)),
        ("ticket", pages::ticket(ODD, 7, None, None)),
        ("sign-in", pages::signin(&signin, None)),
        ("releases, GitHub's", pages::releases(WEB, None, None)),
    ] {
        d.put(&format!("drawn, {name}, no bar"), &html);
    }
    d.put("escape", &pages::escape(BAD));
}

/// The ticket page's parts from its JSON.
fn parts_of_a_ticket(d: &mut Drawn) {
    for (name, v) in [
        ("everything on it", full_ticket()),
        ("locked and hostile", locked_ticket()),
        (
            "a first view",
            json!({"issue": 7, "title": "T", "partial": true, "assistant": {"on": false}}),
        ),
        (
            "a full view with little on it",
            json!({"issue": 7, "title": "T", "partial": false, "progress": {"stages": []},
                   "assistant": {"on": true}, "actions": [{"kind": "top", "text": "Top", "enabled": true}]}),
        ),
        ("no view at all", json!({})),
        (
            "a question it may not answer, and nothing said",
            json!({"issue": 7, "title": "T", "you": "jules", "assistant": {"on": false},
                   "url": "https://github.com/acme/acme-web/pull/7",
                   "question": {"why": "Only an <admin> may.", "answers": [{"choice": "a", "label": "Yes"}]},
                   "stop": {"answers": [{"choice": "retry", "label": "Retry"}]},
                   "logbook": [{"kind": "hold", "at": NOW, "who": "x", "more": 1,
                                "url": "https://github.com/acme/acme-web/pull/7#discussion_r1"}]}),
        ),
        (
            "locked, with the assistant on",
            json!({"issue": 7, "title": "T", "you": "jules", "lock": "It <runs>.",
                   "assistant": {"on": true},
                   "chat": [{"kind": "assistant", "id": 1, "at": NOW, "text": "a", "html": "<p>a</p>", "may_log": true}]}),
        ),
    ] {
        for (part, html) in ticket_parts::parts(&v) {
            d.put(&format!("ticket's {part}, {name}"), &html);
        }
    }
    // Each colour of the box, under each stage in turn.
    let tones = [
        "idea", "line", "plan", "prod", "review", "ship", "stop", "idle",
    ];
    for (i, tone) in tones.into_iter().enumerate() {
        let stage = json!({"name": "S", "mark": "now", "fact": {"text": ""}});
        let v = json!({"progress": {"stages": vec![stage; 6],
                                    "detail": {"at": i % 6, "tone": tone, "rows": []}}});
        let name = format!("ticket's progress, {tone} under stage {}", i % 6 + 1);
        d.put(&name, &ticket_parts::progress(&v));
    }
    // A stream sends a part again only when its HTML changed.
    let mut sent = ticket_parts::Sent::default();
    let mut v = full_ticket();
    let first = sent.changed(&v);
    v["title"] = json!("Renamed");
    let second = sent.changed(&v);
    for (name, events) in [("first", first), ("after a new title", second)] {
        let names: Vec<&str> = events.iter().map(|e| e.0).collect();
        d.put(&format!("the stream's parts, {name}"), &names.join("\n"));
    }
}

fn markdown_drawn(d: &mut Drawn) {
    for (name, refs) in [
        ("plain", Refs::Plain),
        ("tickets", Refs::Tickets),
        ("unlinked", Refs::Unlinked),
    ] {
        d.put(
            &format!("markdown, {name}"),
            &markdown::render(MARKDOWN, refs),
        );
        d.put(
            &format!("markdown's plain text, {name}"),
            &markdown::text(INLINE, refs),
        );
    }
    let each = |around: &dyn Fn(char) -> String, chars: &str| {
        chars.chars().map(around).collect::<Vec<_>>().join("\n")
    };
    for (name, text) in [
        (
            "what stands before a ticket",
            each(&|c| format!("{c}#7"), " \t([{\"',;:)]}.-/&!?_xé7#"),
        ),
        (
            "what stands after a ticket",
            each(&|c| format!("#7{c}"), " ([{\"',;:)]}.-/&!?_xé7#"),
        ),
        (
            "what ends an address",
            each(
                &|c| format!("https://example.org/a{c} b"),
                ".,;:!?)]'\"}-/&_<>",
            ),
        ),
        ("more forms", MORE_MARKDOWN.to_owned()),
    ] {
        d.put(
            &format!("markdown, {name}"),
            &markdown::render(&text, Refs::Tickets),
        );
    }
    let deep = |mark: &str| {
        let lines = (0..20).map(|i| mark.replace('@', &"  ".repeat(i)) + &format!("level {i}"));
        lines.collect::<Vec<_>>().join("\n")
    };
    let quotes = format!("{} too deep", ">".repeat(40));
    d.put(
        "markdown, past the depth",
        &markdown::render(&format!("{quotes}\n\n{}", deep("@- ")), Refs::Plain),
    );
}

const INLINE: &str = "#1 a#2 (#3), #04 #5x #6-7 #1234567890 \"#8\" #9. é#10 # <b>&\"'";

const MORE_MARKDOWN: &str = "### Three\n#### Four\n##### Five\n   ## Three spaces in\n\n___\n   ***\n\n\
| a |\n|--|\n||\n| b |\n\n||\n|--|\n\n+ plus\n+ more\n\n   > quoted, three in\n\n    > four in is text\n\n   ~~~\n   code\n   ~~~\n\
[a [b](https://example.org/1) c](https://example.org/2) **[in strong](https://example.org/3)**";

const MARKDOWN: &str = "# One #\r\n## Two C#\n###### Six\n####### seven\n#none\n    # indented\n\n\
A line with `co<de`, ``, **strong *em* <b>**, __under__, __a__b c__, snake__case__x, a_b_c, _em_, * no *, *yes*,\n\
~~gone~~, [a **link** https://x.example](https://example.org/?a=1&b=\"2\"), [empty](https://), [js](javascript:alert), []( x\n\
https://example.org/path). http://example.org <https://example.org/a> https://... `open **open\r\
#12 and #0, x#4 (#5) [#6](https://example.org/6)\n\n\
***\n- - -\n--\n\n\
> quoted **text**\n> > twice\n>\n> - in a list\nafter\n\n\
- one\n  goes on\n- two\n  - nested\n  1. numbered inside\n\n- three\n* same list\n\n\
7. seven\n8) eight\n\n1. first\n\n1234567890. no item\n-none\n\n\
```rust\nlet a = \"<b>\";\n\n# no heading\n```\n~~~\ntilde\n~~~\n\
| a | b **c** |\n|:--|--:|\n| 1 | 2 | 3 |\n| <i> |\n|| no table\n\n| a |\nnot a divider\n\n```\nleft open <b>";

/// A ticket's JSON with each stage, each part of the box, each row of the
/// chat and each entry of the logbook.
fn full_ticket() -> Value {
    let md = |t: &str| markdown::render(t, Refs::Tickets);
    let comment = "https://github.com/acme/acme-web/issues/7#issuecomment-1";
    let stage =
        |name: &str, mark: &str, fact: Value| json!({"name": name, "mark": mark, "fact": fact});
    let file = |kind: &str, size: u64, how: Value| json!({"kind": "file", "at": NOW, "who": "jules", "name": BAD, "file_kind": kind, "size": size, "how": how});
    json!({
        "factory": WEB, "issue": 7, "title": format!("A title {BAD}"), "you": "jules",
        "url": "https://github.com/acme/acme-web/issues/7", "partial": false, "lock": null,
        "state": {"says": "Waits <for> #3", "tone": "go"},
        "waits": {"text": "Waits for #3 & <b>."},
        "progress": {
            "stages": [
                stage("Idea", "done", json!({"text": ""})),
                stage("In line", "todo", json!({"text": "3rd", "ago": NOW - 60})),
                stage("Blueprint", "now", json!({"text": "", "ago": NOW - 60})),
                stage("Production", "stop", json!({"text": "step <4>"})),
                stage("Review", "wait", json!({"text": "", "at": NOW})),
                stage("Shipped", "end", json!(null))],
            "detail": {"at": 2, "tone": "plan", "ask": false, "ticks": {"at": 2, "total": 4}, "rows": [
                [{"kind": "what", "text": BAD}, {"kind": "text", "text": BAD},
                 {"kind": "value", "pre": "in <", "value": BAD, "post": ">"},
                 {"kind": "link", "pre": "by ", "text": "#4", "href": "http://example.org/?a=1&b=2", "post": "."},
                 {"kind": "link", "text": "#6", "href": "https://example.org/?a='1'"},
                 {"kind": "link", "text": "#5", "href": "https://"},
                 {"kind": "issues", "pre": "ahead: ", "issues": [3, 4], "more": 4},
                 {"kind": "issues", "issues": [3], "more": 0}],
                [{"kind": "since", "pre": "for ", "at": NOW - 60}, {"kind": "since"},
                 {"kind": "took", "pre": "took ", "seconds": 60}, {"kind": "took"},
                 {"kind": "tokens", "count": 999}, {"kind": "tokens", "count": 1_000},
                 {"kind": "tokens", "count": 999_999}, {"kind": "tokens", "count": 1_000_000},
                 {"kind": "tokens", "count": 1_499_999}, {"kind": "tokens", "count": 1_500_000}, {"kind": "tokens"},
                 {"kind": "round", "at": 2, "limit": 3}, {"kind": "round", "at": 3, "limit": 3, "stopped": true},
                 {"kind": "round", "at": 1}, {"kind": "round"}, {"kind": "script", "text": "x"}]]}},
        "assistant": {"on": true, "thinking": true},
        "question": {"answers": [{"choice": "a", "label": "Yes <b>"}, {"choice": "b", "label": "No"}]},
        "stop": {"why": "Only an <admin> may.", "answers": [{"choice": "retry", "label": "Retry"}]},
        "actions": [
            {"kind": "start", "text": "Start", "enabled": false, "why": "It <runs>."},
            {"kind": "hold", "text": "Hold", "enabled": true, "why": null},
            {"kind": "plan", "text": "Ask for a blueprint", "enabled": true, "why": ""}],
        "chat": [
            {"kind": "line", "at": NOW - 9, "text": "asked of #3 <b>", "logged": comment},
            {"kind": "line", "at": null, "text": "said"},
            {"kind": "say", "id": 1, "at": NOW, "who": "jules", "text": format!("see #3 {BAD}")},
            {"kind": "say", "id": 2, "at": NOW, "who": "jules<b>", "text": "posted", "logged": comment},
            {"kind": "say", "id": 3, "at": NOW, "who": "jules", "text": "shaped", "shaped": true},
            {"kind": "press", "id": 4, "at": NOW, "who": "jules", "text": "held it"},
            {"kind": "assistant", "id": 5, "at": NOW, "text": "**a**", "html": md("**a** #3"), "may_log": true},
            {"kind": "assistant", "id": 6, "at": NOW, "html": md("b"), "logged": "https://example.org/"},
            {"kind": "assistant", "id": 7, "at": NOW, "html": md("c"), "may_log": false},
            file("image", 1_023, json!("vision")), file("image", 1_024, json!("ocr")),
            file("text", 1_025, json!(null)), file("pdf", 1_048_575, json!(null)),
            file("pdf", 1_048_576, json!(null)), file("pdf", 1_572_864, json!(null)),
            {"kind": "propose", "text": "Hold <it>", "press": {"kind": "hold", "why": BAD}, "enabled": true},
            {"kind": "propose", "text": "Start", "press": {"kind": "start"}, "enabled": false, "why": "It <runs>."},
            {"kind": "edit", "title": BAD, "body": format!("{BAD}\n\nmore"), "shaped_with": ["a <skill>", "b"]},
            {"kind": "edit", "title": "T", "body": "", "saved": true}],
        "logbook": [
            {"kind": "opened", "at": NOW, "who": "jules", "url": "https://github.com/acme/acme-web/issues/7",
             "html": md("What it *asks*."), "more": 1_200},
            {"kind": "hold", "at": NOW, "who": BAD, "url": comment, "html": md(BAD), "more": 0},
            {"kind": "", "at": NOW, "who": "x", "url": "https://example.org/", "more": 3}],
    })
}

/// A ticket being worked on, with words no factory says and links that go
/// nowhere a page may lead.
fn locked_ticket() -> Value {
    let stage = json!({"name": BAD, "mark": "x onclick", "fact": {"text": BAD}});
    json!({
        "issue": 8, "title": BAD, "url": "https://github.com/acme/acme-web/issues/8?x",
        "state": {"says": BAD, "tone": BAD}, "lock": format!("A cycle runs {BAD}"),
        "progress": {"stages": vec![stage; 6], "detail": {"at": null, "tone": "x onclick",
            "ask": true, "ticks": {"at": 5, "total": 4}, "rows": [
                [{"kind": "what", "text": BAD},
                 {"kind": "link", "text": BAD, "href": "javascript:alert(1)"}]]}},
        "assistant": {"on": false},
        "actions": [{"kind": BAD, "text": BAD, "enabled": false}],
        "chat": [{"kind": "say", "id": 1, "at": NOW, "who": "jules", "text": "hi"}],
        "logbook": [{"kind": BAD, "at": null, "who": "x", "url": "javascript:x", "more": 3}],
    })
}
