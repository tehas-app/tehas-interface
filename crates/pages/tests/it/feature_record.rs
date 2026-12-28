//! The feature record keeps the rules of C11 item 7 and C12 item 1
//! (tehas-standard std5). They are those of `load` and `_check` in
//! tehas-flags' `python/tehas_flags/record.py` at its tag v0.1.0; here a text
//! may not be blank either, and a date has no time.
//! Neither `tehas-jig check` nor the drift tests of `flags.rs` refuse an
//! entry that breaks one.

use std::collections::BTreeMap;

use chrono::{NaiveDate, Utc};
use toml_edit::{DocumentMut, Item, TableLike};

const KEYS: [&str; 7] = [
    "added",
    "description",
    "removal",
    "replaces",
    "retire-by",
    "state",
    "why",
];
/// How long a feature may be unfinished without a `why`.
const LIFE_DAYS: i64 = 90;

/// What is wrong with the record on the day `today`, a line for each table or
/// entry that breaks a rule, naming the first it breaks; none when it holds. A
/// record with no table holds: the specs may write none, as they do between
/// the last feature removed and the next taken.
fn problems(record: &DocumentMut, today: NaiveDate) -> Vec<String> {
    let mut found: Vec<String> = record
        .iter()
        .filter(|(table, _)| !["features", "removed"].contains(table))
        .map(|(table, _)| format!("unknown table {table}"))
        .collect();
    let mut entries = |table: &str| -> Vec<(String, Item)> {
        let Some(item) = record.get(table) else {
            return vec![];
        };
        let Some(entries) = item.as_table_like() else {
            found.push(format!("{table} must be a table"));
            return vec![];
        };
        entries
            .iter()
            .map(|(name, entry)| (name.to_owned(), entry.clone()))
            .collect()
    };
    let (features, removed) = (entries("features"), entries("removed"));
    let mut taken: BTreeMap<&str, &str> = BTreeMap::new();
    for (name, entry) in &features {
        let Some(entry) = entry.as_table_like() else {
            found.push(format!("feature {name}: must be a table"));
            continue;
        };
        if let Err(wrong) = wrong(name, entry, today) {
            found.push(format!("feature {name}: {wrong}"));
        } else if let Some(old) = entry.get("replaces").and_then(Item::as_str)
            && let Some(other) = taken.insert(old, name)
        {
            found.push(format!(
                "{other} and {name} both replace {old}: a feature is replaced by one"
            ));
        }
    }
    for (name, release) in &removed {
        if !kebab(name) || release.as_str().is_none_or(|r| r.trim().is_empty()) {
            found.push(format!(
                "removed {name} needs a kebab-case name and a release"
            ));
        } else if features.iter().any(|(feature, _)| feature == name) {
            found.push(format!("{name} is both a feature and removed"));
        }
    }
    found
}

fn wrong(name: &str, entry: &dyn TableLike, today: NaiveDate) -> Result<(), String> {
    let refuse = |wrong: &str| Err(wrong.to_owned());
    if !kebab(name) {
        return refuse("the name is not kebab-case");
    }
    if let Some((key, _)) = entry.iter().find(|(key, _)| !KEYS.contains(key)) {
        return Err(format!("unknown key {key}"));
    }
    let replaces = text(entry, "replaces")?;
    if let Some(replaces) = replaces
        && !replaces
            .split_once(':')
            .is_some_and(|(repository, feature)| kebab(repository) && kebab(feature))
    {
        return refuse("replaces is <repository>:<feature>, the old part's feature (C12)");
    }
    let state = text(entry, "state")?.unwrap_or_default();
    if !["building", "experimental", "shipped", "retiring"].contains(&state) {
        return refuse("state must be one of building, experimental, shipped, retiring");
    }
    if text(entry, "description")?.is_none() {
        return refuse("needs a description");
    }
    let Some(added) = date(entry, "added")? else {
        return refuse("needs added, the day it entered the record");
    };
    let retire_by = date(entry, "retire-by")?;
    let why = text(entry, "why")?;
    let removal = text(entry, "removal")?;
    if ["building", "experimental"].contains(&state) {
        let Some(retire_by) = retire_by.filter(|day| *day > added) else {
            return Err(format!(
                "a feature that is {state} needs retire-by, a date after added"
            ));
        };
        if (retire_by - added).num_days() > LIFE_DAYS && why.is_none() {
            return Err(format!(
                "retire-by is over {LIFE_DAYS} days after added: say why"
            ));
        }
        if state == "experimental" && replaces.is_some() {
            return refuse(
                "an experimental feature replaces nothing: a person would have both, the old \
                 one and this (C12)",
            );
        }
        if today > retire_by {
            return Err(format!(
                "past its retire-by {retire_by}: ship it, remove it, or move retire-by with a \
                 why, in .tehas/jigs/specs/feature/{name}.toml, then run tehas-jig apply"
            ));
        }
    } else if retire_by.is_some() || why.is_some() {
        return refuse("retire-by and why belong to an unfinished feature");
    }
    if (state == "retiring") != removal.is_some() {
        return refuse("removal, the major it goes in, is a retiring feature's and only its");
    }
    Ok(())
}

