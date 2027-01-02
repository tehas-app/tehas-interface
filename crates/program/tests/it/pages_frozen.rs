//! The frozen pages, asked of the running program: each page it puts together is the
//! drawing that the pages' own test holds under the same name, in
//! `crates/pages/tests/fixtures/pages-frozen.json`, and what the program adds to it is
//! as in `tests/fixtures/answers-frozen.json`: the status, the headers, the mark of the
//! rights in the bar, and the data beside a panel. To write the second file again:
//! `UPDATE_FROZEN=1 cargo test -p tehas-interface-program --test it pages_frozen::`. The
//! first is the pages' to write.
//!
//! The made-up industry has what the pages' test draws from
//! (`crates/pages/tests/recorded/frozen.rs`), and the program's clock stands at
//! [`NOW`]. The few words of a drawing that are others here are in [`words`].

use std::sync::atomic::Ordering;
use std::time::Duration;

use serde_json::{Map, Value, json};
use tehas_interface_fake_industry::{Answer, people};
use tehas_interface_model::status::View;
use tehas_interface_model::usage::{Book, Usage};
use tehas_interface_pages::usage::keep_colours;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::frozen::{
    API, NOW, Numbers, WEB, acts, all_known, apart, full_status, full_usage, hold, lines,
    live_lines, numbers_in_turn, read,
};
use super::line::line_rows;
use super::sessions::Got;
use super::through_industry::{Run, handle};
use super::{ADAPTER, hello, unmarked};

const PAGES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../pages/tests/fixtures/pages-frozen.json"
);
const ANSWERS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/answers-frozen.json"
);

const LANDING: &str = "industry.example.org";
const CHAT: &str = "chat.example.org";

/// The `hello` of an industry of both factories, one of them with milestones, at the
/// addresses the drawings name.
fn hello_at(port: u16) -> Value {
    let mut hello = hello(&format!("127.0.0.1:{port}"));
    let site = |host: &str, site: &str| json!({"host": host, "origin": format!("https://{host}"), "site": site});
    let mut dashboard = site("acme-web.example.org", "factory");
    dashboard["factory"] = json!(WEB);
    hello["origins"] = json!([site(LANDING, "landing"), site(CHAT, "chat"), dashboard]);
    hello["factories"] = json!([API, WEB]);
    hello["milestones"] = json!([WEB]);
    hello
}

/// The words of a drawing that are others here: the version, the code host's label where
/// a page names it, and the scheme of the landing site. The program takes no site of
/// `example.org` over http.
fn words() -> [(String, String); 5] {
    let version = hello("")["industry"].as_str().map(str::to_owned);
    let version = version.expect("a version");
    let foot = |v: &str| format!("tehas industry v{v}</footer>");
    let button = |host: &str| format!("Sign in with {host}</a>");
    let body = |host: &str| format!("<body data-adapter=\"{host}\"");
    let reading = |host: &str| format!("<div class=\"pad\">Reading {host}.</div>");
    let site = |scheme: &str| format!("{scheme}://{LANDING}/");
    [
        (foot("{version}"), foot(&version)),
        (button("GitHub"), button(ADAPTER)),
        (body("GitHub"), body(ADAPTER)),
        (reading("GitHub"), reading(ADAPTER)),
        (site("http"), site("https")),
    ]
}

/// Industry's answer to the token use: `numbers`, with the colours that `book` holds
/// after them and the last live `line`.
fn usage(numbers: &Numbers, book: &mut Book, line: Option<&Value>) -> Answer {
    let read: Usage = serde_json::from_value(numbers.answer.clone()).expect("the numbers");
    keep_colours(book, &read);
    let held = book.iter().zip(1..);
    let held = held.filter_map(|(model, n)| Some((model.clone()?, json!(n))));
    let mut body = numbers.answer.clone();
    body["colours"] = Value::Object(held.collect());
    if let Some(line) = line {
        body["live_line"] = line.clone();
    }
    let answer = Answer::json(&body).header("age", (NOW - numbers.at).to_string());
    // The fake knows the line only with both of its parts, and one may be null.
    let answer = if line.is_some() { answer.odd() } else { answer };
    if numbers.failed {
        return answer.failed_since("no-answer", NOW - 20);
    }
    answer
}

