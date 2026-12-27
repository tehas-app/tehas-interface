//! The page table against tehas-industry at the recorded commit. The sync
//! copies four of its files here, and they are read as text: `web.rs`, which
//! names every route, `web/reader.rs`, the read gate, the recorded answers, and
//! the cases that say what was asked for each, as the answers hold a name and
//! no path.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use sha2::{Digest, Sha256};
use tehas_interface_pages::assets::{CHAT_CSS, TICKET_CSS};
use tehas_interface_pages::pages;
use tehas_interface_pages::routes::{Handler, Site, core_routes};
use tehas_interface_routes::{
    Audience, Kind, Method, Methods, Part, Prefix, Registration, Table, build, is_plain,
};

const WEB: &str = include_str!("../fixtures/industry/web.rs.txt");
const READER: &str = include_str!("../fixtures/industry/reader.rs.txt");
const CASES: &str = include_str!("../fixtures/industry/route_snapshots.rs.txt");
const ANSWERS: &str = include_str!("../fixtures/route-snapshots.json");

/// `chat.css` as industry's recorded cases name it. Ours has another name, as
/// the rules of the achievements panel are out here
/// (tehas-app/tehas-industry#3128) and in industry 2.2 they are not.
const RECORDED_CHAT_CSS: &str = "/chat.c4943ef1.css";

/// `ticket.css` as they name it, for the same reason: the rules of the
/// ticket's chat are out here (tehas-app/tehas-industry#3129).
const RECORDED_TICKET_CSS: &str = "/ticket.5ee00acc.css";

/// The routes of the ticket's chat, which industry 2.2 has and which left the
/// pages here with it (tehas-app/tehas-industry#3129).
const GONE: [(Site, &str, &str); 3] = [
    (Site::Landing, "POST", "/api/{}/ticket/{}/say"),
    (Site::Chat, "POST", "/api/{}/ticket/{}/say"),
    (Site::Host, "POST", "/api/ticket/{}/say"),
];

/// The route of the program's own, which industry's pages do not have: what a
/// factory holds for a person.
const OWN: (Site, &str, &str) = (Site::Landing, "GET", "/factory/{}/held.json");

/// The recorded answer of the queue to a program with no sign-in. The table's
/// queue is a person's.
const QUEUE_FOR_NOBODY: &str = "chat queue millwright";

/// The recorded answers of the releases to who is not signed in. They were
/// open to all; now they follow their repository, and industry's own test
/// names these records as out of date (`CUT_CASES`).
const RELEASES_WERE_OPEN: [&str; 3] = [
    "factory releases gate",
    "factory releases page",
    "factory releases.json",
];

/// A method, `*` for any, and a path with `{}` for each name. A path that
/// ends in `/` is all below it.
type Asked = (String, String);

fn table(site: Site) -> Table {
    build(core_routes(site).into_iter().map(|r| r.registration))
        .expect("the core's routes do not clash")
}

/// The item of `web.rs` whose first line begins with `start`, to its closing
/// brace.
fn item(start: &str) -> &'static str {
    item_of(WEB, start)
}

fn item_of(file: &'static str, start: &str) -> &'static str {
    let line = format!("\n{start}");
    assert_eq!(file.matches(&line).count(), 1, "the file has one `{start}`");
    let text = &file[file.find(&line).expect("one") + 1..];
    let indent = &start[..start.len() - start.trim_start().len()];
    let close = format!("\n{indent}}}\n");
    let end = text.find(&close).expect("the item ends");
    &text[..end + close.len()]
}

/// What an axum router of `web.rs` registers: the method, the path and the
/// handler's name. It reads the first method of each `.route(` alone, so
/// [`the_source_is_the_one_that_was_read`] holds the routers whole.
fn routed(start: &str) -> Vec<(Asked, &'static str)> {
    let routes = item(start).split(".route(").skip(1);
    routes
        .map(|route| {
            let (path, answer) = route.split_once(',').expect("a path and an answer");
            let path = match path.trim().strip_prefix('"') {
                Some(literal) => literal.trim_end_matches('"'),
                None => constant(path.trim()),
            };
            let (method, rest) = answer.trim().split_once('(').expect("a method");
            let method = match method {
                "any" => "*".to_owned(),
                one => one.to_uppercase(),
            };
            let handler = rest.split(')').next().expect("a handler");
            ((method, shape(path)), handler)
        })
        .collect()
}

fn constant(name: &str) -> &'static str {
    let start = format!("\nconst {name}: &str = \"");
    let (_, rest) = WEB.split_once(&start).expect(name);
    rest.split('"').next().expect(name)
}

