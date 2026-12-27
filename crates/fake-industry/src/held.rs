//! Holds what a test records to the book of what industry answers,
//! `inside-answers.json`: a copy of industry's own, whose release stands in
//! `inside-answers.source.json`. How the book is made and read is said in
//! industry's `crates/workshop/tests/it/inside_answers.rs`.
//!
//! An answer is held by its status, its content type, the last word of its problem
//! type and the form of the headers that the client reads. Where the program itself
//! reads the answer, it has no field that industry's has not and none of another
//! kind. It is not held to have every field: a test may say what it is about alone.
//! One that is odd on purpose says so with [`Answer::odd`].

use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde_json::{Map, Value};

use crate::{Answer, End};

static BOOK: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("inside-answers.json")).expect("the book reads")
});

/// The calls by their numbers in the book.
const CALLS: [(u8, &str, &str); 28] = [
    (1, "GET", "/v1/hello"),
    (2, "GET", "/v1/status"),
    (3, "GET", "/v1/usage"),
    (4, "GET", "/v1/live"),
    (5, "GET", "/v1/known"),
    (6, "GET", "/v1/activity"),
    (8, "GET", "/v1/line"),
    (9, "GET", "/v1/factories"),
    (10, "GET", "/v1/f/*/milestones"),
    (11, "GET", "/v1/f/*/releases"),
    (12, "GET", "/v1/f/*/ticket/*"),
    (13, "GET", "/v1/f/*/ticket/*/events"),
    (14, "GET", "/v1/f/*/lines"),
    (15, "GET", "/v1/f/*/events"),
    (16, "GET", "/v1/f/*/queue"),
    (17, "GET", "/v1/f/*/waits"),
    (18, "POST", "/v1/f/*/milestones"),
    (20, "POST", "/v1/f/*/ticket/*/act"),
    (21, "POST", "/v1/f/*/say"),
    (22, "POST", "/v1/f/*/waits"),
    (23, "POST", "/v1/f/*/queue"),
    (24, "POST", "/v1/f/*/control"),
    (25, "POST", "/v1/people/link"),
    (26, "POST", "/v1/people/exchange"),
    (27, "GET", "/v1/people/reads/*"),
    (28, "DELETE", "/v1/people"),
    (29, "POST", "/v1/people/frame"),
    (30, "GET", "/v1/annexes"),
];
const HELD: (u8, &str, &str) = (34, "GET", "/v1/f/*/held");
/// Whatever the annex answers comes through it.
const RELAY: u8 = 33;

/// The calls whose good answers go on to the page unread (the book's
/// `not_judged`), and the relay: their fields are not held.
const UNREAD: [u8; 17] = [
    9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 20, 21, 22, 23, 24, 33, 34,
];

/// What industry answers and the book does not have: the call, or 0 for each, the
/// field or the header, its kind, and why it stands here. A line that the book has
/// is red in a test.
const NOT_IN_THE_BOOK: &[(u8, &str, &str, &str)] = &[
    (1, "proxy", "object", PROXY),
    (1, "proxy.address", "text", PROXY),
    (1, "proxy.word", "text", PROXY),
    (1, "origins[].site", "annex-view", VIEWS),
    (1, "origins[].annex", "text", VIEWS),
    (2, "hold", "yes or no", HOLDS),
    (3, "live_at", "null", GATE),
    (3, "in_flight", "null", GATE),
    (3, "live_line.live_at", "null", GATE),
    (3, "colours.*", "whole number", MODELS),
    (4, "live_at", "null", GATE),
    (4, "seconds", "null", GATE),
    (30, "annexes[].view_origin", "null", ALONE),
    (0, "x-industry-seen", "waiting <16 hex digits>", ASKING),
];
const PROXY: &str = "industry names the people's proxy where it knows it";
const VIEWS: &str = "industry names a site for the views of each annex";
const HOLDS: &str = "industry says it while the disk guard holds every factory";
const GATE: &str = "the gate says null of what it does not know";
const MODELS: &str = "the book has the two models of its own test by name";
const ALONE: &str = "an annex may have no site for its views";
const ASKING: &str = "industry still asks the code host for some of a person's rights";