/// The numbers of [`full_usage`], read at `at`.
fn full(at: i64) -> Numbers {
    Numbers {
        name: None,
        answer: full_usage(),
        at,
        failed: false,
    }
}

/// What the program answered, held to the drawings on the way.
struct Asked {
    pages: Map<String, Value>,
    /// What a drawing says, and what this run says in its place.
    words: [(String, String); 5],
    answers: Map<String, Value>,
    apart: Vec<String>,
}

impl Asked {
    /// `html` is the drawing `name`, in the words of this run.
    fn is_drawn(&mut self, name: &str, html: &str) {
        let was = self.pages.get(name).and_then(Value::as_array);
        let was = was.unwrap_or_else(|| panic!("no drawing is called {name}"));
        let was: Vec<&str> = was.iter().filter_map(Value::as_str).collect();
        let mut was = was.join("\n");
        for (theirs, ours) in &self.words {
            was = was.replace(theirs, ours);
        }
        if html != was {
            let apart = apart(&lines(&was), &lines(html));
            self.apart.push(format!("{name}: {apart}"));
        }
    }

    fn keep(&mut self, name: &str, record: Value) {
        let was = self.answers.insert(name.to_owned(), record);
        assert!(was.is_none(), "two cases are called {name}");
    }

    /// `got` is the page `name`, and the rest of the answer is kept.
    fn page(&mut self, name: &str, got: &Got) {
        // The sign-in in a page's place has neither mark.
        let marked = got.body.contains(" data-run=\"");
        let html = if marked {
            unmarked(&got.body)
        } else {
            got.body.clone()
        };
        self.is_drawn(name, &html);
        let seen = got.body.split_once(" data-seen=\"");
        let seen = seen.and_then(|(_, rest)| rest.split_once('"'));
        let seen = seen.map(|(mark, _)| mark);
        self.keep(
            name,
            json!({"status": got.status, "headers": headers(got), "marked": marked, "seen": seen}),
        );
    }

    /// `got` is JSON with the panel `name` in it, and the rest of the answer is kept.
    fn panel(&mut self, name: &str, got: &Got) {
        let mut data: Value = serde_json::from_str(&got.body).expect("JSON");
        let panel = data.as_object_mut().and_then(|data| data.remove("panel"));
        self.is_drawn(name, panel.expect("a panel").as_str().expect("its text"));
        self.keep(
            name,
            json!({"status": got.status, "headers": headers(got), "data": data}),
        );
    }

    /// The first second of the live stream at `path` is the two drawings `name`.
    async fn second(&mut self, run: &Run, cookie: &str, path: &str, name: &str) {
        let mut stream = TcpStream::connect(("127.0.0.1", run.port)).await.unwrap();
        let ask = format!("GET {path} HTTP/1.1\r\nHost: {LANDING}\r\nCookie: {cookie}\r\n\r\n");
        stream.write_all(ask.as_bytes()).await.unwrap();
        let mut bytes = Vec::new();
        while !bytes.windows(2).any(|two| two == b"\n\n") {
            let next = tokio::time::timeout(Duration::from_secs(20), stream.read_buf(&mut bytes));
            let n = next.await.expect("it says nothing").expect("the stream");
            assert!(n > 0, "it ended: {}", String::from_utf8_lossy(&bytes));
        }
        let text = String::from_utf8(bytes).expect("text");
        let (_, data) = text.split_once("event: second\ndata: ").expect("a second");
        let data = data.split_once("\n\n").expect("its end").0;
        let blocks: Value = serde_json::from_str(data).expect("JSON");
        assert_eq!(blocks.as_object().map(Map::len), Some(2), "{blocks}");
        for block in ["flight", "html"] {
            let html = blocks[block].as_str().expect("a block");
            self.is_drawn(&format!("{path} {block}, {name}"), html);
        }
    }
}

/// The headers of `got`, less those of the wire. An entity tag is there or not.
fn headers(got: &Got) -> Map<String, Value> {
    let wire = ["date", "content-length", "connection", "transfer-encoding"];
    let kept = got.headers.iter().filter(|(n, _)| !wire.contains(&&**n));
    let kept = kept.map(|(name, value)| match name.as_str() {
        "etag" => (name.clone(), json!("<set>")),
        _ => (name.clone(), json!(value)),
    });
    kept.collect()
}

