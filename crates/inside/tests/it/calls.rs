//! The list of all calls, [`CALLS`], held against the client's own functions:
//! each is asked once here, and what left the client has to be in the list.

use std::collections::BTreeSet;
use std::path::Path;
use std::pin::Pin;

use bytes::Bytes;
use hyper::Method;
use tehas_interface_fake_industry::{FakeIndustry, Seen, people as made_up};
use tehas_interface_inside::{
    Ask, CALLS, Call, Endpoint, Inside, PersonHandle, PublicRequest, Relay, Start,
};
use tehas_interface_model::people::Secret;

use crate::caller;

pub(crate) type Asked<'a> = Pin<Box<dyn Future<Output = ()> + Send + 'a>>;

/// Every function of the client that makes a call: its name, the number of the
/// call, and the call made. One that goes with a few methods has a row for each.
pub(crate) fn functions<'a>(
    inside: &'a Inside,
    call: &'a Call,
) -> Vec<(&'static str, u8, Asked<'a>)> {
    macro_rules! row {
        ($number:literal, $name:ident($($with:expr),*)) => {
            (
                stringify!($name),
                $number,
                Box::pin(async move {
                    let _ = inside.$name($($with),*).await;
                }) as Asked<'a>,
            )
        };
    }
    let body = || Bytes::from_static(b"{}");
    vec![
        row!(1, hello(call)),
        row!(2, status(call)),
        row!(3, usage(call)),
        row!(4, live(Some("acme"), None, call)),
        row!(5, known(call)),
        row!(6, activity(call)),
        row!(8, line(call)),
        row!(9, factories(call)),
        row!(10, milestones("acme", call)),
        row!(11, releases("acme", call)),
        row!(12, ticket("acme", 7, call)),
        row!(13, ticket_events("acme", 7, None, call)),
        row!(14, lines("acme", Some(3), call)),
        row!(15, events("acme", None, None, call)),
        row!(16, queue("acme", call)),
        row!(17, waits("acme", call)),
        row!(18, press_milestone("acme", body(), call)),
        row!(20, act_on_ticket("acme", 7, body(), call)),
        row!(21, say("acme", body(), call)),
        row!(22, press_wait("acme", body(), call)),
        row!(23, move_queue("acme", body(), call)),
        row!(24, take_control("acme", call)),
        row!(
            25,
            sign_in_link(
                "forge.example.org",
                "https://a.example.org",
                &Secret::new("s"),
                call
            )
        ),
        row!(
            26,
            exchange("https://a.example.org", &Secret::new("c"), call)
        ),
        row!(27, reads("acme", call)),
        row!(27, reads_said("acme", call)),
        row!(28, sign_out(call)),
        row!(
            29,
            frame_code("https://b.example.org", &Secret::new("c"), call)
        ),
        row!(30, annexes(call)),
        row!(30, annexes_at_once(call)),
        row!(
            32,
            public(PublicRequest::new(
                Method::PUT,
                "chat.example.org",
                "/host/message/7"
            ))
        ),
        row!(33, relay(relayed(Ask::Read), call)),
        row!(33, relay(relayed(Ask::Stream), call)),
        row!(33, relay(relayed(write(Method::POST)), call)),
        row!(33, relay(relayed(write(Method::PUT)), call)),
        row!(33, relay(relayed(write(Method::PATCH)), call)),
        row!(33, relay(relayed(write(Method::DELETE)), call)),
        row!(34, held("acme", call)),
    ]
}

fn write(method: Method) -> Ask {
    Ask::Write { method, body: None }
}

pub(crate) fn relayed(ask: Ask) -> Relay<'static> {
    Relay {
        annex: "green",
        path: "line/7",
        query: None,
        factory: None,
        framed: None,
        ask,
    }
}

/// Whether `seen` is a call of `line`.
fn is_of(line: &Endpoint, seen: &Seen) -> bool {
    let (mut pattern, mut path) = (line.path.split('/'), seen.path.split('/'));
    let same_path = loop {
        match (pattern.next(), path.next()) {
            (None, None) => break true,
            (Some("{*rest}"), Some(_)) => break true,
            (Some("{f}"), Some("acme"))
            | (Some("{n}"), Some("7"))
            | (Some("{annex}"), Some("green")) => {}
            (Some(a), Some(b)) if a == b => {}
            _ => break false,
        }
    };
    same_path && ["ANY", &seen.method].contains(&line.method)
}

/// A call that is not in the list, one with another number there, and a line
/// that no function asks: each is a failure.
#[tokio::test]
async fn the_list_and_the_functions_agree() {
    let call = Call::none()
        .person(PersonHandle::new(made_up::HANDLE))
        .window("w-1");
    let mut asked = BTreeSet::new();
    let fake = FakeIndustry::start().await.expect("the fake binds");
    let inside = caller(&fake);
    for (name, number, function) in functions(&inside, &call) {
        let before = fake.requests().len();
        function.await;
        let seen = fake.requests().split_off(before);
        assert_eq!(seen.len(), 1, "{name}: {seen:?}");
        let lines: Vec<_> = (0..CALLS.len())
            .filter(|&n| is_of(&CALLS[n], &seen[0]))
            .collect();
        let numbers: Vec<_> = lines.iter().map(|&n| CALLS[n].number).collect();
        let (method, path) = (&seen[0].method, &seen[0].path);
        assert_eq!(numbers, [number], "{name} asks {method} {path}");
        asked.extend(lines);
    }
    let unasked: Vec<_> = (0..CALLS.len()).filter(|n| !asked.contains(n)).collect();
    let unasked: Vec<_> = unasked.into_iter().map(|n| CALLS[n]).collect();
    assert!(unasked.is_empty(), "no function asks {unasked:?}");
    assert!(CALLS.is_sorted_by_key(|line| line.number));
}