/// `path` with each name left empty, and axum's `{*rest}` as a tree.
fn shape(path: &str) -> String {
    let segment = |s: &str| match s {
        "{*rest}" => String::new(),
        s if s.starts_with('{') => "{}".to_owned(),
        s => s.to_owned(),
    };
    path.split('/').map(segment).collect::<Vec<_>>().join("/")
}

/// The arms of the `match`es on a path's segments in a function of `web.rs`,
/// each with the text up to the next. An arm for a `rest` stands for the words
/// that `rest` is matched with: those of `ticket_route` for a ticket's, else
/// the function's own.
fn arms(start: &str) -> BTreeMap<Asked, String> {
    let (mut whole, mut words) = (Vec::new(), Vec::new());
    let text = item(start);
    let is_arm = |line: &&str| {
        let starts = ["(&Method::", "(_, ", "["];
        starts.iter().any(|s| line.trim().starts_with(s))
    };
    let lines: Vec<&str> = text.lines().collect();
    for (at, line) in lines.iter().enumerate().filter(|(_, line)| is_arm(line)) {
        let (head, first) = line.trim().split_once(" =>").expect(line);
        let more = lines[at + 1..].iter().take_while(|line| !is_arm(line));
        let answer = [&first].into_iter().chain(more).copied();
        let answer = answer.collect::<Vec<_>>().join("\n");
        let method = match head.strip_prefix("(&Method::") {
            Some(rest) => rest.split(',').next().expect(line),
            None if head.ends_with(" if get") => "GET",
            None if head.ends_with(" if post") => "POST",
            None => "*",
        };
        let method = method.to_owned();
        let Some((_, segments)) = head.split_once('[') else {
            let word = head.split('"').nth(1).expect(line);
            words.push((method, word.to_owned(), answer));
            continue;
        };
        let segments = segments.split(']').next().expect(line).split(", ");
        whole.push((method, segments.collect::<Vec<_>>(), answer));
    }
    if whole.is_empty() {
        let words = words.into_iter();
        return words.map(|(m, w, answer)| ((m, w), answer)).collect();
    }
    let mut asked = BTreeMap::new();
    for (method, segments, answer) in whole {
        let (rest, named) = match segments.as_slice() {
            [named @ .., "rest"] => (true, named),
            named => (false, named),
        };
        let segment = |s: &&str| match s.strip_prefix('"') {
            Some(word) => format!("/{}", word.trim_end_matches('"')),
            None => "/{}".to_owned(),
        };
        let path: String = named.iter().map(segment).collect();
        if !rest {
            asked.insert((method, path), answer);
        } else if named.contains(&"\"ticket\"") {
            let tails = arms("    async fn ticket_route<B>(").into_iter();
            asked.extend(tails.map(|((m, w), answer)| ((m, format!("{path}/{w}")), answer)));
        } else {
            let tails = words.iter().cloned();
            asked.extend(tails.map(|(m, w, answer)| ((m, format!("{path}/{w}")), answer)));
        }
    }
    asked
}

/// The sites a sign-in handler answers on, by its first look at the site. On
/// the others it answers as `h_auth_other`.
fn sign_in_sites(handler: &str) -> &'static [Site] {
    if handler == "h_auth_other" {
        return &Site::ALL;
    }
    let text = item(&format!("async fn {handler}("));
    let mut lines = text.lines().map(str::trim);
    let guard = lines.find(|l| l.contains("ctx.site"));
    match guard.expect(handler) {
        "if !matches!(ctx.site, Site::Chat | Site::Host(_)) {" => &[Site::Chat, Site::Host],
        "if !matches!(ctx.site, Site::Industry | Site::Chat) {" => &[Site::Landing, Site::Chat],
        "if matches!(ctx.site, Site::Factory(_)) {" => &Site::ALL,
        "if ctx.site != Site::Industry {" => &[Site::Landing],
        other => panic!("{handler} looks at the site in a new way: {other}"),
    }
}

