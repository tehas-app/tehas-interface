//! What a call with no person hands on of what industry said: no name of a
//! person, no sentence that somebody wrote and no text of an error, also where
//! industry gives them. The same answers read for a person have them all.

use std::collections::BTreeSet;

use serde_json::{Value, json};
use tehas_interface_fake_industry::{Answer, FakeIndustry, Frame, people as made_up};
use tehas_interface_inside::{CALLS, Call, Inside, PersonHandle};
use tehas_interface_model::usage::{LIVE_SECONDS, SOMEBODY};

use crate::caller;

/// The reads whose answer is kept short for nobody.
const KEPT_SHORT: [u8; 5] = [2, 3, 4, 6, 10];
/// The other reads, by why nobody may have them as they are: they have a name of
/// no person (1, 5, 9, 30), hold what the code host itself shows (11, 12, 13),
/// belong to the chat, whose readers industry knows (14 to 17), say in cells what
/// industry made of the status it gives to the same caller (8), are about the
/// caller alone (27), are bytes that the program does not read (32, 33), or are
/// told by industry to a factory's labellers alone (34).
const AS_THEY_ARE: [u8; 16] = [1, 5, 8, 9, 11, 12, 13, 14, 15, 16, 17, 27, 30, 32, 33, 34];

/// What every planted word begins with.
const WORD: &str = "who-";

fn words(text: &str) -> BTreeSet<String> {
    let part = |c: &char| c.is_ascii_alphanumeric() || *c == '-';
    let starts = text.match_indices(WORD);
    starts
        .map(|(at, _)| text[at..].chars().take_while(part).collect())
        .collect()
}

fn row(person: &str, more: Value) -> Value {
    let mut row = json!({"factory": "acme", "person": person, "issue": null, "pool": "main",
        "model": "m", "requests": 1, "unknown": 0, "input": 20, "output": 5, "cached": 0});
    let more = more.as_object().expect("an object").clone();
    row.as_object_mut().expect("an object").extend(more);
    row
}

/// What is in flight has fewer fields.
fn flight(person: &str) -> Value {
    json!({"factory": "acme", "person": person, "pool": "main", "model": "m", "requests": 1})
}

/// And a row of the last minutes names no issue.
fn flow(person: &str) -> Value {
    let mut row = row(person, json!({}));
    row.as_object_mut().expect("an object").remove("issue");
    row
}

/// Two people's rows and the factory's own, under the names `who-{of}-1` and
/// `who-{of}-2`.
fn rows(of: &str, more: Value) -> Value {
    each(of, |name| row(name, more.clone()))
}

/// The same, each made by `of_name`.
fn each(of: &str, of_name: impl Fn(&str) -> Value) -> Value {
    let names = [
        format!("{WORD}{of}-1"),
        "-".to_owned(),
        format!("{WORD}{of}-2"),
    ];
    json!(names.map(|name| of_name(&name)))
}

fn live_line() -> Value {
    json!({"at": "2026-11-01T12:00:01Z", "live_at": null,
        "in_flight": each("live-flight", flight),
        "seconds": {"end": "2026-11-01T12:00:01Z",
            "rows": each("live-seconds", |name| json!({"factory": "acme", "person": name,
                "pool": "main", "model": "m", "tokens": vec![7; LIVE_SECONDS]}))}})
}

