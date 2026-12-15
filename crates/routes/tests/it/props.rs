//! The table's properties over sets made at random. The workspace has no
//! property-test crate in Rust, and one would bring a tree of its own into
//! Cargo.lock for this file alone, so the sets come from a small generator
//! with a fixed seed: a failure names its case, and the same case comes
//! again. The sets are small and their words few, so nearly every one
//! clashes, and whether a request fits a route is asked of [`fits`], which
//! shares no code with the crate.

use std::collections::BTreeSet;

use tehas_interface_routes::{
    Audience, DoorDocument, Kind, Method, Methods, Prefix, Reason, Registration, Table, build,
    is_plain,
};

use crate::part;

const CASES: u64 = 3_000;
const METHODS: [Method; 3] = [Method::Get, Method::Head, Method::Post];

/// SplitMix64.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn one<T: Copy>(&mut self, of: &[T]) -> T {
        of[self.below(of.len())]
    }

    fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            items.swap(i, self.below(i + 1));
        }
    }
}

fn registration(rng: &mut Rng) -> Registration {
    let name = rng.one(&["obeya", "kanban", "a"]);
    let kind = rng.one(&[Kind::Core, Kind::Door, Kind::AnnexView]);
    let mut prefix = String::new();
    if kind == Kind::Door && rng.below(8) > 0 {
        prefix = format!("/annex/{name}");
    }
    for at in 0..rng.below(4) {
        let hole = ["{x}", "{y}", "{z}"][at];
        prefix += "/";
        prefix += rng.one(&["a", "b", "A", "annex", "obeya", hole, hole]);
    }
    if prefix.is_empty() || rng.below(2) == 0 {
        prefix += "/";
    }
    let methods = if rng.below(6) == 0 {
        Methods::Any
    } else {
        METHODS.into_iter().filter(|_| rng.below(2) == 0).collect()
    };
    Registration {
        prefix: Prefix::parse(&prefix).expect(&prefix),
        part: part(name),
        kind,
        methods,
        audience: rng.one(&[Audience::SignedIn, Audience::Admins]),
        stream: rng.below(2) == 0,
    }
}

/// Every set of the run, each with its table. A set whose core clashes with
/// itself has none, and is held to have such a clash.
fn each_table(mut check: impl FnMut(&mut Rng, &[Registration], &Table)) {
    let mut tables = 0;
    for case in 0..CASES {
        let rng = &mut Rng(case);
        let set: Vec<_> = (0..rng.below(9)).map(|_| registration(rng)).collect();
        match build(set.clone()) {
            Ok(table) => {
                tables += 1;
                check(rng, &set, &table);
            }
            Err(clash) => {
                let (a, b) = *clash.0;
                assert!(
                    a != b && set.contains(&a) && set.contains(&b),
                    "case {case}"
                );
                assert!(a.kind == Kind::Core && b.kind == Kind::Core, "case {case}");
                let both = requests().any(|(m, p)| fits(&a, m, &p) && fits(&b, m, &p));
                assert!(both, "case {case}: {a:?} {b:?}");
            }
        }
    }
    assert!(tables > CASES * 3 / 4, "only {tables} sets gave a table");
}

/// Every path of up to five of the words the prefixes are made of, and `c`,
/// which only a `{name}` fits, with and without a `/` at its end.
fn paths() -> &'static [String] {
    static PATHS: std::sync::LazyLock<Vec<String>> = std::sync::LazyLock::new(|| {
        let mut paths = vec!["/".to_owned()];
        let mut last = vec![String::new()];
        for _ in 0..4 {
            last = last
                .iter()
                .flat_map(|p| ["a", "b", "A", "annex", "obeya", "c"].map(|w| format!("{p}/{w}")))
                .collect();
            paths.extend(last.iter().flat_map(|p| [p.clone(), format!("{p}/")]));
        }
        paths
    });
    &PATHS
}

fn requests() -> impl Iterator<Item = (&'static str, String)> {
    let methods = ["GET", "HEAD", "POST", "PROPFIND"];
    paths()
        .iter()
        .flat_map(move |p| methods.map(|m| (m, p.clone())))
}

/// Whether a request fits a registration, by the crate's page alone: the
/// prefix eaten from the left, a `{name}` up to the next `/`.
fn fits(r: &Registration, method: &str, path: &str) -> bool {
    let named = match &r.methods {
        Methods::Any => true,
        Methods::Only(these) => these.iter().any(|m| m.name() == method),
    };
    let prefix = r.prefix.as_str();
    if prefix == "/" {
        return named && path == "/";
    }
    let (mut want, mut got) = (prefix, path);
    while let Some(c) = want.chars().next() {
        if c == '{' {
            want = want.split_once('}').unwrap().1;
            let end = got.find('/').unwrap_or(got.len());
            if end == 0 {
                return false;
            }
            got = &got[end..];
        } else {
            let Some(rest) = got.strip_prefix(c) else {
                return false;
            };
            (want, got) = (&want[1..], rest);
        }
    }
    named && (got.is_empty() || prefix.ends_with('/'))
}

#[test]
fn every_order_of_the_input_gives_the_same_table() {
    each_table(|rng, set, table| {
        let mut set = set.to_vec();
        for _ in 0..4 {
            rng.shuffle(&mut set);
            assert_eq!(build(set.clone()).as_ref(), Ok(table), "{set:?}");
        }
    });
}

