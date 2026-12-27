//! The pages say how old the numbers are and what failed since
//! (tehas-app/tehas-interface#151), from what the calls 3 and 6 say beside
//! their numbers. What is expected of each state is the pages crate's drawing
//! of what industry's own page has in that state, its board's `KeptUsage` and
//! `activity::Kept`.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use serde_json::{Value, json};
use tehas_interface_fake_industry::{Answer, Frame};
use tehas_interface_model::TicketLinks;
use tehas_interface_model::activity::{Act, Kept};
use tehas_interface_model::usage::{Book, LIVE_SECONDS, LiveLine, Usage};
use tehas_interface_pages::usage::Panel;
use tehas_interface_pages::{activity_panel, usage};
use tokio::io::AsyncReadExt;
use tokio::net::TcpStream;

use super::through_industry::{LANDING, Run, handle, open_stream};

const NOW: i64 = 1_800_000_000;
const FACTORY: &str = "acme-web";
const OTHER: &str = "acme-api";
/// What the page says when nobody is to blame but industry.
const INDUSTRY: &str = "industry is not answering";

fn numbers() -> Value {
    let text = include_str!("../../../pages/tests/fixtures/usage.json");
    serde_json::from_str(text).unwrap()
}

fn read() -> Usage {
    serde_json::from_value(numbers()).unwrap()
}

/// A line of the gate's `live --json` with `tokens` in each second of each
/// factory.
pub(super) fn line(tokens: u64) -> Value {
    let row = |factory: &str| {
        json!({"factory": factory, "person": "-", "pool": "main", "model": "m",
            "tokens": vec![tokens; LIVE_SECONDS]})
    };
    json!({
        "at": "2026-11-01T12:00:08Z",
        "live_at": "2026-11-01T12:00:08Z",
        "in_flight": [{"factory": FACTORY, "person": "-", "pool": "main",
            "model": "m", "requests": 7}],
        "seconds": {"end": "2026-11-01T12:00:07Z", "rows": [row(FACTORY), row(OTHER)]},
    })
}

fn live(v: &Value) -> LiveLine {
    serde_json::from_value(v.clone()).unwrap()
}

/// The program over an industry that has read everything, and the cookie of
/// a person.
async fn seated() -> (Run, String) {
    let run = Run::with(&[FACTORY]).await;
    let known = json!({"factories": [FACTORY, OTHER],
        "repos": {FACTORY: "example/acme-web"}, "endpoints": []});
    let fake = run.fake();
    fake.record("GET", "/v1/known", Answer::json(&known));
    fake.record("GET", "/v1/usage", Answer::json(&numbers()));
    fake.record("GET", "/v1/activity", Answer::json(&json!([])));
    fake.record_people(FACTORY);
    run.signs_in("person-1", &handle('a'));
    let cookie = run.sign_in(LANDING).await;
    (run, cookie)
}

/// The four drawings of the token use: the landing page and its file, and the
/// factory's.
struct Drawn {
    landing: String,
    file: Value,
    factory: String,
    factory_file: Value,
}

async fn drawn(run: &Run, cookie: &str) -> Drawn {
    let get = async |path: String| {
        let got = run.get(LANDING, &path, Some(cookie)).await;
        assert_eq!(got.status, 200, "{path}: {}", got.body);
        got.body
    };
    let one = format!("/factory/{FACTORY}");
    let json = |body: String| serde_json::from_str(&body).unwrap();
    Drawn {
        landing: get("/".to_owned()).await,
        file: json(get("/usage.json".to_owned()).await),
        factory: get(one.clone()).await,
        factory_file: json(get(format!("{one}/usage.json")).await),
    }
}

/// The colours of a board that keeps none yet and reads [`numbers`].
fn own_colours() -> Book {
    let mut book = Book::default();
    usage::keep_colours(&mut book, &read());
    book
}

/// What industry's board has of the token use.
enum Has {
    Unread,
    Unavailable,
    Read {
        age: i64,
        failed: bool,
        live: Option<LiveLine>,
    },
}

