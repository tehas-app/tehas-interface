//! What the frozen pages are drawn from, and how a drawing is held to its record.
//! The pages' test (`tests/it/pages_frozen.rs`) and the program's of the same name
//! both read this file, so a page that the program draws and one that a function
//! draws are of the same inputs.
//!
//! The inputs are those of tehas-industry's own test of its frozen pages
//! (tehas-app/tehas-interface#20), where these pages were drawn before.

use std::path::Path;

use interface_model::activity::Act;
use interface_model::{Endpoint, Known};
use serde_json::{Map, Value, json};

/// 2026-11-03T12:00:00Z, when every page here is drawn.
pub const NOW: i64 = 1_793_707_200;
pub const MIN: i64 = 60;
pub const HOUR: i64 = 3_600;
pub const DAY: i64 = 86_400;

pub const WEB: &str = "acme-web";
pub const API: &str = "acme-api";
const REPO: &str = "acme/acme-web";

/// Text that must never become markup, in every field a person or another
/// program writes.
pub const BAD: &str = "<img src=x onerror=alert(1)> & \"two\" 'one'";
/// A factory no settings would take, which a status may still name.
pub const ODD: &str = "odd<b>&\"'";

// The records.

/// `text` as its lines, so that a change shows in a diff where it is. Joined by
/// "\n" they are its bytes.
pub fn lines(text: &str) -> Value {
    text.split('\n').collect()
}

/// The records of the file at `path`.
pub fn read(path: &str) -> Map<String, Value> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&text).expect("the records")
}

/// Holds `got` to the records at `path`: each is as it was recorded, and none is
/// there alone. With `UPDATE_FROZEN` in the environment it writes them first.
pub fn hold(path: &str, got: &Map<String, Value>) {
    if std::env::var_os("UPDATE_FROZEN").is_some() {
        let text = serde_json::to_string_pretty(got).expect("the records");
        std::fs::write(path, format!("{text}\n")).expect("the file is written");
    }
    let want = read(path);
    let mut said = Vec::new();
    for name in want
        .keys()
        .chain(got.keys().filter(|n| !want.contains_key(*n)))
    {
        match (want.get(name), got.get(name)) {
            (Some(_), None) => said.push(format!("{name}: gone")),
            (None, _) => said.push(format!("{name}: not recorded")),
            (Some(w), Some(g)) if w != g => said.push(format!("{name}: {}", apart(w, g))),
            _ => {}
        }
    }
    let file = Path::new(path).file_name().unwrap_or_default();
    assert!(
        said.is_empty(),
        "{} are not as in {}:\n{}",
        said.len(),
        file.display(),
        said.join("\n")
    );
}

/// Where `is` leaves `was`: the first line apart, from a little before the first
/// character apart.
pub fn apart(was: &Value, is: &Value) -> String {
    let (Some(w), Some(g)) = (was.as_array(), is.as_array()) else {
        return format!("\n    was {was}\n    is  {is}");
    };
    let at = (0..w.len().max(g.len())).find(|i| w.get(*i) != g.get(*i));
    let Some(at) = at else {
        return "no line apart".to_owned();
    };
    let line = |v: &[Value]| -> Vec<char> {
        let text = v
            .get(at)
            .map(|l| l.as_str().map_or(l.to_string(), str::to_owned));
        text.unwrap_or("<no such line>".to_owned())
            .chars()
            .collect()
    };
    let (w, g) = (line(w), line(g));
    let same = w.iter().zip(&g).take_while(|(a, b)| a == b).count();
    let near =
        |l: &[char]| -> String { l.iter().skip(same.saturating_sub(40)).take(120).collect() };
    format!(
        "line {}, character {}\n    was …{}\n    is  …{}",
        at + 1,
        same + 1,
        near(&w),
        near(&g)
    )
}

// What the pages are drawn from.

/// The factories of the settings, each but one with a repository, and the
/// gateway's pools.
pub fn known() -> Known {
    let endpoint = |pool: &str, models: &[&str]| Endpoint {
        pool: pool.to_owned(),
        url: format!("https://gateway.example.org/{pool}"),
        models: models.iter().map(|m| (*m).to_owned()).collect(),
    };
    Known {
        factories: [WEB, API, ODD, "plans"].map(str::to_owned).into(),
        repos: [WEB, ODD, "plans"]
            .map(|f| (f.to_owned(), REPO.to_owned()))
            .into(),
        endpoints: vec![endpoint("main", &["small", "<b>"]), endpoint("<i>", &[])],
    }
}

/// [`known`] with every factory that [`full_status`] names, each with its
/// repository.
pub fn all_known() -> Known {
    let mut all = known();
    for f in ["broken", "gone", "stuck", "stuck-too"] {
        all.factories.insert(f.to_owned());
        all.repos.insert(f.to_owned(), REPO.to_owned());
    }
    all
}