#[tokio::test]
async fn every_page_the_program_puts_together_is_as_frozen() {
    let known = Answer::json(&json!(all_known()));
    let run = Run::told(hello_at, known).await;
    run.clock.store(NOW, Ordering::SeqCst);
    let fake = run.fake();
    let status: View = serde_json::from_value(full_status()).expect("a status");
    fake.record("GET", "/v1/status", Answer::json(&full_status()));
    let rows = Answer::json(&json!(line_rows(&status, NOW)));
    fake.record("GET", "/v1/line", rows);
    fake.record("GET", "/v1/activity", Answer::json(&json!(acts())));
    fake.record("GET", "/v1/annexes", Answer::json(&json!({"annexes": []})));
    let quiet = Answer::bytes(200, "text/event-stream", ": hello\n\n").left_open();
    fake.record("GET", "/v1/live", quiet);
    let has = |answer: Answer| fake.record("GET", "/v1/usage", answer);
    has(usage(&full(NOW - 20), &mut Book::default(), None));
    let jules = Answer::signed_in("jules", &handle('a'), "1", people::ENDS_AT);
    fake.record("POST", "/v1/people/exchange", jules);
    let landing = run.sign_in(LANDING).await;
    let chat = run.sign_in(CHAT).await;

    let mut asked = Asked {
        pages: read(PAGES),
        words: words(),
        answers: Map::new(),
        apart: Vec::new(),
    };
    // Who is not signed in is asked to, and hears of no factory.
    for path in ["/", "/factory/acme-web?a=%3Cb%3E&c=1", "/signin"] {
        let got = run.get(LANDING, path, None).await;
        asked.page(&format!("signed out, {path}"), &got);
    }
    for factory in [WEB, API] {
        let yes = Answer::json(&json!({"reads": "yes"}));
        fake.record("GET", &format!("/v1/people/reads/{factory}"), yes);
    }
    for (name, host, path) in [
        ("landing, everything read", LANDING, "/"),
        ("factory, with its history", LANDING, "/factory/acme-web"),
        ("factory, without history", LANDING, "/factory/acme-api"),
        ("milestones", LANDING, "/factory/acme-web/milestones"),
        ("releases, framed", LANDING, "/factory/acme-web/releases"),
        (
            "releases, with the menu",
            LANDING,
            "/factory/acme-web/releases?menu",
        ),
        ("sign-in's own page", LANDING, "/signin"),
        ("room", LANDING, "/room"),
        ("ticket in the shell", LANDING, "/f/acme-web/t/42"),
        ("chat", CHAT, "/"),
        ("ticket on the chat's site", CHAT, "/acme-web/ticket/42"),
    ] {
        let cookie = if host == CHAT { &chat } else { &landing };
        asked.page(name, &run.get(host, path, Some(cookie)).await);
    }

    // The panels that a page swaps in, in each state of the numbers.
    let person = Some(landing.as_str());
    let got = run.get(LANDING, "/usage.json", person).await;
    asked.panel("/usage.json panel, everything read", &got);
    let path = "/factory/acme-web/usage.json";
    let got = run.get(LANDING, path, person).await;
    asked.panel(&format!("{path} panel, with its history"), &got);
    has(Answer::not_read_yet());
    let got = run.get(LANDING, "/usage.json", person).await;
    asked.panel("/usage.json panel, not read", &got);
    let mut book = Book::default();
    for state in numbers_in_turn() {
        has(usage(&state, &mut book, None));
        if let Some(name) = state.name {
            let got = run.get(LANDING, "/usage.json", person).await;
            asked.panel(&format!("/usage.json panel, {name}"), &got);
        }
    }

    // The blocks of a second, of the line that came with the numbers.
    let all = live_lines();
    for (name, line) in &all {
        has(usage(&full(NOW), &mut book, Some(line)));
        asked.second(&run, &landing, "/live", name).await;
    }
    has(usage(&full(NOW), &mut book, Some(&all[0].1)));
    let path = "/factory/acme-web/live";
    let name = "its own line alone";
    asked.second(&run, &landing, path, name).await;

    let Asked { answers, apart, .. } = asked;
    assert!(
        apart.is_empty(),
        "{} are not as drawn:\n{}",
        apart.len(),
        apart.join("\n")
    );
    hold(ANSWERS, &answers);
    run.stop().await;
}