/// Lowercase words of letters and digits joined by `-`, a letter first.
fn kebab(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase())
        && name.split('-').all(|word| {
            !word.is_empty()
                && word
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

fn text<'a>(entry: &'a dyn TableLike, key: &str) -> Result<Option<&'a str>, String> {
    let Some(item) = entry.get(key) else {
        return Ok(None);
    };
    match item.as_str() {
        Some(text) if !text.trim().is_empty() => Ok(Some(text)),
        _ => Err(format!("{key} must be a text that is not empty")),
    }
}

fn date(entry: &dyn TableLike, key: &str) -> Result<Option<NaiveDate>, String> {
    let Some(item) = entry.get(key) else {
        return Ok(None);
    };
    item.as_datetime()
        .filter(|at| at.time.is_none())
        .and_then(|at| at.date)
        .and_then(|d| NaiveDate::from_ymd_opt(d.year.into(), d.month.into(), d.day.into()))
        .map(Some)
        .ok_or_else(|| format!("{key} must be a date, YYYY-MM-DD"))
}

fn day(text: &str) -> NaiveDate {
    text.parse().unwrap()
}

/// What is wrong with one feature `x`, described and added 2026-12-01, with
/// `rest` beside that, on `today`.
fn judged(rest: &str, today: &str) -> Vec<String> {
    let text = format!("[features.x]\ndescription = \"d\"\nadded = 2026-12-01\n{rest}\n");
    problems(&text.parse().unwrap(), day(today))
}

/// This fails by itself once an unfinished feature's `retire-by` has passed, as
/// C11 item 7 asks; the message says what to do.
#[test]
fn the_record_holds_today() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.tehas/features.toml");
    let record = std::fs::read_to_string(path).unwrap().parse().unwrap();
    let wrong = problems(&record, Utc::now().date_naive());
    assert!(
        wrong.is_empty(),
        ".tehas/features.toml: {}",
        wrong.join("\n")
    );
}

#[test]
fn an_entry_that_keeps_the_rules_holds() {
    for rest in [
        "state = \"building\"\nretire-by = 2027-03-01",
        "state = \"experimental\"\nretire-by = 2027-03-01",
        "state = \"building\"\nretire-by = 2027-06-01\nwhy = \"it waits on the pin\"",
        "state = \"building\"\nretire-by = 2027-03-01\nreplaces = \"tehas-industry:web-router\"",
        "state = \"shipped\"",
        "state = \"shipped\"\nreplaces = \"tehas-industry:web-router\"",
        "state = \"retiring\"\nremoval = \"3.0.0\"",
    ] {
        assert_eq!(judged(rest, "2026-12-15"), [""; 0], "{rest}");
    }
}

