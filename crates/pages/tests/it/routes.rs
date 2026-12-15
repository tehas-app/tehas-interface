//! The page table against tehas-industry at the recorded commit. The sync
//! copies three of its files here, and they are read as text: `web.rs`, which
//! names every route, the recorded answers, and the cases that say what was
//! asked for each, as the answers hold a name and no path.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use sha2::{Digest, Sha256};
use tehas_interface_pages::pages;
use tehas_interface_pages::routes::{Handler, Site, core_routes};
use tehas_interface_routes::{
    Audience, Kind, Method, Methods, Part, Prefix, Registration, Table, build, is_plain,
};

const WEB: &str = include_str!("../fixtures/industry/web.rs.txt");
const CASES: &str = include_str!("../fixtures/industry/route_snapshots.rs.txt");
const ANSWERS: &str = include_str!("../fixtures/route-snapshots.json");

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
    let line = format!("\n{start}");
    assert_eq!(WEB.matches(&line).count(), 1, "web.rs has one `{start}`");
    let text = &WEB[WEB.find(&line).expect("one") + 1..];
    let indent = &start[..start.len() - start.trim_start().len()];
    let close = format!("\n{indent}}}\n");
    let end = text.find(&close).expect("the item ends");
    &text[..end + close.len()]
}

/// What an axum router of `web.rs` registers: the method, the path and the
/// handler's name.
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

/// The arms of the `match`es on a path's segments in a function of `web.rs`.
/// An arm for a `rest` stands for the words that `rest` is matched with: those
/// of `ticket_route` for a ticket's, else the function's own.
fn arms(start: &str) -> BTreeSet<Asked> {
    let (mut whole, mut words) = (Vec::new(), Vec::new());
    for line in item(start).lines().map(str::trim) {
        if !["(&Method::", "(_, ", "["]
            .iter()
            .any(|s| line.starts_with(s))
        {
            continue;
        }
        let (head, _) = line.split_once(" =>").expect(line);
        let method = match head.strip_prefix("(&Method::") {
            Some(rest) => rest.split(',').next().expect(line),
            None if head.ends_with(" if get") => "GET",
            None if head.ends_with(" if post") => "POST",
            None => "*",
        };
        let Some((_, segments)) = head.split_once('[') else {
            let word = head.split('"').nth(1).expect(line);
            words.push((method.to_owned(), word.to_owned()));
            continue;
        };
        let segments = segments.split(']').next().expect(line).split(", ");
        whole.push((method.to_owned(), segments.collect::<Vec<_>>()));
    }
    if whole.is_empty() {
        return words.into_iter().collect();
    }
    let mut asked = BTreeSet::new();
    for (method, segments) in whole {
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
            asked.insert((method, path));
        } else if named.contains(&"\"ticket\"") {
            let tails = arms("    async fn ticket_route<B>(");
            asked.extend(tails.into_iter().map(|(m, w)| (m, format!("{path}/{w}"))));
        } else {
            let tails = words.iter();
            asked.extend(tails.map(|(m, w)| (m.clone(), format!("{path}/{w}"))));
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
/// page leaves out.
fn industrys(site: Site) -> BTreeSet<Asked> {
    let mut asked = match site {
        Site::Landing => {
            let mut asked = arms("    async fn dispatch(");
            let routed = routed("fn landing_router(");
            asked.extend(routed.into_iter().map(|(a, _)| a));
            asked
        }
        Site::Chat => arms("    async fn chat_data<B>("),
        Site::Host => arms("    async fn host_site("),
    };
    if site != Site::Host {
        let routed = routed("fn site_router(");
        asked.extend(routed.into_iter().map(|(a, _)| a));
    }
    for (a, handler) in routed("fn auth_router(") {
        if sign_in_sites(handler).contains(&site) {
            asked.insert(a);
        }
    }
    asked
}

#[test]
fn the_table_names_the_routes_of_industrys_source() {
    for site in Site::ALL {
        let mut ours = BTreeSet::new();
        for route in core_routes(site) {
            let asked = asked(&route.registration);
            let (method, path) = asked.split_once(' ').expect("a method and a path");
            let one = (method.to_owned(), shape(path));
            assert!(ours.insert(one), "{site:?} has {asked} twice");
        }
        assert_eq!(ours, industrys(site), "{site:?}: ours, then industry's");
    }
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

/// What no path says: which road a request takes, who passes the gate, and
/// the checks the handlers keep. A person read these for the audiences and
/// the words of [`Handler`]. When one changes, read it again, correct the
/// table, and only then write the new hash.
#[test]
fn the_gate_is_the_one_that_was_read() {
    const READ: [(&str, &str); 17] = [
        ("enum Site {", "ac88a4f738ab0806"),
        ("fn site(", "64f7dcd29fc3209c"),
        ("fn mover_of(", "793e2417e6e95785"),
        ("async fn gate_layer(", "149a57540d258983"),
        ("    fn gate_check(", "17a4fce31ef3e187"),
        ("    fn gate_tail(", "1c28b0901f74dd10"),
        ("    async fn gate_after_arms(", "30398af82fdea355"),
        ("    async fn ask_door(", "eb41c34990204b1f"),
        ("    async fn fallback(", "a5b4843a8979befc"),
        ("    async fn dispatch(", "adfab6d88f48b441"),
        ("    async fn chat_data<B>(", "3b531032f1052be6"),
        ("    async fn host_site(", "e58d1afde072a0d1"),
        ("    async fn ticket_route<B>(", "f9c377010003607a"),
        ("    fn check_origin<B>(", "36ab446526286609"),
        ("    fn asker<B>(", "97765dcfd62a34d7"),
        ("    fn operator<B>(", "1c051fb7bd1895a8"),
        ("    fn sender_of<B>(", "8a0b1a360d5ebfd9"),
    ];
    let hash = |start: &str| {
        let digest = Sha256::digest(item(start).as_bytes());
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        hex[..16].to_owned()
    };
    let now = READ.map(|(start, _)| (start, hash(start)));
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
        let case = Case {
            method,
            site,
            path: path.split('?').next().expect("a path"),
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
            assert!(nothing, "{name} has an answer and no route");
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
        if !case.signed_in && !case.path.starts_with("/auth") {
            let public = route.audience == Audience::Public;
            assert_eq!(answer.asks_to_sign_in(), !public, "{name}: the audience");
            open.insert((site, route.clone()));
        }
    }
    assert!(cases.is_empty(), "no answer: {:?}", cases.keys());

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
    // signed in. The one exception has the millwright's `POST` beside it, and
    // the gate looks at no method there.
    assert_eq!(
        but_for(|site, route| {
            route.audience != Audience::Public
                || route.prefix.as_str().starts_with("/auth")
                || open.contains(&(site, route.clone()))
        }),
        [(
            Site::Chat,
            Handler::Queue,
            "GET /api/{factory}/queue".to_owned()
        )]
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