/// The number of the call `method` and `path`, where industry has it and the book
/// can hold it. The public routes (32) are not in the book.
pub fn call_of(method: &str, path: &str) -> Option<u8> {
    if path.starts_with("/v1/relay/") {
        return Some(RELAY);
    }
    let is = |of: &str| {
        let (mut of, mut path) = (of.split('/'), path.split('/'));
        let same = of.by_ref().all(|o| {
            let here = path.next();
            here.is_some_and(|here| o == here || (o == "*" && !here.is_empty()))
        });
        same && path.next().is_none()
    };
    let mut all = CALLS.iter().chain([&HELD]);
    let found = all.find(|(_, m, of)| *m == method && is(of));
    found.map(|(number, ..)| *number)
}

/// Stops the test that records `answer` for `method` and `path` where industry
/// would never give it.
#[track_caller]
pub(crate) fn hold(method: &str, path: &str, answer: &Answer) {
    if let Some(number) = call_of(method, path)
        && let Err(why) = judged(number, answer)
    {
        stop(&format!("{method} {path}"), &why);
    }
}

/// The same for a family of calls, by the head of their `METHOD /path`. One that is
/// of several calls of the book at once has no entry to be held to.
#[track_caller]
pub(crate) fn hold_family(prefix: &str, answer: &Answer) {
    let (method, head) = prefix.split_once(' ').unwrap_or((prefix, ""));
    if let Some(number) = call_of(method, &format!("{head}x"))
        && let Err(why) = judged(number, answer)
    {
        stop(prefix, &why);
    }
}

#[track_caller]
fn stop(call: &str, why: &str) -> ! {
    panic!(
        "industry never answers {call} so: {why}. Record what it does answer \
         (inside-answers.json), or say Answer::odd() where the test is about an odd answer"
    );
}

/// Why `answer` is none of industry's to the call `number`.
fn judged(number: u8, answer: &Answer) -> Result<(), String> {
    if answer.odd || matches!(answer.end, End::Never | End::CutOff) {
        return Ok(());
    }
    let is_problem = answer.content_type == "application/problem+json";
    let body: Option<Value> = serde_json::from_slice(&answer.body).ok();
    let word = match &body {
        Some(body) if is_problem => body["type"].as_str().map(last_word),
        _ => None,
    };
    let status = answer.status;
    if let Some(word) = word
        && is_named_as_missing(number, &format!("{status} {word}"))
    {
        return headers(number, answer, None);
    }
    let of_status: Vec<&Value> = entries(number)
        .filter(|e| e["status"] == u64::from(status))
        .collect();
    if of_status.is_empty() {
        return Err(format!("it has no {status} {}", word.unwrap_or_default()));
    }
    // An annex has types of its own.
    let is_of_annex = number == RELAY && status == 200;
    let mut like = of_status;
    if !is_of_annex {
        like.retain(|e| e["type"].as_str().unwrap_or_default() == answer.content_type);
    }
    if like.is_empty() {
        return Err(format!(
            "no {status} is of the type {:?}",
            answer.content_type
        ));
    }
    if is_problem && !is_of_annex {
        like.retain(|e| e["problem type"].as_str().map(last_word) == word);
        if like.is_empty() {
            return Err(format!("no {status} has the problem type {word:?}"));
        }
    }
    headers(number, answer, Some(&like))?;
    if UNREAD.contains(&number) || status == 204 {
        return Ok(());
    }
    if answer.content_type == "text/event-stream" {
        return in_one_of(&like, |entry| events(number, &answer.body, entry));
    }
    // Nothing is said of half an answer.
    if matches!(answer.end, End::Broken | End::Open) {
        return Ok(());
    }
    let body = body.ok_or("the body is no JSON")?;
    in_one_of(&like, |entry| fields(number, &[&body], &entry["fields"]))
}

fn entries(number: u8) -> impl Iterator<Item = &'static Value> {
    let calls = BOOK["calls"].as_object().expect("the calls");
    let is = move |name: &str| name.split(' ').next() == Some(&*number.to_string());
    let call = calls.iter().find(|(name, _)| is(name));
    let states = call.and_then(|(_, states)| states.as_object());
    states.expect("the states of the call").values()
}