#[test]
fn an_entry_that_breaks_a_rule_is_refused() {
    let building = "state = \"building\"\nretire-by = 2027-01-01\n";
    let experimental = "state = \"experimental\"\nretire-by = 2027-01-01\n";
    for (rest, want) in [
        ("", "state must be one of"),
        ("state = \"beta\"", "state must be one of"),
        ("state = 1", "state must be a text"),
        ("state = \"shipped\"\nflavour = 1", "unknown key flavour"),
        ("state = \"retired\"", "state must be one of"),
        ("state = \"shipped\"\ndefault = true", "unknown key default"),
        ("state = \"shipped\"\nseam = false", "unknown key seam"),
        ("state = \"experimental\"", "needs retire-by"),
        ("state = \"building\"", "needs retire-by"),
        (
            "state = \"building\"\nretire-by = \"2027-01-01\"",
            "retire-by must be a date",
        ),
        (
            "state = \"building\"\nretire-by = 2026-12-01",
            "a date after added",
        ),
        (
            "state = \"building\"\nretire-by = 2027-03-02",
            "over 90 days after added",
        ),
        (
            "state = \"building\"\nretire-by = 2027-03-02\nwhy = \" \"",
            "why must be a text",
        ),
        (&format!("{building}removal = \"3.0.0\""), "removal"),
        (
            "state = \"shipped\"\nretire-by = 2027-01-01",
            "belong to an unfinished",
        ),
        (
            "state = \"shipped\"\nwhy = \"w\"",
            "belong to an unfinished",
        ),
        ("state = \"shipped\"\nremoval = \"3.0.0\"", "removal"),
        ("state = \"retiring\"", "removal"),
        (&format!("{building}replaces = \"web-router\""), "replaces"),
        (&format!("{building}replaces = \"a:b:c\""), "replaces"),
        (&format!("{building}replaces = \":web\""), "replaces"),
        (
            &format!("{experimental}replaces = \"tehas-industry:web-router\""),
            "an experimental feature replaces nothing",
        ),
    ] {
        let have = judged(rest, "2026-12-15");
        assert!(
            have.len() == 1 && have[0].contains(want),
            "{rest}: {have:?}"
        );
    }
    assert_eq!(problems(&"".parse().unwrap(), day("2026-12-15")), [""; 0]);
    for (record, want) in [
        ("features = 1", "features must be a table"),
        ("removed = 1", "removed must be a table"),
        ("[ratchet]\nwithout-seam = 0", "unknown table ratchet"),
        ("[features]\nx = 1", "must be a table"),
        ("[features.Bad_Name]\nstate = \"shipped\"", "kebab-case"),
        ("[features.x]\nstate = \"shipped\"", "needs a description"),
        (
            "[features.x]\nstate = \"shipped\"\ndescription = \"d\"",
            "needs added",
        ),
    ] {
        let have = problems(&record.parse().unwrap(), day("2026-12-15"));
        assert!(
            have.len() == 1 && have[0].contains(want),
            "{record}: {have:?}"
        );
    }
}

/// What is wrong with a record of two shipped features, `x` and `y`, each with
/// its `replaces`, and `rest` after them.
fn pair(x: &str, y: &str, rest: &str) -> Vec<String> {
    let entry = |name: &str, replaces: &str| {
        format!(
            "[features.{name}]\nstate = \"shipped\"\ndescription = \"d\"\n\
             added = 2026-12-01\nreplaces = \"{replaces}\"\n"
        )
    };
    let text = entry("x", x) + &entry("y", y) + rest;
    problems(&text.parse().unwrap(), day("2026-12-15"))
}

#[test]
fn a_feature_is_replaced_by_one() {
    assert_eq!(pair("industry:web", "industry:door", ""), [""; 0]);
    assert_eq!(pair("industry:web", "factory:web", ""), [""; 0]);
    assert_eq!(
        pair("industry:web", "industry:web", ""),
        ["x and y both replace industry:web: a feature is replaced by one"]
    );
}

#[test]
fn a_removed_feature_has_its_release_and_no_entry() {
    let judged = |removed: &str| {
        let rest = format!("[removed]\n{removed}");
        pair("industry:web", "industry:door", &rest)
    };
    assert_eq!(judged("ui-door = \"2.3.0\""), [""; 0]);
    for (removed, want) in [
        ("ui-door = \"\"", "a release"),
        ("ui-door = 2", "a release"),
        ("Ui_Door = \"2.3.0\"", "kebab-case"),
        ("x = \"2.3.0\"", "x is both a feature and removed"),
    ] {
        let have = judged(removed);
        assert!(
            have.len() == 1 && have[0].contains(want),
            "{removed}: {have:?}"
        );
    }
}

#[test]
fn an_unfinished_feature_past_its_day_is_refused() {
    for state in ["building", "experimental"] {
        let rest = format!("state = \"{state}\"\nretire-by = 2027-03-01");
        assert_eq!(judged(&rest, "2027-03-01"), [""; 0]);
        let late = judged(&rest, "2027-03-02");
        assert_eq!(late.len(), 1);
        for said in [
            "past its retire-by 2027-03-01",
            "ship it",
            "specs/feature/x.toml",
        ] {
            assert!(late[0].contains(said), "{late:?}");
        }
    }
}
