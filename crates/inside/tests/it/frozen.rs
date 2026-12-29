//! What industry and the Interface's program say to each other, a line for each
//! part of it, in `api/inside-calls.txt`: the calls, what each carries, and what it
//! answers. `AGENTS.md` says from when no line of it may go.
//!
//! What a call carries is what left the client. What it answers is industry's own
//! book, `inside-answers.json` of the made-up industry. The public routes (32) are in
//! no book, and the bodies of a page's presses go on as they come: neither has lines
//! for what is in them.
//!
//! It leaves out as well: the values of the headers that a call carries, the kinds of
//! the fields it sends, and which of its parts it always sends; and the answers that
//! the book names under `not_seen_here`, since no test of industry's shows them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use bytes::Bytes;
use hyper::Method;
use serde_json::Value;
use tehas_interface_fake_industry::{FakeIndustry, people as made_up};
use tehas_interface_inside::{Ask, CALLS, Call, PersonHandle, Relay, Start};

use crate::caller;
use crate::calls::{Asked, functions, relayed};

const HEAD: &str = "\
# The calls between industry and the Interface's program: one part a line, sorted.
# From the first beta of a minor release on no line goes. What may be added:
# a call; a part that a call carries, where industry passes over what it does not know;
# a field, but not in what 26 and 27 answer, which refuse one they do not know.
# A new kind of a field, and a new status or type of a call that is here, are changes.
# crates/inside/tests/it/frozen.rs makes it and holds it.
";

fn file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../api/inside-calls.txt")
}

fn book() -> Value {
    let book = include_str!("../../../fake-industry/src/inside-answers.json");
    serde_json::from_str(book).expect("the book reads")
}

/// The calls whose body is the client's own, and not a page's.
const OWN_BODY: [u8; 3] = [25, 26, 29];

/// The headers that are of the connection.
const OF_THE_CONNECTION: [&str; 3] = ["host", "content-length", "transfer-encoding"];

/// What each call is and carries, by what leaves the client when it says all it can.
async fn carried() -> BTreeSet<String> {
    let mut lines: BTreeSet<String> = CALLS
        .iter()
        .map(|c| format!("{:02} call {} {}", c.number, c.method, c.path))
        .collect();
    let fake = FakeIndustry::start().await.expect("the fake binds");
    let inside = caller(&fake);
    let call = Call::with_request_id("r-1")
        .person(PersonHandle::new(made_up::HANDLE))
        .window("w-1");
    let whole = |ask| Relay {
        query: Some("a=b"),
        factory: Some("acme"),
        framed: Some("0123456789abcdef"),
        ..relayed(ask)
    };
    let write = || Ask::Write {
        method: Method::POST,
        body: Some(Bytes::from_static(b"{}")),
    };
    let mut asked = functions(&inside, &call);
    for start in [Start::After(3), Start::Tail(3)] {
        let events = inside.events("acme", Some(start), None, &call);
        asked.push(("events", 15, Box::pin(async move { drop(events.await) })));
    }
    // A stream that goes on from where the browser left it.
    let last = Some("1-1");
    let (live, events) = (
        inside.live(Some("acme"), last, &call),
        inside.events("acme", None, last, &call),
    );
    let ticket = inside.ticket_events("acme", 7, last, &call);
    asked.push(("live", 4, Box::pin(async move { drop(live.await) })));
    asked.push(("events", 15, Box::pin(async move { drop(events.await) })));
    asked.push((
        "ticket_events",
        13,
        Box::pin(async move { drop(ticket.await) }),
    ));
    for ask in [Ask::Read, Ask::Stream, write()] {
        let relay = inside.relay(whole(ask), &call);
        let relay: Asked<'_> = Box::pin(async move { drop(relay.await) });
        asked.push(("relay", 33, relay));
    }
    for (_, number, function) in asked {
        function.await;
        let seen = fake.requests().pop().expect("the call was seen");
        for (name, _) in &seen.headers {
            if !OF_THE_CONNECTION.contains(&&**name) {
                lines.insert(format!("{number:02} carries header {name}"));
            }
        }
        // The relay's query is the view's.
        let query = seen.query.unwrap_or_default();
        let words = query.split('&').filter_map(|pair| pair.split_once('='));
        for (word, _) in words.filter(|_| number != 33) {
            lines.insert(format!("{number:02} carries query {word}"));
        }
        if OWN_BODY.contains(&number) {
            let body: Value = serde_json::from_slice(&seen.body).expect("JSON");
            for field in body.as_object().expect("fields").keys() {
                lines.insert(format!("{number:02} carries field {field}"));
            }
        }
    }
    lines
}