impl Has {
    /// Its panel, of the whole industry or of [`FACTORY`] alone, by `then`.
    fn panel<T>(&self, one: bool, then: impl Fn(&Panel<'_>) -> T) -> T {
        self.panel_in(&own_colours(), one, then)
    }

    /// The same where `book` holds the colours.
    fn panel_in<T>(&self, book: &Book, one: bool, then: impl Fn(&Panel<'_>) -> T) -> T {
        let (age, failed, live) = match self {
            Has::Unread => return then(&Panel::Unread),
            Has::Unavailable => return then(&Panel::Unavailable),
            Has::Read { age, failed, live } => (*age, *failed, live.clone()),
        };
        let mut book = book.clone();
        let (mut usage, mut live) = (read(), live);
        if one {
            usage = usage.narrow(FACTORY);
            live = live.map(|l| usage::live_of(&l, FACTORY));
            usage::keep_colours(&mut book, &usage);
        }
        then(&Panel::Read {
            usage: &usage,
            book: &book,
            age,
            failed,
            live: live.as_ref(),
        })
    }

    fn hold(&self, name: &str, drawn: &Drawn) {
        self.hold_in(&own_colours(), name, drawn);
    }

    fn hold_in(&self, book: &Book, name: &str, drawn: &Drawn) {
        let whole = self.panel_in(book, false, usage::section);
        assert!(drawn.landing.contains(&whole), "{name}: {}", drawn.landing);
        assert_eq!(
            drawn.file["panel"],
            self.panel_in(book, false, usage::body),
            "{name}"
        );
        let one = self.panel_in(book, true, usage::section);
        assert!(drawn.factory.contains(&one), "{name}: {}", drawn.factory);
        let one = self.panel_in(book, true, usage::body);
        assert_eq!(drawn.factory_file["panel"], one, "{name}");
        let age = match self {
            Has::Read { age, .. } if *age >= 0 => json!(age),
            _ => Value::Null,
        };
        assert_eq!(drawn.file["age_seconds"], age, "{name}");
    }
}

#[tokio::test]
async fn the_token_use_is_drawn_as_industry_draws_it_in_each_state() {
    let (run, cookie) = seated().await;
    let good = |age: &'static str| Answer::json(&numbers()).header("age", age);
    let has = |age, failed| Has::Read {
        age,
        failed,
        live: None,
    };
    let old = Answer::problem(503, "unavailable", "The token use has not been read yet.").odd();
    for (name, answer, want, words) in [
        ("just read", good("20"), has(20, false), "Read 20 s ago."),
        (
            "the gate is down since",
            good("600").failed_since("no-answer", NOW - 5),
            has(600, true),
            "Token use is not available. The last numbers, read 10 min ago.",
        ),
        (
            "one try failed",
            good("50").failed_since("a-later-word", NOW - 5),
            has(50, true),
            "Read 50 s ago.",
        ),
        (
            "not read yet",
            Answer::not_read_yet(),
            Has::Unread,
            "Token use has not been read yet.",
        ),
        (
            "asked, no answer",
            Answer::not_read_yet().failed_since("no-answer", NOW - 5),
            Has::Unavailable,
            "The gate gave no usable",
        ),
        (
            "an older industry, read",
            Answer::json(&numbers()).says_no_age(),
            has(usage::UNKNOWN_AGE, false),
            "Times are UTC.</span>",
        ),
        (
            "an age that is none",
            good("-3").odd(),
            has(usage::UNKNOWN_AGE, false),
            "Times are UTC.</span>",
        ),
        (
            "failed since, with no age",
            Answer::json(&numbers())
                .says_no_age()
                .failed_since("no-answer", NOW - 5),
            has(usage::UNKNOWN_AGE, true),
            "Token use is not available. How old the last numbers are is not known.",
        ),
        (
            "failed since, with an age too large",
            good("9223372036854775808").failed_since("no-answer", NOW - 5),
            has(usage::UNKNOWN_AGE, true),
            "Token use is not available. How old the last numbers are is not known.",
        ),
        (
            "an older industry, not read",
            old,
            Has::Unavailable,
            "The gate gave no usable",
        ),
    ] {
        run.fake().record("GET", "/v1/usage", answer);
        let drawn = drawn(&run, &cookie).await;
        assert!(drawn.landing.contains(words), "{name}: {}", drawn.landing);
        want.hold(name, &drawn);
    }
    run.stop().await;
}

#[tokio::test]
async fn the_activity_is_drawn_as_industry_draws_it_in_each_state() {
    let (run, cookie) = seated().await;
    let act = Act {
        seq: 1,
        at: NOW - 90,
        factory: FACTORY.to_owned(),
        issue: 9,
        verb: "start".to_owned(),
        detail: "It was next.".to_owned(),
    };
    let good = || Answer::json(&json!([act])).header("age", "20");
    let failed = |answer: Answer| answer.failed_since("locked", NOW - 5);
    let links = TicketLinks {
        landing: Some(format!("http://{LANDING}")),
        repos: BTreeMap::from([(FACTORY.to_owned(), "example/acme-web".to_owned())]),
    };
    let factories = BTreeSet::from([FACTORY, OTHER].map(str::to_owned));
    for (name, answer, read, why) in [
        ("just read", good(), true, None),
        ("failed since", failed(good()), true, Some("it is locked")),
        ("not read yet", Answer::not_read_yet(), false, None),
        (
            "never read",
            failed(Answer::not_read_yet()),
            false,
            Some("it is locked"),
        ),
        (
            "failed in a way of a later version",
            good().failed_since("a-later-word", NOW - 5),
            true,
            Some("the workshop's log says why"),
        ),
        (
            "an older industry, read",
            Answer::json(&json!([act])).says_no_age(),
            true,
            None,
        ),
    ] {
        run.fake().record("GET", "/v1/activity", answer);
        let page = run.get(LANDING, "/", Some(&cookie)).await.body;
        let kept = Kept {
            acts: read.then(|| vec![act.clone()]),
            failed: why.map(str::to_owned),
        };
        let want = activity_panel::section(&kept, &factories, &links, NOW);
        assert!(page.contains(&want), "{name}: {page}");
        assert!(!page.contains(INDUSTRY), "{name}: {page}");
    }
    // As before for an industry that says no more, and for none at all.
    for answer in [
        Answer::problem(503, "unavailable", "It has not been read yet.").odd(),
        Answer::problem(500, "internal", "No.").odd(),
    ] {
        run.fake().record("GET", "/v1/activity", answer);
        let page = run.get(LANDING, "/", Some(&cookie)).await.body;
        assert!(page.contains(INDUSTRY), "{page}");
    }
    run.stop().await;
}

/// The next event of an open stream, its data as JSON.
async fn second(s: &mut TcpStream, came: &mut String) -> Value {
    loop {
        if let Some((_, rest)) = came.split_once("data: ")
            && let Some((data, _)) = rest.split_once("\n\n")
        {
            let data = serde_json::from_str(data).expect("one chunk an event");
            let at = came.find(rest).unwrap() + rest.find("\n\n").unwrap() + 2;
            came.drain(..at);
            return data;
        }
        let mut some = [0u8; 65536];
        let n = s.read(&mut some).await.unwrap();
        assert!(n > 0, "the stream ended: {came}");
        came.push_str(std::str::from_utf8(&some[..n]).unwrap());
    }
}

/// With a gate that works the pages have the graph of each second and its
/// mean, from the first drawing on, and each new line of the gate moves it.
#[tokio::test]
async fn the_seconds_are_drawn_as_industry_draws_them() {
    let (run, cookie) = seated().await;
    let mut body = numbers();
    body["live_line"] = line(30);
    let usage_answer = Answer::json(&body).header("age", "20");
    run.fake().record("GET", "/v1/usage", usage_answer);
    let has = |tokens| Has::Read {
        age: 20,
        failed: false,
        live: Some(live(&line(tokens))),
    };
    let page = drawn(&run, &cookie).await;
    has(30).hold("the pages", &page);
    assert!(page.landing.contains("<b>60</b>"), "{}", page.landing);
    assert!(page.factory.contains("<b>30</b>"), "{}", page.factory);
    assert!(!page.landing.contains("No line"), "{}", page.landing);

    let said = Frame::Event {
        id: None,
        event: Some("second".to_owned()),
        data: line(12).to_string(),
    };
    let stream = Answer::sse(&[said]).left_open();
    run.fake().record("GET", "/v1/live", stream);
    for (path, one) in [
        ("/live".to_owned(), false),
        (format!("/factory/{FACTORY}/live"), true),
    ] {
        let mut s = open_stream(run.port, &path, Some(&cookie)).await;
        let mut came = String::new();
        for tokens in [30, 12] {
            let (flight, html) = has(tokens).panel(one, usage::live_parts).unwrap();
            let got = second(&mut s, &mut came).await;
            assert_eq!(got, json!({"flight": flight, "html": html}), "{path}");
        }
    }

    // A line that does not read takes only itself away.
    body["live_line"]["seconds"]["rows"][0]["tokens"] = json!([1, 2]);
    run.fake()
        .record("GET", "/v1/usage", Answer::json(&body).header("age", "20"));
    let without = Has::Read {
        age: 20,
        failed: false,
        live: None,
    };
    without.hold("a bad line", &drawn(&run, &cookie).await);
    run.stop().await;
}

/// The models have the colours that industry sends, from the first drawing after
/// a start of the program on, whichever page is asked for first.
#[tokio::test]
async fn the_colours_are_industry_s_whatever_is_drawn_first() {
    let mut body = numbers();
    body["live_line"] = line(30);
    // As after a model that is gone, and one that came before the bigger one.
    body["colours"] = json!({"large": 2, "m": 5});
    let mut book = Book::default();
    book[1] = Some("large".to_owned());
    book[4] = Some("m".to_owned());
    let has = Has::Read {
        age: 20,
        failed: false,
        live: Some(live(&line(30))),
    };
    let one = format!("/factory/{FACTORY}");
    let own = has.panel(false, usage::section);
    assert_ne!(has.panel_in(&book, false, usage::section), own);
    for first in ["/", &one, "/live", &format!("{one}/live")] {
        // Each is a start of its own.
        let (run, cookie) = seated().await;
        let answer = Answer::json(&body).header("age", "20");
        run.fake().record("GET", "/v1/usage", answer);
        let stream = Answer::sse(&[]).left_open();
        run.fake().record("GET", "/v1/live", stream);
        if first.ends_with("/live") {
            let mut s = open_stream(run.port, first, Some(&cookie)).await;
            let got = second(&mut s, &mut String::new()).await;
            let of_one = first != "/live";
            let (flight, html) = has.panel_in(&book, of_one, usage::live_parts).unwrap();
            assert_eq!(got, json!({"flight": flight, "html": html}), "{first}");
        } else {
            run.get(LANDING, first, Some(&cookie)).await;
        }
        has.hold_in(&book, first, &drawn(&run, &cookie).await);
        run.stop().await;
    }
}

/// A model that has a colour and is in no row of the numbers is named in no drawing.
#[tokio::test]
async fn a_colour_of_a_model_that_no_row_has_names_it_nowhere() {
    let mut body = numbers();
    body["live_line"] = line(30);
    body["colours"] = json!({"large": 2, "in-no-row": 3, "m": 5});
    let (run, cookie) = seated().await;
    run.fake()
        .record("GET", "/v1/usage", Answer::json(&body).header("age", "20"));
    let got = drawn(&run, &cookie).await;
    assert!(got.landing.contains("large"), "{}", got.landing);
    for text in [
        got.landing,
        got.file.to_string(),
        got.factory,
        got.factory_file.to_string(),
    ] {
        assert!(!text.contains("in-no-row"), "{text}");
    }
    run.stop().await;
}

/// An industry that sends no colours, or none that read, leaves them to the
/// program: it gives its own and keeps them when another model is the biggest.
/// A field that the program does not know changes nothing.
#[tokio::test]
async fn an_industry_that_sends_no_colours_leaves_them_to_the_program() {
    let has = Has::Read {
        age: 20,
        failed: false,
        live: None,
    };
    let mut other_way = numbers();
    for rows in ["last_5m", "hours", "days"] {
        for row in other_way[rows].as_array_mut().unwrap() {
            if row["model"] == "large" {
                row["input"] = json!(9_000_000);
            }
        }
    }
    let swapped: Usage = serde_json::from_value(other_way.clone()).unwrap();
    let mut anew = Book::default();
    usage::keep_colours(&mut anew, &swapped);
    assert_ne!(anew, own_colours());
    for (field, value) in [
        ("none", None),
        ("colours", Some(json!(null))),
        ("colours", Some(json!(["m"]))),
        ("a-later-field", Some(json!({"m": 5}))),
    ] {
        let (run, cookie) = seated().await;
        let answer = |mut body: Value| {
            let answer = |body: &Value| Answer::json(body).header("age", "20");
            let Some(value) = &value else {
                return answer(&body);
            };
            body[field] = value.clone();
            answer(&body).odd()
        };
        let name = format!("{field}: {value:?}");
        run.fake().record("GET", "/v1/usage", answer(numbers()));
        has.hold(&name, &drawn(&run, &cookie).await);
        run.fake()
            .record("GET", "/v1/usage", answer(other_way.clone()));
        let want = usage::section(&Panel::Read {
            usage: &swapped,
            book: &own_colours(),
            age: 20,
            failed: false,
            live: None,
        });
        let page = drawn(&run, &cookie).await.landing;
        assert!(page.contains(&want), "{name}: {page}");
        run.stop().await;
    }
}

/// The seconds come one by one whatever call 3 does beside them. Its numbers
/// are read again while they come, since the speed of a request is worked out
/// from them, and an answer that gives none keeps the last ones.
#[tokio::test]
async fn a_busy_stream_keeps_its_seconds_and_its_numbers() {
    // A speed for the model that the line has in flight.
    let mut faster = numbers();
    faster["last_5m"][0]["timed"] = json!(1);
    faster["last_5m"][0]["rate_sum"] = json!(50_000);
    let newer: Usage = serde_json::from_value(faster.clone()).unwrap();
    let block = |usage: &Usage| {
        let mut book = Book::default();
        usage::keep_colours(&mut book, usage);
        let (flight, html) = usage::live_parts(&Panel::Read {
            usage,
            book: &book,
            age: 0,
            failed: false,
            live: Some(&live(&line(12))),
        })
        .unwrap();
        json!({"flight": flight, "html": html})
    };
    let (old, new) = (block(&read()), block(&newer));
    assert_ne!(old, new);
    let said = Frame::Event {
        id: None,
        event: Some("second".to_owned()),
        data: line(12).to_string(),
    };
    for (name, answer, want) in [
        ("never answered", Answer::never(), &old),
        ("lost", Answer::problem(500, "internal", "No.").odd(), &old),
        ("none read", Answer::not_read_yet(), &old),
        ("newer", Answer::json(&faster), &new),
    ] {
        let (run, cookie) = seated().await;
        let stream = Answer::sse(std::slice::from_ref(&said)).again(Duration::from_secs(1));
        run.fake().record("GET", "/v1/live", stream);
        // The landing page gives the models their colours.
        run.get(LANDING, "/", Some(&cookie)).await;
        let mut open = open_stream(run.port, "/live", Some(&cookie)).await;
        let mut came = String::new();
        second(&mut open, &mut came).await;
        assert_eq!(second(&mut open, &mut came).await, old, "{name}");
        run.fake().record("GET", "/v1/usage", answer);
        tokio::time::pause();
        for at in 0..40 {
            // A little more than the gate's second, so that one comes each time.
            tokio::time::advance(Duration::from_millis(1100)).await;
            // The sockets' turn: the clock stands while a blocking task runs.
            let turn = || std::thread::sleep(Duration::from_millis(5));
            tokio::task::spawn_blocking(turn).await.unwrap();
            let mut some = [0u8; 65536];
            while let Ok(n) = open.try_read(&mut some) {
                assert!(n > 0, "{name}: the stream ended");
                came.push_str(std::str::from_utf8(&some[..n]).unwrap());
            }
            // One may be under way at each look, and no more.
            let seconds = came.matches("event: second").count();
            assert!(seconds + 2 >= at, "{name}: {seconds} in {at}");
        }
        tokio::time::resume();
        assert!(!came.contains(": keep"), "{name}");
        let last = came.rfind("event: second").unwrap();
        came.drain(..last);
        assert_eq!(&second(&mut open, &mut came).await, want, "{name}");
        // The program waits at its stop for a stream that is open.
        drop(open);
        run.stop().await;
    }
}

/// What stands in the odd answers below: a value of a record, as it were.
const MARK: &str = "made-up-secret-value";
/// Set for the run of [`no_text_of_an_error_reaches_a_page_or_the_log`] whose
/// log the other one reads.
const INNER: &str = "TEHAS_TEST_LOG_IS_READ";

/// Each call behind a page answers what it never should, or nobody stands at
/// the socket: no page, file, stream or log line has a word of the answer or
/// the socket's path. The log is standard error, so the test runs itself once
/// more and reads it.
#[tokio::test]
async fn no_text_of_an_error_reaches_a_page_or_the_log() {
    if std::env::var_os(INNER).is_some() {
        return each_call_gone_wrong().await;
    }
    let name = "how_old::no_text_of_an_error_reaches_a_page_or_the_log";
    let run = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture"])
        .env(INNER, "1")
        .output();
    let out = run.unwrap();
    let log = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{log}");
    // It is the log: the start and the annexes that were not read are in it.
    assert!(log.contains("the annexes were not read"), "{log}");
    hold_clean("the log", &log);
}

fn hold_clean(name: &str, text: &str) {
    for word in [MARK, "tehas-fake-industry", ".sock"] {
        assert!(!text.contains(word), "{name}: {word} in {text}");
    }
}

/// Every page, file and stream of the landing site, for a person.
async fn all_pages(run: &Run, cookie: &str, name: &str) -> String {
    let one = format!("/factory/{FACTORY}");
    let mut all = String::new();
    for path in [
        "/",
        "/usage.json",
        "/live",
        "/room",
        "/v/obeya/board",
        &one,
        &format!("{one}/usage.json"),
        &format!("{one}/live"),
    ] {
        let got = run.get(LANDING, path, Some(cookie)).await;
        let said = format!("{:?} {}", got.headers, got.body);
        hold_clean(&format!("{name}: {path}"), &said);
        all.push_str(&got.body);
    }
    all
}

async fn each_call_gone_wrong() {
    let reads = format!("/v1/people/reads/{FACTORY}");
    let calls = [
        "/v1/status",
        "/v1/known",
        "/v1/usage",
        "/v1/activity",
        "/v1/line",
        "/v1/annexes",
        "/v1/live",
        &reads,
    ];
    let mut late = numbers();
    late["at"] = json!(MARK);
    let said = |data: String| {
        Answer::sse(&[Frame::Event {
            id: None,
            event: Some("second".to_owned()),
            data,
        }])
    };
    let odd = [
        ("a string", Answer::json(&json!(MARK))),
        (
            "a list",
            Answer::json(&json!([{ "seq": MARK, "at": MARK }])),
        ),
        ("no JSON", Answer::bytes(200, "application/json", MARK)),
        ("a time that is none", Answer::json(&late)),
        ("a refusal", Answer::problem(404, MARK, MARK)),
        ("not there", Answer::problem(503, MARK, MARK)),
        ("broken", Answer::bytes(500, "text/plain", MARK)),
        (
            "broken off",
            Answer::bytes(200, "application/json", MARK).broken_off(),
        ),
        ("a line that does not read", said(MARK.to_owned())),
        (
            "a failure of no known kind",
            Answer::not_read_yet().failed_since(MARK, 7),
        ),
    ];
    for path in calls {
        let (run, cookie) = seated().await;
        run.fake()
            .record("GET", "/v1/live", said(line(12).to_string()));
        for (name, answer) in &odd {
            run.fake().record("GET", path, answer.clone().odd());
            let all = all_pages(&run, &cookie, &format!("{path}, {name}")).await;
            if path == "/v1/activity" && *name == "a string" {
                let says = "did not read: industry&#39;s answer does not read<";
                assert!(all.contains(says), "{all}");
            }
        }
        run.stop().await;
    }
    let (mut run, cookie) = seated().await;
    run.fake.take().unwrap().stop();
    let all = all_pages(&run, &cookie, "no socket").await;
    assert!(all.contains(&format!("did not read: {INDUSTRY}<")), "{all}");
    run.stop().await;
}