#[test]
fn every_registration_is_kept_or_reported_and_no_core_route_is_lost() {
    each_table(|_, set, table| {
        let given: BTreeSet<_> = set.iter().cloned().collect();
        let kept = table.routes().iter().cloned();
        let dropped = table.dropped().iter().map(|d| d.registration.clone());
        let mut all: Vec<_> = kept.chain(dropped).collect();
        all.sort();
        assert_eq!(all, given.into_iter().collect::<Vec<_>>());
        for d in table.dropped() {
            assert_ne!(d.registration.kind, Kind::Core);
            // The reason names something that was given.
            let named = match &d.reason {
                Reason::Outside => true,
                Reason::Core { prefix } => set
                    .iter()
                    .any(|r| r.kind == Kind::Core && r.prefix == *prefix),
                Reason::Part { part, prefix } => table
                    .dropped()
                    .iter()
                    .any(|o| o.registration.part == *part && o.registration.prefix == *prefix),
            };
            assert!(named, "{d:?}");
        }
    });
}

/// The heart of it, asked of every request: a part's route answers alone,
/// whatever else was registered and whatever the method, so nothing of the
/// core's or another part's is behind it; and where core routes nest, the
/// first that fits answers.
#[test]
fn no_two_routes_overlap_but_core_in_core_and_the_lookup_agrees() {
    // Every request against every set is slow, so each set gets its share.
    let all: Vec<_> = requests().collect();
    let mut answered = 0;
    each_table(|rng, _, table| {
        for _ in 0..400 {
            let (method, path) = &all[rng.below(all.len())];
            let fit: Vec<_> = table
                .routes()
                .iter()
                .filter(|r| fits(r, method, path))
                .collect();
            let core = fit.iter().all(|r| r.kind == Kind::Core);
            assert!(core || fit.len() == 1, "{method} {path} fits {fit:?}");
            let found = table.find(method, path);
            assert_eq!(found.as_ref().map(|f| f.route), fit.first().copied());
            answered += usize::from(found.is_some());

            // The path has one owner, for every method.
            let mut owners: Vec<_> = table
                .routes()
                .iter()
                .filter(|r| fits(&any(r), method, path))
                .map(|r| (r.kind != Kind::Core).then_some(&r.part))
                .collect();
            owners.dedup();
            assert!(owners.len() <= 1, "{path} is of {owners:?}");
        }
    });
    assert!(answered > 10_000, "only {answered} requests were answered");
}

/// `r` with every method.
fn any(r: &Registration) -> Registration {
    Registration {
        methods: Methods::Any,
        ..r.clone()
    }
}

/// A door that stays at home and touches nothing is never dropped, so the
/// rules drop no more than they say.
#[test]
fn a_part_alone_behind_its_door_is_kept() {
    each_table(|_, set, table| {
        let door = crate::route(Kind::Door, "quiet", "/annex/quiet/f/", &METHODS);
        let mut with = set.to_vec();
        with.push(door.clone());
        let Ok(with) = build(with) else {
            panic!("a door made the core clash");
        };
        let in_the_way = table.routes().iter().any(|r| {
            r.kind == Kind::Core
                && ["/annex/quiet/f", "/annex/quiet/f/", "/annex/quiet/f/c"]
                    .iter()
                    .any(|p| fits(&any(r), "GET", p))
        });
        assert_eq!(with.routes().contains(&door), !in_the_way);
        // And it changes nothing for anyone else.
        let rest: Vec<_> = with.routes().iter().filter(|r| **r != door).collect();
        assert_eq!(rest, table.routes().iter().collect::<Vec<_>>());
    });
}

/// Junk of the bytes that matter: what parses holds no trick, what is found
/// was plain, and nothing panics.
#[test]
fn hostile_text_never_gets_through() {
    let bytes = [
        "/", "/", "/", ".", "..", "%", "2", "f", "e", "{", "}", "a", "A", "\\", "\n", "\0", " ",
        "\u{e9}", "?", "*", "\"", "annex", "obeya",
    ];
    let doors = build([crate::route(Kind::Core, "industry", "/{x}/", &METHODS)]).unwrap();
    let mut parsed = 0;
    for case in 0..CASES * 10 {
        let rng = &mut Rng(case);
        let junk: String = (0..rng.below(8)).map(|_| rng.one(&bytes)).collect();
        if let Ok(prefix) = Prefix::parse(&junk) {
            parsed += 1;
            let bare = prefix.as_str().replace(['{', '}'], "");
            assert!(is_plain(&bare) && !bare.contains('%'), "{junk:?}");
        }
        if let Some(found) = doors.find("GET", &junk) {
            assert!(
                is_plain(&junk) && !found.binds[0].1.contains('%'),
                "{junk:?}"
            );
        }
        let body = format!(
            r#"{{"door": 1, "part": "obeya", "routes": [{{"prefix": "{junk}", "methods": ["GET"], "for": "signed-in", "stream": true}}]}}"#
        );
        if let Ok(doc) = DoorDocument::read(&part("obeya"), body.as_bytes()) {
            let table = build(doc.registrations()).unwrap();
            assert!(table.dropped().is_empty(), "{junk:?}");
            assert!(
                table.routes()[0]
                    .prefix
                    .as_str()
                    .starts_with("/annex/obeya/")
            );
        }
    }
    assert!(parsed > 100, "only {parsed} prefixes parsed");
}