/// Every route industry's source has on `site`, but for those the module's
/// page leaves out, with the text that answers it: an arm's, or a handler's
/// with its name.
fn industrys(site: Site) -> BTreeMap<Asked, String> {
    let mut asked = match site {
        Site::Landing => arms("    async fn dispatch("),
        Site::Chat => arms("    async fn chat_data<B>("),
        Site::Host => arms("    async fn host_site("),
    };
    let mut add = |a: Asked, handler: &str| {
        let text = item(&format!("async fn {handler}("));
        let before = asked.insert(a, text.to_owned());
        assert_eq!(before, None, "{handler}'s route has another answer");
    };
    if site == Site::Landing {
        for (a, handler) in routed("fn landing_router(") {
            add(a, handler);
        }
    }
    if site != Site::Host {
        for (a, handler) in routed("fn site_router(") {
            add(a, handler);
        }
    }
    for (a, handler) in routed("fn auth_router(") {
        if sign_in_sites(handler).contains(&site) {
            add(a, handler);
        }
    }
    // The relay of the framed views, which the module's page leaves out.
    let all = asked.len();
    asked.retain(|(_, path), _| !path.starts_with("/relay/"));
    assert_eq!(all - asked.len(), if site == Site::Landing { 2 } else { 0 });
    for (at, method, path) in GONE {
        if at == site {
            let was = asked.remove(&(method.to_owned(), path.to_owned()));
            assert!(was.is_some(), "{path} is not in the copy, and leaves GONE");
        }
    }
    asked
}

/// How industry's source calls the function a [`Handler`] stands for.
fn called(handler: Handler) -> &'static str {
    match handler {
        Handler::Landing => ".landing(",
        Handler::ShellSignin => "fn h_shell_signin(",
        Handler::Room => "fn h_room(",
        Handler::ChatRedirect => "fn h_chat_redirect(",
        Handler::UsageJson => ".usage_json(",
        Handler::LandingLive => ".live_stream(None)",
        Handler::FactoryPage => ".factory_page(",
        Handler::FactoryUsage => ".factory_usage(",
        Handler::FactoryHeld => panic!("no page of industry's asks for this"),
        Handler::FactoryLive => ".live_stream(Some(",
        Handler::MilestonesPage => "fn h_milestones_page(",
        Handler::MilestonesJson => ".milestones_json(",
        Handler::PressMilestone => ".press_milestone(",
        Handler::ReleasesPage => ".releases_page(",
        Handler::ReleasesJson => ".releases_json(",
        Handler::ShellTicketPage => ".shell_ticket_page(",
        Handler::ViewPage => "fn h_view_page(",
        Handler::ChatTicketPage => ".ticket_page(",
        Handler::HostTicketPage => ".host_ticket_page(",
        Handler::TicketJson => ".ticket_json(",
        Handler::TicketEvents => ".ticket_events(",
        Handler::TicketAct => ".ticket_act(",
        Handler::ChatPage => ".chat_page(",
        Handler::Factories => ".factories(",
        Handler::Lines => ".lines(",
        Handler::Events => ".events(",
        Handler::Queue => ".queue_json(",
        Handler::MoveQueue => ".move_queue(",
        Handler::Waits => ".waits_json(",
        Handler::PressWait => ".press_wait(",
        Handler::Say => ".say(",
        Handler::Control => ".control(",
        Handler::PostMessage => ".post_message(",
        Handler::MessageAnswer => ".message_answer(",
        Handler::Health => "fn h_health(",
        Handler::AuthSignin => "fn h_signin(",
        Handler::AuthCallback => "fn h_callback(",
        Handler::AuthSignout => "fn h_signout(",
        Handler::AuthPass => "fn h_pass(",
        Handler::AuthTake => "fn h_take(",
        Handler::AuthFrame => "fn h_frame(",
        Handler::AuthOther => "fn h_auth_other(",
    }
}