/// A factory's line as its last pass, at `at`, left it.
pub fn line(factory: &str, at: i64) -> Value {
    json!({"factory": factory, "problem": null, "record": {"factory": factory, "at": at,
        "fresh_for": 1800,
        "queue": {"read_at": at - 60, "slots": {"lanes": 3, "allowed": 2, "busy": 1},
            "counts": {"can_start": 1, "needs_approval": 2, "waits": 3, "stuck": 4, "running": 5},
            "oldest_approval": 1_382_400},
        "shift": {"started": at - HOUR, "minutes": 60, "start_context": 50_000, "peak": 900,
            "last_end": "context"},
        "holds": {"day": "2026-11-03", "count": 350}}})
}

pub fn full_status() -> Value {
    let factory = |name: &str, over: Value| {
        let mut v = json!({"name": name, "priority": "normal", "tag": "v2.1.0",
            "installed": "v2.1.0", "running": 0, "cycles": null, "plan": null, "why": null,
            "held": 0, "problem": null, "limit_at": null});
        for (k, x) in over.as_object().unwrap() {
            v[k] = x.clone();
        }
        v
    };
    let alert = |kind: &str, since: i64, link: &str| json!({"kind": kind, "since": since, "text": format!("{kind}: {BAD}"), "link": link});
    let bare =
        json!({"factory": ODD, "at": NOW - HOUR, "fresh_for": 60, "queue": null, "shift": null});
    let (mut undecided, mut quiet) = (line(API, NOW - 60), line("plans", NOW - 60));
    undecided["record"]["queue"]["slots"]["allowed"] = json!(null);
    undecided["record"]["queue"]["oldest_approval"] = json!(null);
    undecided["record"]["shift"]["start_context"] = json!(null);
    undecided["record"]["shift"]["last_end"] = json!(null);
    quiet["record"] = json!(null);
    json!({
        "api": 2,
        "at": NOW - 42,
        "pools": [
            {"name": "main", "ceiling": 4, "max_wait": 86_400, "factories": [
                factory(WEB, json!({"priority": "high", "running": 1, "cycles": 2, "plan": true,
                    "why": format!("given {BAD}"), "alerts": [
                        alert("paused", NOW - 2 * HOUR, "https://acme-web.example.org/?a=1&b=\"2\""),
                        alert("held-by-one", NOW - 10, "http://example.org/plain"),
                        alert("frozen", NOW - 3 * DAY, ""),
                        alert("liveness", NOW - 10 * MIN, "javascript:alert(1)")]})),
                factory(API, json!({"cycles": 1, "plan": false, "why": "held for priority",
                    "installed": "v2.0.0<b>", "held": 600, "problem": format!("status: {BAD}")})),
                factory(ODD, json!({"priority": BAD, "tag": "", "installed": null, "running": 2,
                    "alerts": [alert("frozen", NOW, "https://example.org/")]}))]},
            {"name": "spare<i>", "ceiling": 1, "max_wait": 60, "factories": [
                factory("stuck", json!({"cycles": 0, "plan": true, "why": "given", "held": 5,
                    "stuck": true, "stuck_for": 4_000, "blockers": ["#1 waits", BAD]})),
                factory("stuck-too", json!({"tag": "v<1>", "installed": null, "stuck": true,
                    "stuck_for": 1}))]},
            {"name": "empty", "ceiling": 0, "max_wait": 0, "factories": []}],
        "liveness": [
            {"name": "workshop"},
            {"name": BAD, "factory": WEB, "failing_since": NOW - 600, "why": format!("why {BAD}")}],
        "annexes": [
            {"name": BAD, "factories": [WEB, ODD], "release": "v1<b>", "reachable": false,
             "view_list_at": NOW - 600, "fault": BAD, "plugins": [], "plugins_fault": null}],
        "features": ["archive", BAD],
        "lines": [line(WEB, NOW - 30 * MIN), undecided, quiet,
            {"factory": ODD, "record": bare, "problem": null},
            {"factory": "broken", "record": null, "problem": format!("unreadable: {BAD}")}],
        "disk": {"host": "host-1", "holding": true, "why": "the pool is at 91%", "at": NOW,
            "stale": false, "fs": {"source": "/pool", "mount": "/mnt/pool",
                "total": 1_099_511_627_776_u64, "free": 98_956_046_499_u64}},
    })
}

/// A row of a span: requests, unknown, input, output and cached, and the
/// speeds counted and added up.
fn span(
    at: &str,
    factory: &str,
    model: &str,
    counts: [u64; 5],
    person: &str,
    speed: [u64; 2],
) -> Value {
    let mut v = flow(factory, model, counts, speed);
    v["at"] = json!(at);
    v["person"] = json!(person);
    v["issue"] = json!(null);
    v
}

