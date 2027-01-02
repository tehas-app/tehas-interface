//! The features and their flags (F2): the registries say what
//! `.tehas/features.toml` says, the shell writes what industry hands in and
//! nothing without it, and the scripts read what the shell writes. These run
//! without `tehas-jig`, which writes the record and the registries.

use std::ffi::OsStr;
use std::path::Path;

use serde_json::{Value, json};
use tehas_interface_pages::features::{Declared, Feature, REGISTRY, State};
use tehas_interface_pages::flags::{Flags, HandIn};
use tehas_interface_pages::{assets, pages};
use toml_edit::DocumentMut;

fn root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn toml(path: &str) -> DocumentMut {
    let text = std::fs::read_to_string(root().join(path)).unwrap();
    text.parse().unwrap()
}

/// The record as the registries say it: each feature's name, state and removal, in the order of the names.
fn record() -> Vec<Value> {
    let doc = toml(".tehas/features.toml");
    let features = doc.get("features").and_then(|f| f.as_table());
    let mut out: Vec<(String, Value)> = features
        .into_iter()
        .flat_map(|features| features.iter())
        .map(|(name, f)| {
            let mut v = json!({
                "name": name,
                "state": f["state"].as_str().unwrap(),
            });
            if let Some(removal) = f.get("removal") {
                v["removal"] = json!(removal.as_str().unwrap());
            }
            (name.to_owned(), v)
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out.into_iter().map(|(_, v)| v).collect()
}

/// The names of the record's unfinished features: the ones with a flag (C11).
fn flagged() -> Vec<String> {
    record()
        .iter()
        .filter(|f| ["building", "experimental"].contains(&f["state"].as_str().unwrap()))
        .map(|f| f["name"].as_str().unwrap().to_owned())
        .collect()
}

/// The typed name of each of them.
fn typed() -> Vec<Feature> {
    serde_json::from_value(json!(flagged())).unwrap()
}

fn declared(d: &Declared) -> Value {
    let state = match d.state {
        State::Building => "building",
        State::Experimental => "experimental",
        State::Shipped => "shipped",
        State::Retiring => "retiring",
    };
    let mut v = json!({ "name": d.name, "state": state });
    if let Some(removal) = d.removal {
        v["removal"] = json!(removal);
    }
    v
}

/// What `script`, a module whose `print` writes its answer, prints in the
/// pages' assets; None where there is no Node and this is not CI.
fn node(script: &str, args: &[&str]) -> Option<Value> {
    let dir = root().join("crates/pages/assets");
    let mut all = vec!["--input-type=module", "-e", script, "--"];
    all.extend(args);
    let all: Vec<&OsStr> = all.into_iter().map(OsStr::new).collect();
    let out = crate::support::node::run(&dir, &all, "the flags' scripts")?;
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    Some(serde_json::from_slice(&out.stdout).unwrap())
}

#[test]
fn the_rust_registry_is_the_records() {
    let have: Vec<Value> = REGISTRY.iter().map(declared).collect();
    assert_eq!(have, record(), "run tehas-jig apply");
}

/// A feature the enum has and the record does not hold as unfinished would be
/// one a flag could turn on: serde names every variant when it refuses a name.
#[test]
fn the_rust_names_are_the_unfinished_features_and_no_other_name_reads() {
    let refused = serde_json::from_str::<Feature>("\"no-such-feature\"")
        .unwrap_err()
        .to_string();
    let known: Vec<&str> = refused.split('`').skip(3).step_by(2).collect();
    assert_eq!(known, flagged(), "{refused}");
    for (feature, name) in typed().into_iter().zip(flagged()) {
        assert_eq!(serde_json::to_value(feature).unwrap(), json!(name));
        assert_eq!(feature.name(), name);
    }
    assert!(serde_json::from_str::<Flags>("[\"no-such-feature\"]").is_err());
}

#[test]
fn the_javascript_registry_is_the_records() {
    let Some(have) = node(
        "import { FEATURE, REGISTRY } from './features.pure.js';\
         console.log(JSON.stringify({ FEATURE, REGISTRY }));",
        &[],
    ) else {
        return;
    };
    assert_eq!(have["REGISTRY"], json!(record()), "run tehas-jig apply");
    let constants: serde_json::Map<String, Value> = flagged()
        .iter()
        .map(|name| (name.replace('-', "_").to_uppercase(), json!(name)))
        .collect();
    assert_eq!(
        have["FEATURE"],
        Value::Object(constants),
        "run tehas-jig apply"
    );
}

#[test]
fn every_feature_is_off_until_it_is_handed_in_on() {
    let none = Flags::default();
    assert!(typed().into_iter().all(|feature| !none.on(feature)));
    let off: Vec<String> = flagged().iter().map(|name| format!("{name}=off")).collect();
    assert_eq!(none.to_string(), off.join(","));
}

#[test]
fn the_values_survive_serde() {
    let handed = HandIn {
        flags: Flags::default(),
        apis: "obeya=2.0".to_owned(),
    };
    for handed in [HandIn::default(), handed] {
        let text = serde_json::to_string(&handed).unwrap();
        assert_eq!(serde_json::from_str::<HandIn>(&text).unwrap(), handed);
    }
}

/// Every page under `shell`.
fn every_page(shell: Option<&pages::Shell>) -> Vec<String> {
    let name = "acme-web";
    let landing = pages::Landing {
        now: 1_793_280_030,
        domain: None,
        usage: String::new(),
        activity: String::new(),
        line: None,
        annexes: Vec::new(),
        shell: shell.cloned(),
    };
    vec![
        pages::chat(Some("ann"), shell),
        pages::ticket(name, 7, Some("ann"), shell),
        pages::ticket_at(pages::TicketHome::Host, name, 7, None, shell),
        pages::signin("/auth/github", shell),
        pages::room(shell),
        pages::factory(name, "", shell),
        pages::milestones(name, None, shell),
        pages::releases(name, None, shell),
        pages::landing(None, &interface_model::Known::default(), &[], &landing),
    ]
}

fn bar() -> pages::Shell {
    pages::Shell::bar(
        Some("ann"),
        vec![pages::MenuEntry {
            label: "Factories".to_owned(),
            href: "/".to_owned(),
            current: true,
            annex: None,
            view: None,
        }],
    )
}

#[test]
fn the_shell_carries_the_values_only_when_they_are_handed_in() {
    // The pages are drawn twice and compared, and another test sets the version
    // their foot shows: set it before the first.
    pages::set_version(crate::pages::VERSION_UNDER_TEST);
    let handed = HandIn {
        flags: Flags::default(),
        apis: "obeya=2.0,view-list=2.0".to_owned(),
    };
    let written = " data-flags=\"\" data-apis=\"obeya=2.0,view-list=2.0\"";
    let without = every_page(Some(&bar()));
    let with = every_page(Some(&bar().handing(handed)));
    for (without, with) in without.iter().zip(&with) {
        assert!(
            without.contains("<header class=\"shell-bar\" data-login=\"ann\">\n"),
            "{without}"
        );
        assert_eq!(with.matches(written).count(), 1, "{with}");
        assert_eq!(&with.replacen(written, "", 1), without);
    }
    for page in without.iter().chain(&every_page(None)) {
        for said in ["data-flags", "data-apis", "flags.pure", "features.pure"] {
            assert!(!page.contains(said), "{said}: {page}");
        }
    }
}

#[test]
fn the_shell_escapes_what_it_is_handed() {
    let handed = HandIn {
        flags: Flags::default(),
        apis: "\"><script>'&".to_owned(),
    };
    let html = pages::room(Some(&bar().handing(handed)));
    assert!(
        html.contains("data-apis=\"&quot;&gt;&lt;script&gt;&#39;&amp;\">"),
        "{html}"
    );
    assert!(!html.contains("\"><script>'"), "{html}");
}

/// The value of `name` on the page, as a browser reads it: none of these
/// values holds a character the page escapes.
fn attribute<'a>(html: &'a str, name: &str) -> &'a str {
    let (_, rest) = html.split_once(&format!(" {name}=\"")).unwrap();
    rest.split_once('"').unwrap().0
}