#[test]
fn the_table_names_the_routes_and_handlers_of_industrys_source() {
    for site in Site::ALL {
        let industrys = industrys(site);
        let mut ours = BTreeSet::new();
        for route in core_routes(site) {
            let asked = asked(&route.registration);
            let (method, path) = asked.split_once(' ').expect("a method and a path");
            let one = (method.to_owned(), shape(path));
            if let Some(answer) = industrys.get(&one) {
                let name = called(route.handler);
                assert!(answer.contains(name), "{site:?} {asked}: not {name}");
            }
            assert!(ours.insert(one), "{site:?} has {asked} twice");
        }
        let mut industrys: BTreeSet<Asked> = industrys.into_keys().collect();
        let (at, method, path) = OWN;
        if at == site {
            let own = (method.to_owned(), path.to_owned());
            assert!(industrys.insert(own), "{path} is industry's too");
        }
        assert_eq!(ours, industrys, "{site:?}: ours, then industry's");
    }
}

/// Whether a `GET` of these segments follows its repository: the arms of
/// `page_factory` in `web/reader.rs`, as they stand there. Its hash is with
/// the others below.
fn follows(site: Site, parts: &[&str]) -> bool {
    match site {
        Site::Landing => matches!(
            parts,
            ["factory", _]
                | [
                    "factory",
                    _,
                    "milestones"
                        | "milestones.json"
                        | "releases"
                        | "releases.json"
                        | "usage.json"
                        | "live",
                ]
                | ["f", _, "t", _]
                | ["chat", _]
                | ["api", _, "ticket", _, ..]
        ),
        Site::Chat => matches!(
            parts,
            [_, "ticket", _]
                | ["chat", _]
                | ["api", _, "ticket", _, ..]
                | ["api", _, "lines" | "events" | "queue" | "waits"]
        ),
        Site::Host => matches!(parts, ["ticket", _] | ["api", "ticket", _, ..]),
    }
}

/// Each `GET` of industry's read gate follows its repository, and so does the
/// program's own, and nothing else does.
#[test]
fn what_the_read_gate_answers_follows_its_repository() {
    let get = Methods::from_iter([Method::Get]);
    let mut seen = 0;
    for site in Site::ALL {
        for route in core_routes(site) {
            let is = &route.registration;
            let path = is.prefix.as_str();
            let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
            let own = route.handler == Handler::FactoryHeld;
            let gate = is.methods == get && (follows(site, &parts) || own);
            let word = is.audience == Audience::FollowsRepository;
            assert_eq!(word, gate, "{site:?} {}", asked(is));
            seen += usize::from(word);
            // On a host site the host names the factory.
            assert!(!word || site == Site::Host || is.prefix.names("factory"));
        }
    }
    assert_eq!(seen, 23);
}

/// A press is a person's: no route but a `GET` is open to more than the
/// signed in, the sign-in's own and a sender's message apart.
#[test]
fn the_sign_in_is_public_and_a_press_needs_a_person() {
    use Audience::{FollowsRepository, Public, SignedIn};
    let get = Methods::from_iter([Method::Get]);
    for site in Site::ALL {
        for route in core_routes(site) {
            let is = &route.registration;
            let path = is.prefix.as_str();
            let may: &[Audience] = if path == "/auth" || path.starts_with("/auth/") {
                &[Public]
            } else if is.methods == get {
                &[Public, SignedIn, FollowsRepository]
            } else if route.handler == Handler::PostMessage {
                &[Public]
            } else {
                &[SignedIn]
            };
            assert!(may.contains(&is.audience), "{site:?} {}", asked(is));
        }
    }
}