/// Industry, with a word in each place a person or a sentence can stand in.
fn fill(fake: &FakeIndustry) {
    let status = json!({
        "api": 2, "at": 1,
        "pools": [{"name": "main", "ceiling": 4, "max_wait": 60, "factories": [{
            "name": "acme", "priority": "high", "tag": "v1.0.0", "installed": "v1.0.0",
            "running": 1, "cycles": 2, "plan": true, "why": "fair share", "held": 0,
            "blockers": ["who-blocker"], "problem": "who-problem",
            "alerts": [{"kind": "paused", "since": 1, "text": "who-pause",
                "link": "https://forge.example.org/who-link"}],
        }]}],
        "disk": {"host": "who-host", "holding": true, "why": "who-disk", "stale": false,
            "fs": null},
        "liveness": [{"name": "gateway", "failing_since": 1, "why": "who-liveness"}],
        "lines": [{"factory": "acme", "record": null, "problem": "who-record"}],
        "annexes": [{"name": "green", "factories": ["acme"], "release": null,
            "reachable": false, "view_list_at": null, "fault": "who-fault"}],
    });
    let mut usage = json!({
        "at": "2026-11-01T12:00:00Z", "live_at": null, "behind_bytes": 0,
        "in_flight": each("flight", flight),
        "last_5m": each("last-5m", flow), "last_60m": each("last-60m", flow),
        "minutes": rows("minutes", json!({"at": "2026-11-01T11:59"})),
        "hours": rows("hours", json!({"at": "2026-11-01T11"})),
        "days": rows("days", json!({"at": "2026-11-01"})),
        "unreadable": 1, "first_error": "who-first-error",
    });
    usage["live_line"] = live_line();
    usage["colours"] = json!({"m": 2});
    let acts = json!([
        {"seq": 2, "at": 2, "factory": "acme", "issue": 7, "verb": "who-verb",
            "detail": "who-detail"},
        {"seq": 1, "at": 1, "factory": "acme", "issue": 7, "verb": "note", "detail": "one"},
    ]);
    for (path, body) in [
        ("/v1/status", &status),
        ("/v1/usage", &usage),
        ("/v1/activity", &acts),
        ("/v1/f/acme/milestones", &milestones()),
    ] {
        fake.record("GET", path, Answer::json(body));
    }
    let lines = [
        ("seen", r#"{"seen":"whole 00000000000000aa"}"#.to_owned()),
        ("second", live_line().to_string()),
        ("second", "who-no-line".to_owned()),
    ];
    let lines = lines.map(|(event, data)| Frame::Event {
        id: None,
        event: Some(event.to_owned()),
        data,
    });
    fake.record("GET", "/v1/live", Answer::sse(&lines).odd());
}

/// A view with a word in each field that nobody has named for a stranger.
fn milestones() -> Value {
    let shown = json!({"number": 1, "title": "0.9", "version": "0.9", "open_issues": 1,
        "closed_issues": 2, "epics": [{"number": 3, "title": "An epic", "new": "who-new-epic"}],
        "new": "who-new-milestone"});
    json!({"view": {
        "repo": "example/acme", "latest": "0.8.1", "own_releases": false, "hand": false,
        "current": shown, "next": null, "later": [shown], "backlog": shown, "target": "0.9",
        "epics": [], "patch_holds": [{"number": 4, "title": "A fix"}],
        "pending": {"version": "0.9.0", "kind": "minor", "pull": 12, "pressed_by": "who-pressed",
            "pressed_at": 1, "holds": [4], "head": "who-head"},
        "buttons": {"patch": null, "minor": "0.9.0", "new": "who-new-button"},
        "bump": {"number": 12, "open": true, "head": "who-head", "mergeable": true,
            "mergeable_state": "clean"},
        "new": "who-new-field",
    }})
}

/// Each read kept short, as text, by its number.
async fn read(inside: &Inside, call: &Call) -> Vec<(u8, String)> {
    let status = inside.status(call).await.expect("a status").0;
    let usage = inside.usage(call).await.expect("the token use").0;
    let acts = inside.activity(call).await.expect("the activity").0;
    let view = inside.milestones("acme", call).await.expect("a view");
    let mut live = inside.live(None, None, call).await.expect("a stream");
    let mut events = Vec::new();
    while let Some(event) = live.next().await.expect("an event") {
        events.push(format!("{event:?}"));
    }
    assert_eq!(events.len(), 3);
    assert!(events[0].contains("whole 00000000000000aa"), "{events:?}");
    vec![
        (2, format!("{status:?}")),
        (3, format!("{usage:?}")),
        (4, events.join("\n")),
        (6, format!("{acts:?}")),
        (10, String::from_utf8_lossy(&view).into_owned()),
    ]
}

#[tokio::test]
async fn a_read_for_nobody_holds_no_name_and_no_sentence() {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    let inside = caller(&fake);
    fill(&fake);
    let someone = Call::none().person(PersonHandle::new(made_up::HANDLE));
    let theirs = read(&inside, &someone).await;
    let all = |of: &[(u8, String)]| -> BTreeSet<String> {
        of.iter().flat_map(|(_, text)| words(text)).collect()
    };
    let planted = [
        "blocker",
        "days-1",
        "days-2",
        "detail",
        "disk",
        "fault",
        "first-error",
        "flight-1",
        "flight-2",
        "head",
        "host",
        "hours-1",
        "hours-2",
        "last-5m-1",
        "last-5m-2",
        "last-60m-1",
        "last-60m-2",
        "link",
        "live-flight-1",
        "live-flight-2",
        "live-seconds-1",
        "live-seconds-2",
        "liveness",
        "minutes-1",
        "minutes-2",
        "new-button",
        "new-epic",
        "new-field",
        "new-milestone",
        "no-line",
        "pause",
        "pressed",
        "problem",
        "record",
        "verb",
    ];
    let planted: BTreeSet<String> = planted.iter().map(|w| format!("{WORD}{w}")).collect();
    assert_eq!(
        all(&theirs),
        planted,
        "a word nobody could read proves nothing"
    );

    let nobodys = read(&inside, &Call::none()).await;
    for (number, text) in &nobodys {
        assert_eq!(words(text), BTreeSet::new(), "{number}: {text}");
    }
    let numbers: Vec<u8> = nobodys.iter().map(|(number, _)| *number).collect();
    assert_eq!(numbers, KEPT_SHORT);
}

/// The numbers are the same for both, a person's work under one name, and so are the
/// models' colours.
#[tokio::test]
async fn the_local_work_of_all_people_is_one_sum() {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    let inside = caller(&fake);
    fill(&fake);
    let read = inside.usage(&Call::none()).await.expect("the token use").0;
    let read = read.last.expect("a read");
    let hours = read.usage.answer().hours.iter();
    let hours: Vec<_> = hours
        .map(|r| (r.person.as_str(), r.requests, r.input, r.output))
        .collect();
    assert_eq!(hours, [(SOMEBODY, 2, 40, 10), ("-", 1, 20, 5)]);
    let seconds = read.live.expect("a line").seconds.expect("its seconds");
    let first = seconds
        .rows
        .iter()
        .map(|r| (r.person.as_str(), r.tokens[0]));
    assert_eq!(first.collect::<Vec<_>>(), [(SOMEBODY, 14), ("-", 7)]);
    let colours = read.colours.expect("the colours");
    assert_eq!(colours[1].as_deref(), Some("m"));
}

/// That the disk guard holds every factory is for nobody too, and the host and
/// the reason are not.
#[tokio::test]
async fn nobody_reads_that_the_disk_guard_holds() {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    let inside = caller(&fake);
    for holding in [true, false] {
        let disk = json!({"host": "who-host", "holding": holding, "why": "who-disk",
            "stale": false, "fs": null});
        let status = json!({"api": 2, "at": 1, "pools": [], "disk": disk});
        fake.record("GET", "/v1/status", Answer::json(&status));
        let status = inside.status(&Call::none()).await.expect("the status").0;
        assert_eq!((status.hold, status.disk), (holding, None));
    }
}

/// What the page reads of a view is there for nobody too, and where there is
/// none a sentence that is true before the first read and of one that failed.
#[tokio::test]
async fn a_view_for_nobody_is_whole_but_for_the_names() {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    let inside = caller(&fake);
    fill(&fake);
    let read = async || {
        let read = inside.milestones("acme", &Call::none()).await;
        serde_json::from_slice::<Value>(&read.expect("a view")).expect("JSON")
    };
    let view = &read().await["view"];
    let of = &milestones()["view"];
    for same in [
        "repo",
        "latest",
        "own_releases",
        "hand",
        "next",
        "target",
        "epics",
        "patch_holds",
    ] {
        assert_eq!(view[same], of[same], "{same}");
    }
    assert_eq!(
        view["current"]["epics"][0],
        json!({"number": 3, "title": "An epic"})
    );
    assert_eq!(view["pending"]["pressed_by"], "");
    assert_eq!(view["pending"]["pull"], 12);

    let said =
        json!({"error": "There are no milestones to show now. They are read every few minutes."});
    for why in ["/srv/who-path did not open", "GitHub has not been read yet"] {
        let none = json!({"error": why});
        fake.record("GET", "/v1/f/acme/milestones", Answer::json(&none));
        assert_eq!(read().await, said, "{why}");
    }
}

/// Whoever has no account reads the count of cycles with its doubt, or without one, as
/// a person does. An industry that says nothing of a doubt has none.
#[tokio::test]
async fn a_count_that_is_not_sure_is_told_so_to_nobody_too() {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    let inside = caller(&fake);
    for (said, unsure) in [(None, false), (Some(false), false), (Some(true), true)] {
        let mut slots = json!({"lanes": 4, "allowed": 3, "busy": 2});
        if let Some(said) = said {
            slots["busy_unsure"] = json!(said);
        }
        let counts = json!({"can_start": 0, "needs_approval": 0, "waits": 0, "stuck": 0,
            "running": 2, "held": 0, "in_review": 0});
        let record = json!({"factory": "acme", "at": 1000, "fresh_for": 600, "shift": null,
            "holds": null, "queue": {"read_at": 1000, "slots": slots, "counts": counts,
            "oldest_approval": null}});
        let status = json!({"api": 2, "at": 1, "pools": [],
            "disk": {"host": "acme-host", "holding": false, "why": "room enough", "stale": false, "fs": null},
            "lines": [{"factory": "acme", "record": record, "problem": null}]});
        fake.record("GET", "/v1/status", Answer::json(&status));
        let person = Call::none().person(PersonHandle::new(made_up::HANDLE));
        for call in [Call::none(), person] {
            let status = inside.status(&call).await.expect("the status").0;
            let record = status.lines[0].record.as_ref().expect("a record");
            let slots = record.queue.as_ref().expect("a queue").slots;
            assert_eq!((slots.busy, slots.busy_unsure), (2, unsure), "{said:?}");
            // Handed on, it is there only when it is so.
            let on = serde_json::to_value(slots).expect("JSON");
            assert_eq!(on.get("busy_unsure"), unsure.then_some(&json!(true)));
        }
    }
}

/// A new read is in neither list, and says here which one it is for.
#[test]
fn every_read_says_what_nobody_gets_of_it() {
    let reads = CALLS.iter().filter(|c| ["GET", "ANY"].contains(&c.method));
    let reads: BTreeSet<u8> = reads.map(|c| c.number).collect();
    let named: Vec<u8> = [&KEPT_SHORT[..], &AS_THEY_ARE].concat();
    assert_eq!(reads.len(), named.len());
    assert_eq!(reads, named.into_iter().collect());
}
