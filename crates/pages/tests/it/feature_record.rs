//! The feature record keeps C11 item 7's rules (tehas-standard std5), and
//! C12's form of `replaces`. They are those of `_check` in tehas-flags'
//! `python/tehas_flags/record.py` at 8fdc040, which knows no `replaces`:
//! neither `tehas-jig check` nor the drift tests of `flags.rs` refuse an
//! entry that breaks one.

use chrono::{NaiveDate, Utc};
use toml_edit::{DocumentMut, Item, TableLike};

const KEYS: [&str; 9] = [
    "added",
    "default",
    "description",
    "removal",
    "replaces",
    "retire-by",
    "seam",
    "state",
    "why",
];
/// How long a feature may be building without a `why`.
const LIFE_DAYS: i64 = 90;

/// What is wrong with the record on the day `today`, a line for each entry
/// that breaks a rule, naming the first it breaks; none when it holds. A
/// record with no table holds: the specs may write none, as they do between
/// the last feature removed and the next taken.
fn problems(record: &DocumentMut, today: NaiveDate) -> Vec<String> {
    let Some(features) = record.get("features").and_then(Item::as_table_like) else {
        return vec![];
    };
    features
        .iter()
        .filter_map(|(name, entry)| {
            let wrong = match entry.as_table_like() {
                Some(entry) => wrong(name, entry, today).err()?,
                None => "must be a table".to_owned(),
            };
            Some(format!("feature {name}: {wrong}"))
        })
        .collect()
}

fn wrong(name: &str, entry: &dyn TableLike, today: NaiveDate) -> Result<(), String> {
    let refuse = |wrong: &str| Err(wrong.to_owned());
    if !kebab(name) {
        return refuse("the name is not kebab-case");
    }
    if let Some((key, _)) = entry.iter().find(|(key, _)| !KEYS.contains(key)) {
        return Err(format!("unknown key {key}"));
    }
    let state = text(entry, "state")?.unwrap_or_default();
    if !["building", "shipped", "retiring", "retired"].contains(&state) {
        return refuse("state must be one of building, shipped, retiring, retired");
    }
    if text(entry, "description")?.is_none() {
        return refuse("needs a description");
    }
    let Some(added) = date(entry, "added")? else {
        return refuse("needs added, the day it entered the record");
    };
    let default = switch(entry, "default")?;
    let seam = switch(entry, "seam")?;
    let retire_by = date(entry, "retire-by")?;
    let why = text(entry, "why")?;
    let removal = text(entry, "removal")?;
    if let Some(replaces) = text(entry, "replaces")?
        && !replaces
            .split_once(':')
            .is_some_and(|(repository, feature)| kebab(repository) && kebab(feature))
    {
        return refuse("replaces is <repository>:<feature>");
    }
    if state == "building" {
        if default == Some(true) {
            return refuse("a building feature is off by default");
        }
        if seam == Some(false) {
            return refuse("a building feature is new code: it has its seam");
        }
        let Some(retire_by) = retire_by.filter(|day| *day > added) else {
            return refuse("a building feature needs retire-by, a date after added");
        };
        if (retire_by - added).num_days() > LIFE_DAYS && why.is_none() {
            return Err(format!(
                "retire-by is over {LIFE_DAYS} days after added: say why"
            ));
        }
        if today > retire_by {
            return Err(format!(
                "past its retire-by {retire_by}: ship it, remove it, or move retire-by with a \
                 why, in .tehas/jigs/specs/feature/{name}.toml, then run tehas-jig apply"
            ));
        }
    } else if retire_by.is_some() || why.is_some() {
        return refuse("retire-by and why belong to a building feature");
    }
    if (state == "retiring") != removal.is_some() {
        return refuse("removal, the major it goes in, is a retiring feature's and only its");
    }
    if state == "retired" && default.is_none() {
        return refuse("a retired feature says its fixed value: default");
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

fn switch(entry: &dyn TableLike, key: &str) -> Result<Option<bool>, String> {
    let Some(item) = entry.get(key) else {
        return Ok(None);
    };
    match item.as_bool() {
        Some(value) => Ok(Some(value)),
        None => Err(format!("{key} must be true or false")),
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

/// This fails by itself once a building feature's `retire-by` has passed, as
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
        "state = \"building\"\nretire-by = 2027-03-01\ndefault = false\nseam = true",
        "state = \"building\"\nretire-by = 2027-06-01\nwhy = \"it waits on the pin\"",
        "state = \"building\"\nretire-by = 2027-03-01\nreplaces = \"tehas-industry:web-router\"",
        "state = \"shipped\"",
        "state = \"shipped\"\ndefault = true\nseam = false",
        "state = \"retiring\"\ndefault = true\nremoval = \"3.0.0\"",
        "state = \"retired\"\ndefault = false",
    ] {
        assert_eq!(judged(rest, "2026-12-15"), [""; 0], "{rest}");
    }
}

#[test]
fn an_entry_that_breaks_a_rule_is_refused() {
    let building = "state = \"building\"\nretire-by = 2027-01-01\n";
    for (rest, want) in [
        ("", "state must be one of"),
        ("state = \"beta\"", "state must be one of"),
        ("state = 1", "state must be a text"),
        ("state = \"shipped\"\nflavour = 1", "unknown key flavour"),
        (
            "state = \"shipped\"\ndefault = \"yes\"",
            "default must be true or false",
        ),
        (
            "state = \"shipped\"\nseam = 0",
            "seam must be true or false",
        ),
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
        (
            "state = \"building\"\ndefault = true\nretire-by = 2099-01-01",
            "off by default",
        ),
        (&format!("{building}default = true"), "off by default"),
        (&format!("{building}seam = false"), "it has its seam"),
        (&format!("{building}removal = \"3.0.0\""), "removal"),
        (
            "state = \"shipped\"\nretire-by = 2027-01-01",
            "belong to a building",
        ),
        ("state = \"shipped\"\nwhy = \"w\"", "belong to a building"),
        ("state = \"shipped\"\nremoval = \"3.0.0\"", "removal"),
        ("state = \"retiring\"", "removal"),
        ("state = \"retired\"", "fixed value"),
        (&format!("{building}replaces = \"web-router\""), "replaces"),
        (&format!("{building}replaces = \"a:b:c\""), "replaces"),
        (&format!("{building}replaces = \":web\""), "replaces"),
    ] {
        let have = judged(rest, "2026-12-15");
        assert!(
            have.len() == 1 && have[0].contains(want),
            "{rest}: {have:?}"
        );
    }
    assert_eq!(problems(&"".parse().unwrap(), day("2026-12-15")), [""; 0]);
    for (record, want) in [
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

#[test]
fn a_building_feature_past_its_day_is_refused() {
    let rest = "state = \"building\"\nretire-by = 2027-03-01";
    assert_eq!(judged(rest, "2027-03-01"), [""; 0]);
    let late = judged(rest, "2027-03-02");
    assert_eq!(late.len(), 1);
    for said in [
        "past its retire-by 2027-03-01",
        "ship it",
        "specs/feature/x.toml",
    ] {
        assert!(late[0].contains(said), "{late:?}");
    }
}