#[test]
fn the_streams_are_industrys() {
    assert_eq!(
        but_for(|_, route| !route.stream),
        [
            (Site::Landing, Handler::LandingLive, "GET /live"),
            (
                Site::Landing,
                Handler::FactoryLive,
                "GET /factory/{factory}/live"
            ),
            (
                Site::Landing,
                Handler::TicketEvents,
                "GET /api/{factory}/ticket/{n}/events"
            ),
            (
                Site::Chat,
                Handler::TicketEvents,
                "GET /api/{factory}/ticket/{n}/events"
            ),
            (Site::Chat, Handler::Events, "GET /api/{factory}/events"),
            (
                Site::Host,
                Handler::TicketEvents,
                "GET /api/ticket/{n}/events"
            ),
        ]
        .map(|(site, handler, asked)| (site, handler, asked.to_owned()))
    );
}

/// The routers whose routes are read above, and the factory site's, which is
/// left out. A fifth would be a route nobody read.
#[test]
fn every_router_of_industrys_source_is_known() {
    let known = [
        "fn landing_router(",
        "fn site_router(",
        "fn auth_router(",
        "fn factory_router(",
    ];
    // Those four, the two of a fallback alone, and the door that merges the
    // sign-in's.
    assert_eq!(WEB.matches("Router::new()").count(), 7);
    let routes: usize = known.iter().map(|r| routed(r).len()).sum();
    assert_eq!(WEB.matches(".route(").count(), routes);
    let left_out: Vec<String> = routed("fn factory_router(")
        .into_iter()
        .map(|((_, path), _)| path)
        .collect();
    assert_eq!(
        left_out,
        [
            "/host/bridge.json",
            "/host/obeya/ticket/{}",
            "/host/ticket/{}"
        ]
    );
}