#[test]
fn the_scripts_read_what_the_shell_writes() {
    let script = "import { isOn } from './flags.pure.js';\
         import { REGISTRY } from './features.pure.js';\
         const [flags, apis, needs] = process.argv.slice(-3);\
         console.log(JSON.stringify(REGISTRY.map((f) => f.name)\
           .filter((name) => isOn({ flags, apis }, name, needs))));";
    for on in typed() {
        let handed = HandIn {
            flags: [on].into_iter().collect(),
            apis: "obeya=2.0,view-list=2.1".to_owned(),
        };
        let html = pages::room(Some(&bar().handing(handed)));
        let (flags, apis) = (
            attribute(&html, "data-flags"),
            attribute(&html, "data-apis"),
        );
        for (needs, want) in [
            ("view-list=2.0", json!([on.name()])),
            ("annex=2.0", json!([])),
        ] {
            let Some(have) = node(script, &[flags, apis, needs]) else {
                return;
            };
            assert_eq!(have, want, "{needs}");
        }
    }
}

/// The two scripts are served, and no page's preload list names them until
/// a script of the page imports them.
#[test]
fn the_flags_scripts_are_served() {
    for path in [assets::FLAGS_PURE_JS, assets::FEATURES_PURE_JS] {
        assert!(pages::asset(path).is_some(), "{path}");
    }
}