/// What each call answers, by `book`. The states of one status are told together, so
/// that a state may get another name: a field has a line for each kind it comes in,
/// and one more where it is always there.
fn answered(book: &Value) -> BTreeSet<String> {
    let mut lines = BTreeSet::new();
    for (call, states) in book["calls"].as_object().expect("the calls") {
        let number = call.split(' ').next().unwrap_or_default();
        let mut alike: BTreeMap<String, Vec<&Value>> = BTreeMap::new();
        for state in states.as_object().expect("the states").values() {
            let word = |name: &str| state[name].as_str().map(|w| format!(" {w}"));
            let words = [word("type"), word("problem type")];
            let words: String = words.into_iter().flatten().collect();
            let head = format!("{number:0>2} answers {}{words}", state["status"]);
            alike.entry(head).or_default().push(state);
        }
        for (head, states) in alike {
            for (name, form) in parts(&states, &["headers"]) {
                lines.insert(format!("{head} | header {name}: {form}"));
            }
            for (name, kind) in parts(&states, &["fields"]) {
                lines.insert(format!("{head} | field {name}: {kind}"));
            }
            let events = states.iter().filter_map(|s| s["events"].as_object());
            let events: BTreeSet<&String> = events.flat_map(|e| e.keys()).collect();
            for event in events {
                let of = |s: &&&Value| s["events"].get(event).is_some();
                let has: Vec<&Value> = states.iter().filter(of).copied().collect();
                for state in &has {
                    let id = &state["events"][event]["id"];
                    lines.insert(format!("{head} | event {event}, an id: {id}"));
                }
                for (name, kind) in parts(&has, &["events", event, "data"]) {
                    lines.insert(format!("{head} | event {event}, {name}: {kind}"));
                }
            }
            lines.insert(head);
        }
    }
    lines
}

/// What the field `name` stands in, or None for one that stands in the answer itself.
fn parent(name: &str) -> Option<&str> {
    let list = name.strip_suffix("[]");
    let of = list.or_else(|| Some(name.rsplit_once('.')?.0));
    of.filter(|of| !of.is_empty())
}

/// Each name at `at` of `states` with its kind, and with `always` where each of them
/// that has what it stands in has it too.
fn parts(states: &[&Value], at: &[&str]) -> BTreeSet<(String, String)> {
    let of = |s: &Value| at.iter().fold(s.clone(), |s, name| s[*name].clone());
    let mut all = BTreeSet::new();
    let mut always: BTreeMap<String, usize> = BTreeMap::new();
    let holds = |state: &&&Value, name: &str| {
        let parts = of(state);
        parts[name].as_str().is_some_and(|kind| kind != "null")
    };
    for state in states {
        for (name, kind) in of(state).as_object().into_iter().flatten() {
            let kind = kind.as_str().unwrap_or_default();
            let whole = kind.strip_suffix(", sometimes");
            if whole.is_none() {
                *always.entry(name.clone()).or_default() += 1;
            }
            for kind in whole.unwrap_or(kind).split(" or ") {
                all.insert((name.clone(), kind.to_owned()));
            }
        }
    }
    let always = always.into_iter().filter(|(name, n)| {
        let of_parent = |p| states.iter().filter(|s| holds(s, p)).count();
        *n == parent(name).map_or(states.len(), of_parent)
    });
    all.extend(always.map(|(name, _)| (name, "always".to_owned())));
    all
}

/// The lines of `recorded` that `now` lacks, and those that nobody wrote down.
fn differ(recorded: &str, now: &BTreeSet<String>) -> (Vec<String>, Vec<String>) {
    let recorded = recorded.lines().filter(|l| !l.starts_with('#'));
    let recorded: BTreeSet<String> = recorded.map(str::to_owned).collect();
    let less = |a: &BTreeSet<String>, b: &BTreeSet<String>| a.difference(b).cloned().collect();
    (less(&recorded, now), less(now, &recorded))
}