/// What the routes' names do not say: the routers whole, which road a request
/// takes, who passes the gate, and the handlers whose checks [`Handler`]
/// names, with what holds those checks. A person read these for the table and
/// its words. When one changes, read it again, correct the table, and only
/// then write the new hash.
#[test]
fn the_source_is_the_one_that_was_read() {
    const GATE: [(&str, &str); 3] = [
        ("pub(super) fn page_factory(", "7dfccfbc8f3046b8"),
        ("pub(super) fn answers_get(", "d78a95c6ba9a5888"),
        ("    pub(super) async fn page_gate(", "d3812164c7ca40ce"),
    ];
    const READ: [(&str, &str); 65] = [
        ("enum Site {", "ac88a4f738ab0806"),
        ("fn site(", "64f7dcd29fc3209c"),
        ("fn mover_of(", "793e2417e6e95785"),
        ("fn asked_of_table(", "648efda03cbaf907"),
        ("fn landing_asked_of_table(", "02a9d063a93a6660"),
        ("fn obeya_door(", "f9e69dc818d6ea4f"),
        ("fn relay_route(", "147b58f381d59071"),
        ("async fn h_view_page(", "cfc52e28424bbcef"),
        ("    fn millwright_queue(", "b5a85be5abd6cefb"),
        ("pub fn plain_path(", "2fdd505dbf16f337"),
        ("fn site_router(", "31b4d3eb1391aff3"),
        ("fn host_router(", "1f9e026596c29603"),
        ("fn landing_router(", "556466b682fec1bd"),
        ("fn chat_router(", "009879b3822826ae"),
        ("fn auth_router(", "09a9e1e5cfa1a70c"),
        ("async fn gate_layer(", "d815170147910179"),
        ("async fn h_dispatch(", "29a59a847b979bc8"),
        ("async fn h_chat_data(", "9928803fff715797"),
        ("async fn h_take(", "7e51494e970f7915"),
        ("async fn h_signout(", "c53556cc642bec12"),
        ("async fn h_frame(", "4027238c9c7527d5"),
        ("async fn h_pass(", "f5a17aaf62f87161"),
        ("async fn h_signin(", "bb1ada5c48e82c05"),
        ("async fn h_callback(", "569234459346b646"),
        ("async fn h_auth_other(", "07aab04e6e664e91"),
        ("    fn releases_json(", "5657ab6976fb4e41"),
        ("    async fn start_sign_in(", "dd4983ab133f7d03"),
        ("    async fn finish_sign_in(", "5d5a1822930fe821"),
        ("    fn seat_of(", "4b47c62bd6f1f9ce"),
        ("    fn frame(", "7975f24faf7e6c82"),
        ("    fn allowed(", "fd864939ea32033e"),
        ("    fn gate_check(", "05f4b749f5b83ac1"),
        ("    fn gate_tail(", "1c28b0901f74dd10"),
        ("    fn tail_here(", "413bdb860641bddb"),
        ("    fn gate_ctx(", "c0e8aa52ee44c3e8"),
        ("    async fn gate_after_arms(", "30398af82fdea355"),
        ("    async fn ask_host(", "2ddc103cdf109228"),
        ("    async fn ask_landing(", "4107ac05b73c3bda"),
        ("    async fn ask_site(", "319616c01dcf8951"),
        ("    async fn ask(", "9f7837645c68ea3c"),
        ("    async fn ask_door(", "eb41c34990204b1f"),
        ("    async fn fallback(", "a5b4843a8979befc"),
        ("    async fn dispatch(", "c4553cb6fa40c48e"),
        ("    async fn chat_data<B>(", "3b531032f1052be6"),
        ("    async fn host_site(", "e58d1afde072a0d1"),
        ("    fn site_of(", "26589d5c9e5adf98"),
        ("    async fn ticket_route<B>(", "f9c377010003607a"),
        ("    fn person<B>(", "d28c6ba2f30ef94b"),
        ("    fn check_origin<B>(", "36ab446526286609"),
        ("    async fn ticket_json<B>(", "81da70d3b5517923"),
        ("    fn asker<B>(", "97765dcfd62a34d7"),
        ("    async fn ticket_say<B>(", "fb1bc778e1712afa"),
        ("    async fn ticket_act<B>(", "ea983d7e4832b965"),
        ("    fn ticket_events<B>(", "9c944a7b808b2736"),
        ("    async fn press_milestone<B>(", "74e5f16a3deeaf74"),
        ("    fn act(", "07712912747085ca"),
        ("    fn operator<B>(", "1c051fb7bd1895a8"),
        ("    async fn say<B>(", "ccd80055118c4bba"),
        ("    async fn post_message<B>(", "b661b2a038c781e6"),
        ("    fn message_answer<B>(", "d09aa447bfaff1f7"),
        ("    fn sender_of<B>(", "8a0b1a360d5ebfd9"),
        ("    fn take_message(", "765b8f4bc3c128b0"),
        ("    async fn press_wait<B>(", "ad3da24c3d86847a"),
        ("    async fn move_queue<B>(", "889427daaa6baf00"),
        ("    fn control<B>(", "7505d8e8a76a6d43"),
    ];
    let hash = |file: &'static str, start: &str| {
        let digest = Sha256::digest(item_of(file, start).as_bytes());
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        hex[..16].to_owned()
    };
    let now = GATE.map(|(start, _)| (start, hash(READER, start)));
    assert_eq!(now, GATE.map(|(start, read)| (start, read.to_owned())));
    let now = READ.map(|(start, _)| (start, hash(WEB, start)));
    assert_eq!(now, READ.map(|(start, read)| (start, read.to_owned())));
}

#[derive(Deserialize)]
struct Answer {
    name: String,
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

impl Answer {
    fn is(&self, kind: &str) -> bool {
        let mut headers = self.headers.iter();
        headers.any(|(name, value)| name == "content-type" && value.starts_with(kind))
    }