/// [`functions`] has every public function of the client there is, by the
/// client's own source.
#[tokio::test]
async fn no_function_is_left_out() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut written = BTreeSet::new();
    for file in std::fs::read_dir(source).expect("the source") {
        let text = std::fs::read_to_string(file.expect("a file").path()).expect("its text");
        let mut inside = false;
        for line in text.lines() {
            match line {
                "impl Inside {" => inside = true,
                "}" => inside = false,
                _ => {}
            }
            let public = line.strip_prefix("    pub ").filter(|_| inside);
            let Some((_, rest)) = public.and_then(|l| l.split_once("fn ")) else {
                continue;
            };
            let name = rest.split(['(', '<']).next().unwrap_or_default();
            written.insert(name.to_owned());
        }
    }
    // The two that make no call.
    for name in ["new", "path"] {
        assert!(written.remove(name), "{name} is gone");
    }
    let fake = FakeIndustry::start().await.expect("the fake binds");
    let (inside, call) = (caller(&fake), Call::none());
    let here: BTreeSet<_> = functions(&inside, &call)
        .iter()
        .map(|(name, _, _)| (*name).to_owned())
        .collect();
    assert_eq!(here, written);
}

/// The words that the calls put in their queries, each with its call's number, by
/// what leaves the client.
async fn asked_words() -> BTreeSet<(u8, String)> {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    let (inside, call) = (caller(&fake), Call::none());
    let mut words = BTreeSet::new();
    let mut asked = functions(&inside, &call);
    for start in [Start::After(3), Start::Tail(3)] {
        let events = inside.events("acme", Some(start), None, &call);
        let events = Box::pin(async move { drop(events.await) });
        asked.push(("events", 15, events));
    }
    for (_, number, function) in asked {
        function.await;
        let seen = fake.requests().pop().expect("the call was seen");
        let query = seen.query.unwrap_or_default();
        let pairs = query.split('&').filter_map(|pair| pair.split_once('='));
        words.extend(pairs.map(|(word, _)| (number, word.to_owned())));
    }
    words
}

/// The design's table (2.4) has the calls of the list and no other, with the words
/// of their queries. 32 is by hand here: the client passes on whatever path it is
/// given, and that the program gives it `/host/` alone is held by
/// `a_factory_s_own_site_is_the_host_bridge_alone` of the program's tests.
#[tokio::test]
async fn the_design_s_table_has_the_calls_of_the_list() {
    let plan = include_str!("../../../../docs/plans/2026-12-15-interface-program.md");
    let from = plan.find("### 2.4 ").expect("the calls");
    let to = plan.find("### 2.5 ").expect("what comes after");
    let mut told = BTreeSet::new();
    let mut words = BTreeSet::new();
    let mut unused = Vec::new();
    for row in plan[from..to].lines() {
        let cells: Vec<&str> = row.split(" | ").collect();
        let Some(number) = cells[0].strip_prefix("| ").and_then(|n| n.parse().ok()) else {
            continue;
        };
        let Some(call) = cells[1].split('`').nth(1) else {
            unused.push(number);
            continue;
        };
        for text in cells[1].split('`').skip(1).step_by(2) {
            let word = text.split_once('?').and_then(|(_, q)| q.strip_suffix('='));
            words.extend(word.map(|word| (number, word.to_owned())));
        }
        let (methods, path) = call.rsplit_once(' ').expect("a method and a path");
        let path = path.split('?').next().expect("a path");
        for method in methods.split(", ") {
            told.insert((number, method.to_owned(), format!("/v1/{path}")));
        }
    }
    let listed = CALLS.iter().map(|c| {
        let path = c.path.replace("{*rest}", "{path}");
        match c.number {
            32 => (32, "GET".to_owned(), "/v1/public/host/...".to_owned()),
            number => (number, c.method.to_owned(), path),
        }
    });
    assert_eq!(told, listed.collect::<BTreeSet<(u8, String, String)>>());
    assert_eq!(unused, [7u8, 19, 31]);
    assert_eq!(words, asked_words().await);
}

/// The made-up industry holds what a test records by the number of its call: it
/// knows each one but the public routes, which no book of answers has.
#[test]
fn the_made_up_industry_knows_each_call() {
    for line in CALLS.iter().filter(|line| line.number != 32) {
        let path = line.path.replace("{*rest}", "x/y");
        let part = |part: &str| if part.starts_with('{') { "7" } else { part }.to_owned();
        let path: Vec<String> = path.split('/').map(part).collect();
        let number = tehas_interface_fake_industry::call_of(line.method, &path.join("/"));
        assert_eq!(number, Some(line.number), "{line:?}");
    }
}
