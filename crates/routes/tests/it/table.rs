//! The clash rule, case by case, and industry's own routes in a table.

use tehas_interface_routes::Kind::{AnnexView, Core, Door};
use tehas_interface_routes::Method::{Get, Head, Post};
use tehas_interface_routes::{Methods, Reason, Registration, Table, build};

use crate::{part, route};

fn table(set: &[Registration]) -> Table {
    build(set.iter().cloned()).expect("a table")
}

/// The prefixes of the table, in order.
fn kept(table: &Table) -> Vec<&str> {
    table.routes().iter().map(|r| r.prefix.as_str()).collect()
}

fn reasons(table: &Table) -> Vec<(&str, &Reason)> {
    table
        .dropped()
        .iter()
        .map(|d| (d.registration.prefix.as_str(), &d.reason))
        .collect()
}

/// A core route and a view beside it, whatever the two spell.
fn core_against(core: &str, view: &str) -> bool {
    let t = table(&[
        route(Core, "industry", core, &[Get]),
        route(AnnexView, "obeya", view, &[Post]),
    ]);
    let stands = t.routes().iter().any(|r| r.kind == Core);
    assert!(stands, "{core} is lost to {view}");
    match t.dropped() {
        [] => true,
        [d] => {
            assert!(matches!(&d.reason, Reason::Core { prefix } if prefix.as_str() == core));
            false
        }
        _ => panic!("more was dropped than was given"),
    }
}

#[test]
fn the_core_wins_where_two_prefixes_touch() {
    for (core, view) in [
        ("/health", "/health"),
        ("/health", "/HEALTH"),
        ("/health", "/health/"),
        ("/auth/", "/auth"),
        ("/auth/", "/auth/take"),
        ("/auth/take", "/auth/"),
        ("/auth/take", "/auth/{b}"),
        ("/factory/{name}", "/factory/acme"),
        ("/factory/{name}/releases", "/factory/acme/{x}/"),
    ] {
        assert!(!core_against(core, view), "{view} stands beside {core}");
    }
    for (core, view) in [
        ("/", "/plugin/"),
        ("/auth/", "/author/"),
        ("/auth/take", "/auth/pass"),
        ("/factory/{name}", "/factory/{name}/releases"),
        ("/factory/{name}/", "/factory-old/"),
    ] {
        assert!(core_against(core, view), "{view} is dropped for {core}");
    }
}

#[test]
fn a_part_stays_at_home() {
    let t = table(&[
        route(Door, "obeya", "/annex/obeya/f/", &[Get]),
        route(Door, "obeya", "/annex/other/f/", &[Get]),
        route(Door, "obeya", "/annex/obeyant/f/", &[Get]),
        route(Door, "obeya", "/Annex/obeya/f/", &[Get]),
        route(Door, "obeya", "/annex/obeya", &[Get]),
        route(Door, "obeya", "/annex/{part}/f/", &[Get]),
        route(Door, "obeya", "/f/", &[Get]),
        route(AnnexView, "obeya", "/annex/obeya/v/", &[Get]),
        route(AnnexView, "obeya", "/{a}/{b}/", &[Get]),
        route(AnnexView, "obeya", "/plugin/", &[Get]),
    ]);
    assert_eq!(kept(&t), ["/annex/obeya/f/", "/plugin/"]);
    assert_eq!(t.dropped().len(), 8);
    assert!(t.dropped().iter().all(|d| d.reason == Reason::Outside));
}

#[test]
fn two_parts_that_touch_are_both_dropped() {
    let t = table(&[
        route(AnnexView, "a", "/plugin/", &[Get]),
        route(AnnexView, "b", "/plugin/b/", &[Post]),
        route(AnnexView, "b", "/other/", &[Get]),
    ]);
    assert_eq!(kept(&t), ["/other/"]);
    let says = |name: &str, prefix: &str| Reason::Part {
        part: part(name),
        prefix: tehas_interface_routes::Prefix::parse(prefix).unwrap(),
    };
    assert_eq!(
        reasons(&t),
        [
            ("/plugin/b/", &says("a", "/plugin/")),
            ("/plugin/", &says("b", "/plugin/b/")),
        ]
    );
}

#[test]
fn one_that_is_out_anyway_takes_nobody_with_it() {
    let t = table(&[
        route(Core, "industry", "/x/a", &[Get]),
        route(AnnexView, "wide", "/x/", &[Get]),
        route(AnnexView, "good", "/x/b", &[Get]),
    ]);
    assert_eq!(kept(&t), ["/x/a", "/x/b"]);
}