    /// Whether the gate answered, to who is not signed in.
    fn asks_to_sign_in(&self) -> bool {
        match self.status {
            200 => self.body.contains("title=Sign in"),
            303 => (self.headers.iter())
                .any(|(name, value)| name == "location" && value.contains("/auth/pass?state=")),
            401 => self.body.contains("\"sign in first\""),
            _ => false,
        }
    }
}

/// A recorded request.
struct Case {
    method: &'static str,
    /// None for a host that is none of the table's sites.
    site: Option<Site>,
    path: &'static str,
    signed_in: bool,
}

/// The cases by name, but for Obeya's, which a loop makes.
fn cases() -> BTreeMap<&'static str, Case> {
    let (_, cases) = CASES.split_once("\nfn cases() ").expect("the cases");
    let (cases, _) = cases.split_once("\n}\n").expect("their end");
    let each = cases.split("case(").skip(1);
    each.filter_map(|case| {
        let quoted: Vec<&str> = case.split('"').collect();
        // The loop's.
        if quoted[1].contains('{') {
            return None;
        }
        let [_, name, _, method, host, path, with @ ..] = quoted.as_slice() else {
            panic!("no case: {case}");
        };
        let site = match host.split(',').nth(1).expect("a host").trim() {
            "INDUSTRY" => Some(Site::Landing),
            "CHAT" => Some(Site::Chat),
            "HOST_SITE" => Some(Site::Host),
            // A factory's, and a name that is no site's.
            "FACTORY_SITE" | "" => None,
            other => panic!("{name} asks an unknown site, {other}"),
        };
        let with = with.concat();
        let signed_in = ["COOKIE", "HOSTC", "HOSTW", "cookie"];
        let path = path.split('?').next().expect("a path");
        let case = Case {
            method,
            site,
            path: match path {
                RECORDED_CHAT_CSS => CHAT_CSS,
                RECORDED_TICKET_CSS => TICKET_CSS,
                path => path,
            },
            signed_in: signed_in.iter().any(|word| with.contains(word)),
        };
        Some((*name, case))
    })
    .collect()
}

fn answers() -> Vec<Answer> {
    serde_json::from_str(ANSWERS).expect("the recorded answers")
}

/// The core's routes `known` does not know.
fn but_for(known: impl Fn(Site, &Registration) -> bool) -> Vec<(Site, Handler, String)> {
    let mut left = Vec::new();
    for site in Site::ALL {
        for route in core_routes(site) {
            if !known(site, &route.registration) {
                let asked = asked(&route.registration);
                left.push((site, route.handler, asked));
            }
        }
    }
    left
}

/// Whether `path` has the segments of `shape`, where `{}` is any one.
fn matches_shape(shape: &str, path: &str) -> bool {
    let mut parts = path.split('/');
    let same = shape
        .split('/')
        .all(|s| parts.next().is_some_and(|p| s == "{}" || s == p));
    same && parts.next().is_none()
}

/// A core route's method and path, as `GET /live`.
fn asked(route: &Registration) -> String {
    let method = match &route.methods {
        Methods::Any => "*",
        Methods::Only(these) => these.first().expect("a method").name(),
    };
    format!("{method} {}", route.prefix)
}