fn flow(factory: &str, model: &str, counts: [u64; 5], speed: [u64; 2]) -> Value {
    let [requests, unknown, input, output, cached] = counts;
    json!({"factory": factory, "pool": "main", "model": model, "person": "-",
        "requests": requests, "unknown": unknown, "input": input, "output": output,
        "cached": cached, "timed": speed[0], "rate_sum": speed[1]})
}

fn flight(factory: &str, model: &str, requests: u64) -> Value {
    json!({"factory": factory, "pool": "main", "model": model, "person": "-", "requests": requests})
}

/// Nine models, so three share no colour, over both spans, with a person's
/// own work, unknown usage, speeds on both sides of 100 and rows that count
/// nothing.
pub fn full_usage() -> Value {
    const MODELS: [&str; 9] = [
        "large", "small", BAD, "-", "m-five", "m-six", "m-seven", "m-eight", "m-nine",
    ];
    let text = include_str!("../fixtures/usage.json");
    let mut v: Value = serde_json::from_str(text).expect("the numbers");
    v["at"] = json!("2026-11-03T11:59:30Z");
    v["behind_bytes"] = json!(1_234_567);
    v["unreadable"] = json!(1_000);
    v["first_error"] = json!("a line no page may show");
    v["by_issue"] = json!({
        WEB: {"21": {"input": 1_234_567, "output": 300}, "22": {"input": 5, "output": 6}},
        API: {"40": {"input": 0, "output": 0}},
    });
    let each = |f: &dyn Fn(u64, &str) -> Value| -> Vec<Value> {
        MODELS
            .iter()
            .enumerate()
            .map(|(i, m)| f(i as u64, m))
            .collect()
    };
    // A model with a speed in the last minutes, one with it in the hours
    // alone, and one with none.
    v["last_5m"] = json!([
        flow(WEB, "large", [9, 0, 1_200, 30_000, 800], [2, 85_000]),
        flow(API, "m-nine", [2, 1, 90, 10, 0], [1, 120_000])
    ]);
    v["in_flight"] = json!(each(&|i, m| flight(WEB, m, 20 - i)));
    v["last_60m"] = json!(each(&|i, m| flow(
        if i % 2 == 0 { WEB } else { API },
        m,
        [10, i / 8, 9_000 - 900 * i, 100, 50 * i],
        [1, 150_000]
    )));
    let mut hours = each(&|i, m| {
        let (f, who) = [(WEB, "-"), (API, "jules"), (WEB, BAD)][(i % 3) as usize];
        let counts = [3, u64::from(i == 4), 40_000 >> i, 700, 20_000 >> i];
        span("2026-11-03T11", f, m, counts, who, [2, 60_000 + 90_000 * i])
    });
    hours.extend([
        span("2026-11-03T06", WEB, "large", [1, 0, 12, 0, 0], "-", [0, 0]),
        span("2026-11-02T18", WEB, "small", [4, 4, 0, 0, 0], "-", [0, 0]),
        span("2026-11-01T11", WEB, "small", [1, 0, 9, 9, 0], "-", [0, 0]),
    ]);
    v["hours"] = json!(hours);
    v["days"] = json!([
        span(
            "2026-11-03",
            WEB,
            "large",
            [9, 0, 3_000_000_000, 2_500_000, 1],
            "-",
            [0, 0]
        ),
        span(
            "2026-11-02",
            API,
            "small",
            [1, 0, 150_000_000, 5, 0],
            "-",
            [0, 0]
        ),
        span(
            "2026-10-20",
            WEB,
            "large",
            [2, 0, 900_000_000, 7, 0],
            "",
            [0, 0]
        ),
        span("2026-10-05", WEB, "m-six", [1, 0, 1, 1, 0], "-", [0, 0])
    ]);
    v
}

/// More acts than a view holds, one that is no action, one of no ticket, and
/// a why of each length.
pub fn acts() -> Vec<Act> {
    let act = |seq: i64, at: i64, factory: &str, issue: u64, verb: &str, detail: &str| Act {
        seq,
        at,
        factory: factory.to_owned(),
        issue,
        verb: verb.to_owned(),
        detail: detail.to_owned(),
    };
    let long = "a word ".repeat(30);
    let mut out = vec![
        act(1, NOW - 5, WEB, 7, "plan", "Short."),
        act(2, NOW - 5, WEB, 8, BAD, BAD),
        act(3, NOW - 119, ODD, 9, "hold", &long),
        act(
            4,
            NOW - 120,
            WEB,
            0,
            "retry",
            "\n  First   line\nsecond <line>",
        ),
        act(5, NOW - 2 * HOUR, API, 10, "start", &"x".repeat(161)),
        act(6, NOW - 2 * DAY, WEB, 11, "start", ""),
        act(7, NOW + MIN, WEB, 12, "note", "no action"),
        act(8, i64::MAX, WEB, 13, "start", "a moment past the calendar"),
        act(9, NOW - 5, "gone", 14, "start", &"é".repeat(160)),
    ];
    // The newest of all, and none of them an action.
    let quiet = [
        "note", "check", "checked", "ok", "pass", "idle", "nothing", "Checked", "NOTHING",
    ];
    out.extend(quiet.map(|verb| act(0, NOW - 1, ODD, 15, verb, "no action")));
    out.extend((10..30).map(|i| act(i, NOW - i * HOUR, API, i as u64, "start", "next")));
    out
}