/// Nothing of two states is put together, so one entry has the whole answer. The
/// reason is that of the entry it is nearest to.
fn in_one_of(entries: &[&Value], wrong: impl Fn(&Value) -> Vec<String>) -> Result<(), String> {
    let nearest = entries.iter().map(|e| wrong(e)).min_by_key(Vec::len);
    let wrong = nearest.unwrap_or_default();
    if wrong.is_empty() {
        return Ok(());
    }
    Err(wrong.join(", and "))
}

fn last_word(of: &str) -> &str {
    of.rsplit([':', '/']).next().unwrap_or(of)
}

/// Whether `what`, a status and a word, is on the book's own list of what it does
/// not show of the call.
fn is_named_as_missing(number: u8, what: &str) -> bool {
    let of = |calls: &str| {
        calls.split(' ').any(|part| {
            let (from, to) = part.split_once('-').unwrap_or((part, part));
            let range = from.parse::<u8>().ok().zip(to.parse().ok());
            range.is_some_and(|(from, to)| (from..=to).contains(&number))
        })
    };
    let lines = BOOK["not_seen_here"]["all"].as_array().expect("the list");
    lines.iter().filter_map(Value::as_str).any(|line| {
        let mut parts = line.split(" | ");
        parts.next().is_some_and(of) && parts.next() == Some(what)
    })
}

fn is_in_no_book(number: u8, at: &str, kind: &str) -> bool {
    let is =
        |(n, a, k, _): &(u8, &str, &str, &str)| (*n == number || *n == 0) && (*a, *k) == (at, kind);
    NOT_IN_THE_BOOK.iter().any(is)
}

/// Whether each header that the client reads is one that an entry of `like` has, and
/// is written as industry writes it.
fn headers(number: u8, answer: &Answer, like: Option<&[&Value]>) -> Result<(), String> {
    for (name, value) in &answer.headers {
        let form = std::str::from_utf8(value).ok();
        let form = match name.as_str() {
            "age" => form.and_then(|v| digits(v).then(|| "whole seconds".to_owned())),
            "x-industry-annex-status" => form.and_then(|v| digits(v).then(|| v.to_owned())),
            "x-industry-relay" => form.and_then(|v| is_a_word(v).then(|| v.to_owned())),
            "x-industry-seen" => form.and_then(seen_form),
            "x-industry-read-failed" => form.and_then(failure_form),
            _ => continue,
        };
        let Some(form) = form else {
            return Err(format!("the header {name} is not written so"));
        };
        let all: Vec<&Value> = match like {
            Some(like) => like.to_vec(),
            None => entries(number).collect(),
        };
        let mut has = all.iter().filter_map(|e| e["headers"][name].as_str());
        // The status of an annex and the way a read failed are of the moment.
        let any = matches!(
            name.as_str(),
            "x-industry-annex-status" | "x-industry-read-failed"
        );
        if !has.any(|had| any || had == form) && !is_in_no_book(number, name, &form) {
            return Err(format!("no such answer has the header {name}: {form}"));
        }
    }
    Ok(())
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn is_a_word(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_lowercase() || b == b'-')
}

fn seen_form(value: &str) -> Option<String> {
    let (word, mark) = value.split_once(' ')?;
    let hex = mark.len() == 16 && mark.bytes().all(|b| b.is_ascii_hexdigit());
    (hex && is_a_word(word)).then(|| format!("{word} <16 hex digits>"))
}

fn failure_form(value: &str) -> Option<String> {
    let said: Map<String, Value> = serde_json::from_str(value).ok()?;
    let whole = said.len() == 2 && said.get("at")?.is_i64();
    let is = said.is_empty() || (whole && said.get("kind")?.as_str().is_some_and(is_a_word));
    is.then(|| "a failure".to_owned())
}