#[test]
fn each_recorded_answer_is_a_route_or_left_out() {
    let tables: BTreeMap<Site, Table> = Site::ALL.map(|s| (s, table(s))).into();
    let mut cases = cases();
    let (mut met, mut open) = (BTreeSet::new(), BTreeSet::new());
    let mut were_open = BTreeSet::new();
    for answer in answers() {
        let name = answer.name.as_str();
        if name.starts_with("obeya f GET ") || name.starts_with("obeya f POST ") {
            continue;
        }
        let case = cases
            .remove(name)
            .unwrap_or_else(|| panic!("no case is named {name}"));
        let Some(site) = case.site else {
            continue;
        };
        let obeyas = site == Site::Landing && case.path.starts_with("/annex/obeya/");
        // A file of the pages, whose routes are the server crate's.
        if obeyas || (case.method == "GET" && pages::asset(case.path).is_some()) {
            continue;
        }
        let Some(found) = tables[&site].find(case.method, case.path) else {
            // The site answers 400 to a path that is not plain. Industry lets
            // an empty segment through to a 404.
            let nothing = answer.status == 404
                || (answer.status == 400 && !is_plain(case.path))
                || (!case.signed_in && answer.asks_to_sign_in());
            let gone = GONE.iter().any(|(at, method, path)| {
                *at == site && *method == case.method && matches_shape(path, case.path)
            });
            assert!(nothing || gone, "{name} has an answer and no route");
            continue;
        };
        let route = found.route;
        met.insert((site, route.clone()));
        assert!(
            answer.status != 200
                || answer.is("text/event-stream") == route.stream
                || answer.asks_to_sign_in(),
            "{name}: a stream, or not"
        );
        // The sign-in's own routes are public and lead to the sign-in.
        if !case.signed_in && !case.path.starts_with("/auth") && name != QUEUE_FOR_NOBODY {
            let releases = route.prefix.as_str().contains("/releases");
            if releases && !answer.asks_to_sign_in() {
                were_open.insert(name.to_owned());
                continue;
            }
            // The recorded industry knows no repository, so what follows one
            // asks for a sign-in there.
            let public = route.audience == Audience::Public;
            assert_eq!(answer.asks_to_sign_in(), !public, "{name}: the audience");
            open.insert((site, route.clone()));
        }
    }
    assert!(cases.is_empty(), "no answer: {:?}", cases.keys());
    assert_eq!(were_open, RELEASES_WERE_OPEN.map(str::to_owned).into());

    // Industry records no answer for these, so its source alone speaks for
    // them. `/auth` is the sign-in's: the gate lets all of it by.
    assert_eq!(
        but_for(|site, route| met.contains(&(site, route.clone()))),
        [
            (Site::Landing, Handler::ShellSignin, "GET /signin"),
            (Site::Landing, Handler::Room, "GET /room"),
            (Site::Landing, Handler::ChatRedirect, "GET /chat"),
            (Site::Landing, Handler::ChatRedirect, "GET /chat/{factory}"),
            (
                Site::Landing,
                Handler::FactoryHeld,
                "GET /factory/{factory}/held.json"
            ),
            (Site::Landing, Handler::ViewPage, "GET /v/{part}/{view}"),
            (
                Site::Landing,
                Handler::TicketEvents,
                "GET /api/{factory}/ticket/{n}/events"
            ),
            (
                Site::Landing,
                Handler::TicketAct,
                "POST /api/{factory}/ticket/{n}/act"
            ),
            (Site::Chat, Handler::ChatPage, "GET /chat"),
            (Site::Chat, Handler::ChatPage, "GET /chat/{factory}"),
            (Site::Chat, Handler::AuthCallback, "GET /auth/callback"),
            (Site::Chat, Handler::AuthOther, "* /auth"),
            (Site::Host, Handler::AuthOther, "* /auth"),
        ]
        .map(|(site, handler, asked)| (site, handler, asked.to_owned()))
    );
    // A route is public only where industry is seen to answer one who is not
    // signed in.
    assert_eq!(
        but_for(|site, route| {
            route.audience != Audience::Public
                || route.prefix.as_str().starts_with("/auth")
                || open.contains(&(site, route.clone()))
        }),
        []
    );
}

/// Obeya's routes, while industry still has them, and later its door are not
/// the core's to take.
#[test]
fn an_annexs_door_stands_beside_the_landing_table() {
    let part = Part::parse("obeya").expect("a part's name");
    let door = Registration {
        prefix: Prefix::parse("/annex/obeya/f/{factory}/").expect("a prefix"),
        part,
        kind: Kind::Door,
        methods: [Method::Get, Method::Post].into_iter().collect(),
        audience: Audience::RepositoryReaders,
        stream: false,
    };
    let routes = core_routes(Site::Landing)
        .into_iter()
        .map(|r| r.registration);
    let table = build(routes.chain([door])).expect("no clash");
    assert_eq!(table.dropped(), []);
}

/// What follows a repository is read and never pressed, and its factory has a
/// name: the path's, or on a host site the host's alone.
#[test]
fn what_follows_a_repository_is_a_get_that_names_its_factory() {
    for site in Site::ALL {
        for route in core_routes(site) {
            if !route.follows_repository() {
                assert!(!route.wants_person(), "{site:?} {:?}", route.handler);
                continue;
            }
            let is = &route.registration;
            assert_eq!(is.methods, Methods::from_iter([Method::Get]));
            assert_eq!(is.prefix.names("factory"), site != Site::Host);
        }
    }
}