async fn now() -> BTreeSet<String> {
    let mut lines = carried().await;
    lines.extend(answered(&book()));
    lines
}

/// A call that is gone, or carries or answers something else than is written down, is
/// red. So is a new part that is not written down yet.
#[tokio::test]
async fn the_calls_are_as_they_are_written_down() {
    let recorded = std::fs::read_to_string(file()).expect("api/inside-calls.txt");
    let (gone, new) = differ(&recorded, &now().await);
    assert!(
        gone.is_empty(),
        "changed or gone, which AGENTS.md forbids from the first beta on: {gone:#?}"
    );
    assert!(new.is_empty(), "write them down (`write_them`): {new:#?}");
    let lines: Vec<&str> = recorded
        .strip_prefix(HEAD)
        .expect("its head")
        .lines()
        .collect();
    assert!(lines.is_sorted(), "one is not in its place");
}

/// Writes the file, for a change that is meant: read what it changes.
/// `cargo test -p tehas-interface-inside --test it -- --ignored write_them`
#[tokio::test]
#[ignore = "writes api/inside-calls.txt"]
async fn write_them() {
    let lines: Vec<String> = now().await.into_iter().collect();
    std::fs::write(file(), format!("{HEAD}{}\n", lines.join("\n"))).expect("it writes");
}

/// Each way an answer can change is a line that is gone, and what is added is none.
#[test]
fn a_changed_answer_is_found_and_an_added_one_harms_nothing() {
    let recorded: Vec<String> = answered(&book()).into_iter().collect();
    let recorded = recorded.join("\n");
    let gone = |change: &dyn Fn(&mut Value)| {
        let mut book = book();
        change(&mut book);
        differ(&recorded, &answered(&book)).0
    };
    type Change = (&'static str, fn(&mut Value));
    let known = "/calls/5 known/good";
    let changes: [Change; 7] = [
        ("a call", |b| {
            drop(b["calls"].as_object_mut().unwrap().remove("5 known"))
        }),
        ("a status", |b| {
            b["calls"]["28 people sign-out"]
                .as_object_mut()
                .unwrap()
                .values_mut()
                .for_each(|s| s["status"] = 299.into())
        }),
        ("a type", |b| {
            b["calls"]["5 known"]
                .as_object_mut()
                .unwrap()
                .values_mut()
                .for_each(|s| s["type"] = "text/plain".into())
        }),
        ("a field", |b| {
            b["calls"]["1 hello"]
                .as_object_mut()
                .unwrap()
                .values_mut()
                .for_each(|s| drop(s["fields"].as_object_mut().map(|f| f.remove("listen"))))
        }),
        ("a kind", |b| {
            b["calls"]["1 hello"]
                .as_object_mut()
                .unwrap()
                .values_mut()
                .for_each(|s| s["fields"]["listen"] = "null".into())
        }),
        ("one that was always there", |b| {
            b["calls"]["1 hello"]["good"]["fields"]["listen"] = "text, sometimes".into()
        }),
        ("an event", |b| {
            b["calls"]["4 live"]
                .as_object_mut()
                .unwrap()
                .values_mut()
                .for_each(|s| s["events"] = Value::Null)
        }),
    ];
    assert!(book().pointer(known).is_some());
    for (what, change) in changes {
        assert!(!gone(&change).is_empty(), "{what} went and nobody saw it");
    }
    // A field that stands in another, which not every state has.
    for (call, field) in [
        ("1 hello", "proxy.word"),
        ("2 status", "pools[].factories[].name"),
        ("2 status", "lines[].factory"),
    ] {
        let change = |b: &mut Value| {
            let states = b["calls"][call].as_object_mut().unwrap().values_mut();
            let of = states.filter(|s| s["fields"][field].is_string());
            assert!(
                of.map(|s| s["fields"][field] = "text, sometimes".into())
                    .count()
                    > 0
            );
        };
        let line = format!("field {field}: always");
        let gone = gone(&change);
        assert!(gone.iter().any(|l| l.ends_with(&line)), "{call}: {gone:?}");
    }
    let added = gone(&|b| {
        b["calls"]["1 hello"]["good"]["fields"]["new"] = "text".into();
        b["calls"]["99 new"]["good"]["status"] = 200.into();
    });
    assert_eq!(added, [""; 0]);
}