/// What of the whole events in `body` the stream `entry` has not.
fn events(number: u8, body: &[u8], entry: &Value) -> Vec<String> {
    let text = String::from_utf8_lossy(body);
    let mut all: BTreeMap<String, Vec<(bool, String)>> = BTreeMap::new();
    let whole = text.rsplit_once("\n\n").map_or("", |(whole, _)| whole);
    for block in whole.split("\n\n") {
        let (mut name, mut id, mut data) = ("message", false, Vec::new());
        for line in block.lines().filter(|l| !l.starts_with(':')) {
            match line.split_once(": ") {
                Some(("event", of)) => name = of,
                Some(("id", _)) => id = true,
                Some(("data", of)) => data.push(of),
                _ => return vec![format!("no stream has the line {line:?}")],
            }
        }
        if !data.is_empty() {
            let of_name = all.entry(name.to_owned()).or_default();
            of_name.push((id, data.join("\n")));
        }
    }
    let mut wrong = Vec::new();
    for (name, said) in all {
        let has = &entry["events"][&name];
        if has.is_null() {
            wrong.push(format!("the stream has no event {name:?}"));
            continue;
        }
        if said.iter().any(|(id, _)| has["id"] != *id) {
            wrong.push(format!("the id of the event {name:?} is there or not"));
        }
        let read: Result<Vec<Value>, _> =
            said.iter().map(|(_, d)| serde_json::from_str(d)).collect();
        match read {
            Ok(data) => {
                let data: Vec<&Value> = data.iter().collect();
                wrong.extend(fields(number, &data, &has["data"]));
            }
            Err(_) => wrong.push(format!("the data of the event {name:?} is no JSON")),
        }
    }
    wrong
}

/// What of `values`, which stand at one place, `has` does not have.
fn fields(number: u8, values: &[&Value], has: &Value) -> Vec<String> {
    let mut wrong = Vec::new();
    for value in values {
        walk(number, "", value, has, &mut wrong);
    }
    wrong.sort();
    wrong.dedup();
    wrong
}

fn walk(number: u8, at: &str, value: &Value, has: &Value, wrong: &mut Vec<String>) {
    let name = if at.is_empty() { "(all)" } else { at };
    let kind = kind_of(at, value);
    let known = has[name].as_str();
    if !is_in_no_book(number, name, &kind) {
        let Some(known) = known else {
            wrong.push(format!("it has no field {name}"));
            return;
        };
        let kinds = kinds(known);
        if kinds == ["null"] {
            return;
        }
        if !kinds.iter().any(|k| is_of(&kind, k)) {
            wrong.push(format!("{name} is {known}, not {kind}"));
            return;
        }
    }
    match value {
        Value::Array(all) => {
            let below = format!("{at}[]");
            // The book's own list was empty, and says nothing of what is in one.
            if has[&below].is_string() {
                for one in all {
                    walk(number, &below, one, has, wrong);
                }
            }
        }
        Value::Object(all) => {
            let path = |key: &str| match at {
                "" => key.to_owned(),
                at => format!("{at}.{key}"),
            };
            let any = path("*");
            let of_names = has[&any].is_string()
                || NOT_IN_THE_BOOK
                    .iter()
                    .any(|l| (l.0, l.1) == (number, &*any));
            for (key, one) in all {
                let key = if of_names { "*" } else { key };
                walk(number, &path(key), one, has, wrong);
            }
        }
        _ => {}
    }
}

/// The kinds of a field in the book: `yes or no` is one of them.
fn kinds(known: &str) -> Vec<&str> {
    let known = known.strip_suffix(", sometimes").unwrap_or(known);
    let mut all: Vec<&str> = known.split(" or ").collect();
    if known.ends_with("yes or no") {
        all.truncate(all.len() - 2);
        all.push("yes or no");
    }
    all
}

/// Whether a value of `kind` is also one of `known`: a time is a text, and a whole
/// number is a number.
fn is_of(kind: &str, known: &str) -> bool {
    let wider = [("text of a time", "text"), ("whole number", "number")];
    kind == known || wider.contains(&(kind, known))
}

/// The kind of a value as the book says it, and the word itself where the client
/// reads one of a few.
fn kind_of(at: &str, value: &Value) -> String {
    let kind = match value {
        Value::Null => "null",
        Value::Bool(_) => "yes or no",
        Value::Number(n) if n.is_f64() => "number",
        Value::Number(_) => "whole number",
        Value::String(word) if ["origins[].site", "reads"].contains(&at) => word,
        Value::String(s) if at == "seen" => return seen_form(s).unwrap_or_else(|| "text".into()),
        Value::String(s) if is_a_time(s) => "text of a time",
        Value::String(_) => "text",
        Value::Array(_) => "list",
        Value::Object(_) => "object",
    };
    kind.to_owned()
}