/// An answer of the token use with nothing in it but `over`.
fn blank(over: Value) -> Value {
    let mut v = json!({"at": "2026-11-03T11:59:30Z", "live_at": null, "behind_bytes": 0,
        "in_flight": null, "last_5m": [], "last_60m": [], "minutes": [], "hours": [],
        "days": [], "by_issue": {}, "unreadable": 0, "first_error": null});
    for (k, x) in over.as_object().unwrap() {
        v[k] = x.clone();
    }
    v
}

/// An answer of the token use as industry has it.
pub struct Numbers {
    /// The case, or None where the answer is there for the colours it takes alone.
    pub name: Option<&'static str>,
    pub answer: Value,
    /// When it was read.
    pub at: i64,
    /// Whether the last ask failed since.
    pub failed: bool,
}

/// The states of the token panel, one after the other: the colours of the models
/// go on from each to the next.
pub fn numbers_in_turn() -> Vec<Numbers> {
    let read = |name, answer, at| Numbers {
        name,
        answer,
        at,
        failed: false,
    };
    let behind = json!({"behind_bytes": 1, "in_flight": [], "unreadable": 1});
    // One model, its usage never known, all of it a person's.
    let person = json!({"hours": [span("2026-11-03T11", WEB, "small", [2, 2, 90, 10, 0], "jules", [0, 0])],
        "last_5m": [flow(WEB, "small", [2, 2, 90, 10, 0], [0, 0])],
        "in_flight": [flight(WEB, "small", 1)]});
    // Counts no gate means, one that rounds to no rate, and more models in
    // flight than colours with no speed at all.
    let most = u64::MAX;
    let nonsense = json!({"hours": [
            span("2026-11-03T10", WEB, "small", [1, 0, most, most, most], "-", [1, 1]),
            span("2026-11-03T10", WEB, "tiny", [1, 0, 0, 1, 0], "-", [1, 250_000])],
        "in_flight": (0..7).map(|i| flight(WEB, &format!("new-{i}"), 1))
            .chain([flight(WEB, "small", 3), flight(WEB, "tiny", 2)]).collect::<Vec<_>>()});
    let later = |m: &str, n: u64| span("2026-11-03", WEB, m, [1, 0, n, 0, 0], "-", [0, 0]);
    let days = json!({"days": [later("new-a", 30), later("new-b", 20), later("large", 10)]});
    vec![
        read(Some("empty and old"), blank(json!({})), NOW - 121),
        Numbers {
            failed: true,
            ..read(
                Some("still catching up, and the last ask failed"),
                blank(behind),
                NOW - 3 * HOUR,
            )
        },
        read(Some("one model with no speed"), blank(person), NOW),
        read(Some("counts past the end"), blank(nonsense), NOW - 2 * DAY),
        // Six models hold the colours; the next answer's take the ones no
        // longer shown.
        read(None, full_usage(), NOW),
        read(Some("new models take the free colours"), blank(days), NOW),
    ]
}

/// The lines of the gate's `live --json` that a page draws, by their cases. They are
/// drawn beside [`full_usage`], after [`numbers_in_turn`].
pub fn live_lines() -> [(&'static str, Value); 3] {
    let per_second: Vec<u64> = (0..300).map(|i| (i * 37) % 211).collect();
    let seconds = |tokens: &[u64]| {
        json!({"end": "2026-11-03T12:00:00Z", "rows": [
            {"factory": WEB, "person": "-", "pool": "main", "model": "large", "tokens": tokens},
            {"factory": API, "person": "-", "pool": "main", "model": "small", "tokens": tokens}]})
    };
    let two = json!([flight(WEB, "large", 2), flight(API, "small", 5)]);
    [
        ("a live line", two, seconds(&per_second)),
        ("a live line of nothing", json!(null), seconds(&[0; 300])),
        ("a live line with no seconds", json!([]), json!(null)),
    ]
    .map(|(name, in_flight, seconds)| {
        let line = json!({"at": "2026-11-03T12:00:00Z", "live_at": null,
                          "in_flight": in_flight, "seconds": seconds});
        (name, line)
    })
}