#[test]
fn one_part_clashes_with_itself_only_where_a_request_fits_both() {
    let door = |prefix, methods: &[_]| route(Door, "obeya", prefix, methods);
    let apart = [
        door("/annex/obeya/f/", &[Get]),
        door("/annex/obeya/f/", &[Post]),
        door("/annex/obeya/f", &[Get]),
    ];
    assert_eq!(table(&apart).routes().len(), 3);
    let nested = [
        door("/annex/obeya/f/", &[Get]),
        door("/annex/obeya/f/{factory}/admin", &[Get]),
    ];
    assert_eq!(table(&nested).routes().len(), 0);
    assert_eq!(table(&nested).dropped().len(), 2);
    // The same registration twice is one.
    assert_eq!(
        table(&[apart[0].clone(), apart[0].clone()]).routes().len(),
        1
    );
}

#[test]
fn core_routes_nest_and_the_narrower_answers() {
    let mut tail = route(Core, "industry", "/auth/", &[]);
    tail.methods = Methods::Any;
    let t = table(&[
        tail,
        route(Core, "industry", "/auth/take", &[Get]),
        route(Core, "industry", "/{f}/ticket/{n}", &[Get]),
        route(Core, "industry", "/api/{f}/{rest}", &[Get, Head]),
        route(Core, "industry", "/", &[Get]),
    ]);
    assert_eq!(
        kept(&t),
        [
            "/api/{f}/{rest}",
            "/auth/take",
            "/auth/",
            "/{f}/ticket/{n}",
            "/"
        ]
    );
    let at = |method, path| t.find(method, path).map(|f| f.route.prefix.as_str());
    assert_eq!(at("GET", "/auth/take"), Some("/auth/take"));
    for (method, path) in [
        ("HEAD", "/auth/take"),
        ("PROPFIND", "/auth/take"),
        ("get", "/auth/take"),
        ("GET", "/auth/take/"),
        ("GET", "/auth/"),
        ("GET", "/auth/a%20b"),
    ] {
        assert_eq!(at(method, path), Some("/auth/"), "{method} {path}");
    }
    assert_eq!(at("GET", "/api/ticket/5"), Some("/api/{f}/{rest}"));
    assert_eq!(at("GET", "/"), Some("/"));
    for path in [
        "/auth",
        "/auth/../x",
        "/auth//x",
        "/auth/%2e",
        "/a%20b/ticket/5",
        "//ticket/5",
        "/acme/ticket/",
    ] {
        assert_eq!(at("GET", path), None, "{path}");
    }
    assert_eq!(at("POST", "/"), None);
    let found = t.find("GET", "/acme/ticket/5").expect("the ticket");
    assert_eq!(found.binds, [("f", "acme"), ("n", "5")]);
}

#[test]
fn two_core_routes_of_one_shape_refuse_the_set() {
    let a = route(Core, "industry", "/f/{name}", &[Get]);
    let b = route(Core, "interface", "/f/{factory}", &[Get, Post]);
    let said = build([a.clone(), b.clone()]).expect_err("a mistake of the core's");
    assert_eq!(said, build([b, a.clone()]).unwrap_err());
    assert!(said.to_string().contains("/f/{name} of industry"), "{said}");
    // Each with its own methods is how a page and its press stand.
    let post = route(Core, "industry", "/f/{name}", &[Post]);
    assert_eq!(table(&[a, post]).routes().len(), 2);
}

/// What crosses to `industry status --json` reads back as it was written.
#[test]
fn what_was_dropped_crosses_as_json() {
    let t = table(&[
        route(Core, "industry", "/x/", &[Get]),
        route(AnnexView, "a", "/x/y", &[Get, Head]),
        route(Door, "a", "/y", &[]),
    ]);
    let json = serde_json::to_string(t.dropped()).unwrap();
    assert!(
        json.contains(r#""methods":{"only":["GET","HEAD"]}"#),
        "{json}"
    );
    let back: Vec<tehas_interface_routes::Dropped> = serde_json::from_str(&json).unwrap();
    assert_eq!(back, t.dropped());
    let lines: Vec<String> = back.iter().map(ToString::to_string).collect();
    assert_eq!(
        lines,
        [
            "a: /x/y is left out: the core has /x/",
            "a: /y is left out: it is not a place of its own",
        ]
    );
}