/// Whether `s` begins as `2026-11-01T12:00:35` does and goes on.
fn is_a_time(s: &str) -> bool {
    let form = b"0000-00-00T00:00:00";
    let same = |(b, f): (u8, &u8)| match f {
        b'0' => b.is_ascii_digit(),
        f => b == *f,
    };
    s.len() > form.len() && s.bytes().zip(form).all(same)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use sha2::{Digest, Sha256};

    use super::*;
    use crate::{ANNEXES, FakeIndustry};

    /// The copy is the file of the release that its record names.
    #[test]
    fn the_book_is_the_one_its_record_names() {
        let source = include_str!("inside-answers.source.json");
        let source: Value = serde_json::from_str(source).expect("the record reads");
        let sum = Sha256::digest(include_bytes!("inside-answers.json"));
        let sum: String = sum.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(source["sha256"], sum, "inside-answers.json is another file");
    }

    /// A line of the list goes when the book has what it says.
    #[test]
    fn the_book_still_lacks_what_the_list_names() {
        let all = CALLS.iter().chain([&HELD]).map(|(number, ..)| *number);
        let all: Vec<u8> = all.chain([RELAY]).collect();
        for (number, at, kind, _) in NOT_IN_THE_BOOK {
            let of = all.iter().filter(|n| *number == 0 || *n == number);
            for entry in of.flat_map(|n| entries(*n)) {
                let has = |of: &Value| {
                    let known = of[*at].as_str().map(kinds);
                    known.is_some_and(|k| k.iter().any(|k| is_of(kind, k)))
                };
                let events = entry["events"].as_object().into_iter().flatten();
                let events = events.map(|(_, event)| &event["data"]);
                let mut places = events.chain([&entry["headers"], &entry["fields"]]);
                assert!(!places.any(has), "the book has {at} of {number}: {kind}");
            }
        }
    }

    /// The path of each field of `value`, as the book writes it.
    fn paths(at: &str, value: &Value, has: &Value, out: &mut BTreeSet<String>) {
        out.insert(if at.is_empty() { "(all)" } else { at }.to_owned());
        for one in value.as_array().into_iter().flatten() {
            paths(&format!("{at}[]"), one, has, out);
        }
        for (key, one) in value.as_object().into_iter().flatten() {
            let path = |key: &str| match at {
                "" => key.to_owned(),
                at => format!("{at}.{key}"),
            };
            let any = path("*");
            let path = if has[&any].is_string() {
                any
            } else {
                path(key)
            };
            paths(&path, one, has, out);
        }
    }

    /// What `answer` has too much, or too little, to be a whole entry of `number`.
    fn short_of_an_entry(number: u8, answer: &Answer) -> Result<(), String> {
        judged(number, answer)?;
        if answer.body.is_empty() {
            return Ok(());
        }
        let body: Value = serde_json::from_slice(&answer.body).expect("JSON");
        let like: Vec<&Value> = entries(number)
            .filter(|e| e["status"] == u64::from(answer.status))
            .collect();
        in_one_of(&like, |entry| {
            let has = &entry["fields"];
            let mut there = BTreeSet::new();
            paths("", &body, has, &mut there);
            let all = has.as_object().expect("the fields").iter();
            let always = all.filter(|(_, k)| !k.as_str().unwrap_or("").ends_with(", sometimes"));
            let out = always.filter(|(at, _)| !there.contains(*at));
            let mut wrong = fields(number, &[&body], has);
            wrong.extend(out.map(|(at, _)| format!("it leaves out {at}")));
            wrong
        })
    }

    /// What the shared helpers record is industry's whole answer. A test that signs
    /// somebody in has it of [`Answer::signed_in`], as `record_people` does.
    #[tokio::test]
    async fn what_the_shared_helpers_record_is_whole() {
        let fake = FakeIndustry::start().await.expect("the fake binds");
        fake.record_presses("acme", 7);
        fake.record_people("acme");
        fake.record_annexes("acme");
        let answers = fake.state.answers.lock().expect("the answers");
        let mut held = BTreeSet::new();
        for (call, answer) in &answers.exact {
            let (method, path) = call.split_once(' ').expect("a call");
            let number = call_of(method, path).expect("a call of the book");
            let short = short_of_an_entry(number, answer);
            assert_eq!(short, Ok(()), "{call}");
            held.insert(number);
        }
        let all = [18, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30];
        assert_eq!(held, BTreeSet::from(all));
        assert_eq!(answers.prefixes.len(), 1 + 5 * ANNEXES.len());
    }
}
