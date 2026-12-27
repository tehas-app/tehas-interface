//! The industry end of `ui.sock` for the tests (N2a, ticket #105): an
//! HTTP/1.1 server on a Unix socket that answers from what it has been
//! shown, and remembers every call it saw, so a test can ask what left
//! the client as well as what came back.
//!
//! It stands in for `industry-workshop`'s half of the design's 2.1 and
//! 2.4: the socket is a path in the temp folder (compiled in for real
//! hosts, named here for the tests), HTTP/1.1 as hyper serves it (the
//! design's 2.2), and the peer check on accept is the one `ui.sock` is:
//! the uid of the peer, or nothing — a foreign uid is refused before a
//! word is read, and the fake only counts the refusal.
//!
//! Like every fake it must be met three ways (std5 R6): answering, which
//! [`FakeIndustry::start`] does from its recordings; quiet, which
//! [`FakeIndustry::silent`] does by holding the connection open and
//! answering nothing; and answering oddly, which [`FakeIndustry::garbled`]
//! does with words that are no HTTP at all. The tests of the client wrap
//! their own timeout around the quiet one: the client holds no clock.

#![cfg(feature = "unstable-routes")]

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::task::{Context, Poll};
use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::body::{Body, Frame as BodyFrame, Incoming, SizeHint};
use hyper::header::{CONTENT_TYPE, HeaderName, HeaderValue};
use hyper::{Request, Response};
use hyper_util::rt::TokioIo;
use tokio::net::UnixListener;
use tokio::net::UnixStream;
use tokio::sync::mpsc;

mod held;

pub use held::call_of;

/// The made-up person the fake signs in, and what it answers for them.
pub mod people {
    pub const LOGIN: &str = "person-1";
    pub const HANDLE: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
    /// The end of the sign-in at the provider: the year 2100.
    pub const ENDS_AT: i64 = 4_102_444_800;
    /// The account of [`LOGIN`] at the provider.
    pub const ACCOUNT: &str = "4711";
    pub const FRAME_CODE: &str = "ffeeddccbbaa99887766554433221100ffeeddccbbaa99887766554433221100";
    pub const LINK: &str =
        "https://forge.example.org/sign-in?client_id=made-up&state=made-up-state";
    /// What the fake never answers unless a test asks for the mistake.
    pub const TOKEN: &str = "made-up-token";
}

/// The two made-up annexes of the relay.
pub const ANNEXES: [&str; 2] = ["green", "blue"];

/// The field of the body of 21 that holds the key a page makes once for each
/// text.
pub const SAY_KEY: &str = "key";

/// What the fake is when a connection arrives. The three ways of std5 R6,
/// one per constructor.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Answer from the recordings; what is not recorded is a 404 problem.
    Answering,
    /// Hold the connection and answer nothing: the industry that is up
    /// and never gets an answer written.
    Silent,
    /// Answer words that are no HTTP at all: the odd answer a client must
    /// survive as a plain failure, never a panic.
    Garbled,
}

/// Bytes no HTTP/1.1 parser can call an answer.
const GARBAGE: &[u8] = b"this is not an http response at all\r\n\r\n";

/// The industry end of `ui.sock`, up on a path of the temp folder.
pub struct FakeIndustry {
    path: PathBuf,
    stop: mpsc::UnboundedSender<()>,
    state: Arc<State>,
}

struct State {
    answers: Mutex<Answers>,
    seen: Mutex<Vec<Seen>>,
    /// The messages 21 took, in their order.
    said: Mutex<Vec<Message>>,
    /// Connections refused for their peer's uid.
    refused: AtomicUsize,
    /// Connections let in to be served.
    accepted: AtomicUsize,
    /// Set by [`FakeIndustry::stop`] and [`Drop`]: the accept loop lets
    /// nothing in from here on, even a connection that was already in the
    /// listener's backlog when the socket file went away.
    closed: AtomicBool,
    /// The task of every connection served, so `stop` can cut them: a
    /// client that pools keep-alive connections would else still be
    /// answered by a live task after the fake was stopped.
    serving: Mutex<Vec<tokio::task::JoinHandle<()>>>,
    /// Held once here, and once by each stream that is being sent.
    streams: Arc<()>,
    /// The way to each answer that stays open, by the path it was asked at.
    ways: Mutex<Vec<(String, mpsc::UnboundedSender<Bytes>)>>,
}

struct Answers {
    /// `METHOD /path` as recorded, and what it answers.
    exact: HashMap<String, Answer>,
    /// `METHOD /prefix`, in the order recorded, for a family like the
    /// public one where every path of the head is one answer shape.
    prefixes: Vec<(String, Answer)>,
}

/// One message 21 took: where, for whom, its text, its key, and the answer.
struct Message {
    path: String,
    person: Option<String>,
    text: String,
    key: Option<String>,
    answer: Answer,
}

/// One call as the fake saw it: what left the client, before anything of
/// it is answered.
#[derive(Clone, Debug)]
pub struct Seen {
    /// The method, as it came.
    pub method: String,
    /// The path, without the query.
    pub path: String,
    /// The query, as it came after the `?`.
    pub query: Option<String>,
    /// The headers, lowercased as hyper reads them, their values as the
    /// bytes of the wire — a header of a call is a value of bytes, and
    /// the fake does not decide what is readable. The order of the map
    /// is hyper's, not the wire's.
    pub headers: Vec<(String, Vec<u8>)>,
    /// The whole body. The fake is a test stand-in, so it holds bodies;
    /// the real socket streams them (the design's 2.2).
    pub body: Bytes,
}

impl Seen {
    /// One header of the call, first of its name wins: the bytes read as
    /// text, None when they are none — the bytes themselves stand in
    /// [`headers`](Seen::headers) either way.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n == name)
            .and_then(|(_, v)| std::str::from_utf8(v).ok())
    }

    /// One header of the call as its bytes, first of its name wins.
    pub fn header_bytes(&self, name: &str) -> Option<&[u8]> {
        self.headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_slice())
    }
}

/// One recorded answer: the status, the content type, the bytes, and any
/// headers the recording asks to ride besides the content type.
#[derive(Clone, Debug)]
pub struct Answer {
    status: u16,
    content_type: String,
    body: Bytes,
    headers: Vec<(String, Bytes)>,
    end: End,
    /// How long after the call it comes.
    late: Duration,
    /// Whether it says by which rights it was made, where the call asks for it.
    seen: bool,
    /// Whether it says how old it is, where industry reads on its own clock.
    aged: bool,
    /// Whether it is one that industry never gives.
    odd: bool,
}

/// What the good answers of 3 and 6 say in `age`, where the recording has no such
/// header itself: they were read this second.
pub const AGE: &str = "0";

/// The calls whose good answers have [`AGE`].
const READ_ON_A_CLOCK: [&str; 2] = ["/v1/usage", "/v1/activity"];

/// What the answers of 2 to 6, 8, 9 and 30 say in `x-industry-seen`, where the
/// recording has no such header itself: a person's rights that are all known.
pub const SEEN: &str = "whole 00000000000000aa";

/// The calls whose good answers have [`SEEN`].
const OF_ALL_FACTORIES: [&str; 8] = [
    "/v1/status",
    "/v1/usage",
    "/v1/live",
    "/v1/known",
    "/v1/activity",
    "/v1/line",
    "/v1/factories",
    "/v1/annexes",
];

/// What comes after the bytes of an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    /// The end, as of any answer.
    Whole,
    /// Nothing, and the answer stays open.
    Open,
    /// The connection breaks with the answer unfinished.
    Broken,
    /// Not even a first byte: the call is recorded and stays unanswered.
    Never,
    /// The connection breaks before the first byte: the call is recorded.
    CutOff,
    /// The same bytes again after each of these, for ever.
    Again(Duration),
}

impl Answer {
    /// A 200 answer of JSON, as every typed endpoint gives it.
    pub fn json(value: &serde_json::Value) -> Answer {
        Answer {
            status: 200,
            content_type: "application/json".to_owned(),
            body: Bytes::from(value.to_string()),
            headers: Vec::new(),
            end: End::Whole,
            late: Duration::ZERO,
            seen: true,
            aged: true,
            odd: false,
        }
    }

    /// An answer as it stands: the status, the content type, the bytes.
    pub fn bytes(status: u16, content_type: &str, body: impl Into<Bytes>) -> Answer {
        Answer {
            status,
            content_type: content_type.to_owned(),
            body: body.into(),
            headers: Vec::new(),
            end: End::Whole,
            late: Duration::ZERO,
            seen: true,
            aged: true,
            odd: false,
        }
    }

    /// The good answer of 28: a 204 with no body, and so with no type.
    pub fn done() -> Answer {
        Answer::bytes(204, "", "")
    }

    /// One more header on the answer, its value as the bytes it carries:
    /// the public family passes headers byte for byte (the design's 2.5),
    /// so a test can show a value that is no UTF-8 at all and see it
    /// reach the client unchanged.
    pub fn header(mut self, name: &str, value: impl Into<Bytes>) -> Answer {
        self.headers.push((name.to_owned(), value.into()));
        self
    }

    /// The same answer, made by the rights `value`.
    pub fn seen(self, value: &str) -> Answer {
        self.header("x-industry-seen", value.to_owned())
    }

    /// The same answer of an industry that does not say by which rights it was
    /// made.
    pub fn says_no_rights(mut self) -> Answer {
        self.seen = false;
        self
    }

    /// The same answer, which industry never gives: the test is about what the
    /// client or the program makes of an odd one. Any other is held to the book of
    /// what industry answers where it is recorded.
    pub fn odd(mut self) -> Answer {
        self.odd = true;
        self
    }

    /// The same answer of an industry that does not say how old it is.
    pub fn says_no_age(mut self) -> Answer {
        self.aged = false;
        self
    }

    /// The same answer with more bytes after its own, such as the half of
    /// an event a stream breaks off in.
    pub fn and_then_bytes(mut self, more: &str) -> Answer {
        self.body = [&self.body[..], more.as_bytes()].concat().into();
        self
    }

    /// The same answer, left open after its bytes: a stream with nothing
    /// more to say for now.
    pub fn left_open(mut self) -> Answer {
        self.end = End::Open;
        self
    }

    /// The same answer, its bytes said again `every` so long: the live stream
    /// of a gate that works.
    pub fn again(mut self, every: Duration) -> Answer {
        self.end = End::Again(every);
        self
    }

    /// The same answer, broken off after its bytes: the connection goes
    /// while more was to come.
    pub fn broken_off(mut self) -> Answer {
        self.end = End::Broken;
        self
    }

    /// The same answer, which never gets out: the connection breaks once the
    /// whole call is there.
    pub fn cut_off(mut self) -> Answer {
        self.end = End::CutOff;
        self
    }

    /// The same answer, `late` after the call: the call is recorded at once.
    pub fn after(mut self, late: Duration) -> Answer {
        self.late = late;
        self
    }

    /// The same answer of a read industry repeats (3 and 6), whose last try
    /// failed at `at`: the kind is one of the model's words, or any other.
    pub fn failed_since(self, kind: &str, at: i64) -> Answer {
        let said = serde_json::json!({"kind": kind, "at": at});
        self.header("x-industry-read-failed", said.to_string())
    }

    /// What a read industry repeats (3 and 6) answers before the first good
    /// one.
    pub fn not_read_yet() -> Answer {
        Answer::problem(503, "not-read-yet", "This has not been read yet.")
    }

    /// No answer at all: the call is seen and recorded, and nothing comes
    /// back for as long as the caller waits.
    pub fn never() -> Answer {
        Answer {
            end: End::Never,
            ..Answer::bytes(200, "application/json", "")
        }
    }

    /// The good answer of 26: who signed in, under which handle and account, and
    /// when that ends at the provider.
    pub fn signed_in(login: &str, handle: &str, account: &str, ends_at: i64) -> Answer {
        Answer::json(&serde_json::json!({
            "login": login, "handle": handle, "ends_at": ends_at, "account": account,
        }))
    }

    /// The good answer of 26 with the person's token in it, by mistake.
    pub fn exchanged_with_a_token() -> Answer {
        Answer::json(&serde_json::json!({
            "login": people::LOGIN, "handle": people::HANDLE, "ends_at": people::ENDS_AT,
            "token": people::TOKEN,
        }))
    }

    /// What an annex answered to a relayed call (33): its status beside the 200
    /// of industry's own, its type and its bytes.
    pub fn of_annex(status: u16, content_type: &str, body: impl Into<Bytes>) -> Answer {
        Answer::bytes(200, content_type, body).header("x-industry-annex-status", status.to_string())
    }

    /// The word industry itself ends a relayed call (33) with.
    pub fn relay_word(word: &str, status: u16) -> Answer {
        let title = "A sentence of industry's.";
        let kind = match status {
            400 => "bad-request",
            401 => "sign-in",
            404 => "not-found",
            409 => "conflict",
            502 => "bad-gateway",
            503 => "unavailable",
            504 => "internal",
            _ => "none",
        };
        Answer::problem(status, kind, title).header("x-industry-relay", word.to_owned())
    }

    /// What a press is answered whose write has begun and whose end is not
    /// known: a 502 with a sentence for the person.
    pub fn begun(title: &str) -> Answer {
        Answer::problem(502, "bad-gateway", title)
    }

    /// The refusal of 21 to 23 while `holder` has control of the chat.
    pub fn locked(holder: &str) -> Answer {
        let title = format!("{holder} has control of this chat.");
        let body = serde_json::json!({
            "type": "urn:tehas:industry:bad-request", "title": title, "status": 423, "holder": holder,
        });
        Answer::bytes(423, "application/problem+json", body.to_string())
    }

    /// One RFC 9457 problem, the shape industry answers errors in
    /// (#2093, the design's 2.6), the same one the program answers with
    /// (`crates/program`'s `problem`).
    pub fn problem(status: u16, kind: &str, title: &str) -> Answer {
        let body = serde_json::json!({
            "type": format!("urn:tehas:industry:{kind}"),
            "title": title,
            "status": status,
        });
        Answer {
            status,
            content_type: "application/problem+json".to_owned(),
            body: Bytes::from(body.to_string()),
            headers: Vec::new(),
            end: End::Whole,
            late: Duration::ZERO,
            seen: true,
            aged: true,
            odd: false,
        }
    }

    /// A `text/event-stream` answer of the given frames (the design's
    /// 2.2): each event framed as the rules write it, comments as lines
    /// of no event.
    pub fn sse(frames: &[Frame]) -> Answer {
        Answer {
            status: 200,
            content_type: "text/event-stream".to_owned(),
            body: Bytes::from(Frame::written(frames)),
            headers: Vec::new(),
            end: End::Whole,
            late: Duration::ZERO,
            seen: true,
            aged: true,
            odd: false,
        }
    }
}

/// The ticket `number` of `factory` as 20 answers it after a press.
fn ticket(factory: &str, number: u64) -> serde_json::Value {
    let url = format!("https://forge.example.org/example/{factory}/issues/{number}");
    serde_json::json!({
        "factory": factory, "issue": number, "title": "A made-up ticket", "url": url,
        "you": people::LOGIN, "managed": false, "changes_unread": false,
        "state": {"tone": "plain", "says": "It waits for its turn."},
        "assistant": {"on": false, "thinking": false},
        "actions": [{"kind": "hold", "text": "Hold", "enabled": true, "why": null}],
        "progress": {
            "stages": [{"key": "line", "name": "In line", "mark": "now",
                "fact": {"text": "It is next."}}],
            "detail": {"at": 1, "tone": "plain", "ask": false, "ticks": null,
                "rows": [[{"kind": "text", "text": "Nothing yet."}]]},
        },
        "chat": [{"id": 1, "at": 1, "kind": "said", "who": people::LOGIN, "text": "Hello.",
            "logged": ""}],
        "logbook": [{"id": "1", "at": 1, "kind": "note", "who": people::LOGIN, "more": 0,
            "text": "A note.", "html": "<p>A note.</p>", "url": url}],
        "lock": null, "pending": null, "question": null, "stop": null, "waits": null,
        "parts": {"head": "", "progress": "", "chat": "", "logbook": ""},
    })
}

/// The queue as 23 answers it after a move of the ticket `number`.
fn queue(number: u64) -> serde_json::Value {
    serde_json::json!({
        "age": 0, "generatedAt": "2026-11-01T12:00:00Z", "held": {}, "next": [number],
        "paused": null,
        "order": {"epics": [], "loose": [number], "priority": [{"issue": number}]},
        "view": {"epics": {}, "loose": {number.to_string(): {
            "issue": number, "title": "A made-up ticket", "state": "next",
        }}},
    })
}

/// One frame of the stream an [`Answer::sse`] answer carries.
#[derive(Clone, Debug)]
pub enum Frame {
    /// A comment line: a keep-alive, or a word for people, and no event.
    Comment(String),
    /// One event of the stream.
    Event {
        /// Its `id:`, if it has one.
        id: Option<String>,
        /// Its `event:` name; None leaves it `message`.
        event: Option<String>,
        /// Its data; lines of it are written one `data:` each.
        data: String,
    },
}

impl Frame {
    /// The frames as the wire has them.
    fn written(frames: &[Frame]) -> String {
        let mut body = String::new();
        for frame in frames {
            match frame {
                Frame::Comment(word) => {
                    body.push(':');
                    body.push_str(word);
                    body.push('\n');
                }
                Frame::Event { id, event, data } => {
                    if let Some(id) = id {
                        body.push_str("id: ");
                        body.push_str(id);
                        body.push('\n');
                    }
                    if let Some(event) = event {
                        body.push_str("event: ");
                        body.push_str(event);
                        body.push('\n');
                    }
                    for line in data.split('\n') {
                        body.push_str("data: ");
                        body.push_str(line);
                        body.push('\n');
                    }
                }
            }
            body.push('\n');
        }
        body
    }
}

impl FakeIndustry {
    /// The answering fake: what is recorded answers, what is not is a
    /// 404 problem, and the peer of its own uid — the test process — is
    /// let in.
    pub async fn start() -> io::Result<FakeIndustry> {
        FakeIndustry::build(Mode::Answering, peer_uid()?).await
    }

    /// The quiet fake: it accepts and holds and answers nothing, like an
    /// industry that is up and never gets an answer written. The caller's
    /// timeout is what ends such a call.
    pub async fn silent() -> io::Result<FakeIndustry> {
        FakeIndustry::build(Mode::Silent, peer_uid()?).await
    }

    /// The odd fake: it answers every connection with words that are no
    /// HTTP at all, which a client must read as industry not answering.
    pub async fn garbled() -> io::Result<FakeIndustry> {
        FakeIndustry::build(Mode::Garbled, peer_uid()?).await
    }

    /// The fake of the peer check, and of only that: it answers like
    /// [`start`](FakeIndustry::start), but lets in the peer of `uid`
    /// alone and refuses every other, which is the rule `ui.sock` holds
    /// to the uid of the user `interface` (the design's 2.1). A test
    /// names [`peer_uid`](peer_uid) to let itself in, and adds to it to
    /// meet the refusal of a foreign one.
    pub async fn accepting_uid(uid: u32) -> io::Result<FakeIndustry> {
        FakeIndustry::build(Mode::Answering, uid).await
    }

    /// The path of the socket to call.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Record the answer of one call: `METHOD` as it is written (`GET`,
    /// `POST`, …) and the path as the client sends it, without the query.
    ///
    /// It stops the test where industry would never give `answer`, unless that is
    /// [`odd`](Answer::odd) on purpose.
    #[track_caller]
    pub fn record(&self, method: &str, path: &str, answer: Answer) {
        held::hold(method, path, &answer);
        self.keep(format!("{method} {path}"), answer);
    }

    fn keep(&self, call: String, answer: Answer) {
        self.state
            .answers
            .lock()
            .expect("the answers are held, not poisoned")
            .exact
            .insert(call, answer);
    }

    /// Record the answer of a call for the person with `handle`. For anybody else
    /// it is what [`record`](FakeIndustry::record) has.
    #[track_caller]
    pub fn record_for(&self, handle: &str, method: &str, path: &str, answer: Answer) {
        held::hold(method, path, &answer);
        self.keep(format!("{handle} {method} {path}"), answer);
    }

    /// Record the answer of a family: any call whose `METHOD path` starts
    /// with `prefix` answers this, unless an exact recording answers
    /// first. The public family records on `/v1/public`.
    #[track_caller]
    pub fn record_prefix(&self, prefix: &str, answer: Answer) {
        held::hold_family(prefix, &answer);
        self.state
            .answers
            .lock()
            .expect("the answers are held, not poisoned")
            .prefixes
            .push((prefix.to_owned(), answer));
    }

    /// Record the good answers of the presses, 18 and 20 to 24, for `factory`
    /// and its ticket `number`. A test that wants another answer to one of them
    /// records it after this.
    ///
    /// A press of 21 with the key ([`SAY_KEY`]), the text and the person of a
    /// message taken before is answered as that one was, whatever is recorded meanwhile, and posts
    /// nothing. A message is taken when what is recorded for it is a 200, also
    /// one that never gets out.
    #[track_caller]
    pub fn record_presses(&self, factory: &str, number: u64) {
        let ok = serde_json::json!({"ok": true});
        for (rest, body) in [
            (
                "milestones",
                serde_json::json!({"ok": true, "said": "Done."}),
            ),
            (&*format!("ticket/{number}/act"), ticket(factory, number)),
            ("say", ok.clone()),
            ("waits", ok),
            ("queue", queue(number)),
            ("control", serde_json::json!({"holder": "Viewer 1"})),
        ] {
            self.record(
                "POST",
                &format!("/v1/f/{factory}/{rest}"),
                Answer::json(&body),
            );
        }
    }

    /// How often a call of `method` and `path` arrived whole.
    pub fn arrived(&self, method: &str, path: &str) -> usize {
        let seen = self.state.seen.lock();
        let seen = seen.expect("the records are held, not poisoned");
        let of = |s: &&Seen| s.method == method && s.path == path;
        seen.iter().filter(of).count()
    }

    /// How many messages 21 posted to `factory`.
    pub fn messages(&self, factory: &str) -> usize {
        let path = format!("/v1/f/{factory}/say");
        let said = self.state.said.lock();
        let said = said.expect("the messages are held, not poisoned");
        said.iter().filter(|m| m.path == path).count()
    }

    /// Record the good answers of the people's calls, 25 to 29, with 27's
    /// `yes` for `factory`. A test that wants another answer to one of them
    /// records it after this.
    #[track_caller]
    pub fn record_people(&self, factory: &str) {
        let good = |method: &str, rest: &str, body: serde_json::Value| {
            self.record(method, &format!("/v1/people/{rest}"), Answer::json(&body));
        };
        good("POST", "link", serde_json::json!({"url": people::LINK}));
        let (login, handle) = (people::LOGIN, people::HANDLE);
        let who = Answer::signed_in(login, handle, people::ACCOUNT, people::ENDS_AT);
        self.record("POST", "/v1/people/exchange", who);
        let reads = format!("reads/{factory}");
        good("GET", &reads, serde_json::json!({"reads": "yes"}));
        // Any other name is no factory, until a test records its word.
        let none = Answer::json(&serde_json::json!({"reads": "none"}));
        self.record_prefix("GET /v1/people/reads/", none);
        let code = serde_json::json!({"code": people::FRAME_CODE});
        good("POST", "frame", code);
        self.record("DELETE", "/v1/people", Answer::done());
    }

    /// Record endpoint 30 with both of [`ANNEXES`], served, pinned and on for
    /// `factory`, and a relay (33) whose every answer names the annex it is of.
    /// An exact recording of a call answers first.
    #[track_caller]
    pub fn record_annexes(&self, factory: &str) {
        let annex = |name: &str| {
            serde_json::json!({
                "name": name,
                "origin": format!("http://{name}.example"),
                "view_origin": format!("http://{name}-view.example"),
                "served": true,
                "pinned": "v1.1.0",
                "factories": [factory],
                "menu": [],
                "page": null,
            })
        };
        let annexes = serde_json::json!({"annexes": ANNEXES.map(annex)});
        self.record("GET", "/v1/annexes", Answer::json(&annexes));
        for name in ANNEXES {
            let body = serde_json::json!({"of": name}).to_string();
            let answer = Answer::of_annex(200, "application/json", body);
            for method in ["GET", "POST", "PUT", "PATCH", "DELETE"] {
                self.record_prefix(&format!("{method} /v1/relay/{name}/"), answer.clone());
            }
        }
    }

    /// Forget every recorded answer, and keep the calls that were seen.
    pub fn forget(&self) {
        let mut answers = self
            .state
            .answers
            .lock()
            .expect("the answers are held, not poisoned");
        answers.exact.clear();
        answers.prefixes.clear();
    }

    /// The calls the fake saw, in their order.
    pub fn requests(&self) -> Vec<Seen> {
        self.state
            .seen
            .lock()
            .expect("the records are held, not poisoned")
            .clone()
    }

    /// Connections refused for their peer's uid.
    pub fn refusals(&self) -> usize {
        self.state.refused.load(Ordering::Relaxed)
    }

    /// Connections let in to be served, refused ones not among them. It
    /// says a quiet call reached the socket at all.
    pub fn connections(&self) -> usize {
        self.state.accepted.load(Ordering::Relaxed)
    }

    /// Connections that are served now: a caller that hangs up is among them no
    /// more.
    pub fn open(&self) -> usize {
        let serving = self.state.serving.lock();
        let serving = serving.expect("the handles are held, not poisoned");
        serving.iter().filter(|h| !h.is_finished()).count()
    }

    /// Streams that are being sent now, [`left_open`](Answer::left_open) or said
    /// [`again`](Answer::again). A caller that lets go of one ends it. Unlike
    /// [`open`](FakeIndustry::open) it counts no connection that a client keeps
    /// for its next call.
    pub fn streams(&self) -> usize {
        Arc::strong_count(&self.state.streams) - 1
    }

    /// Send `frames` down every answer to `path` that is
    /// [`left_open`](Answer::left_open) now, after what it has sent before. How
    /// many there were. For the callers that come later, record it as well, and
    /// before this.
    #[track_caller]
    pub fn send(&self, path: &str, frames: &[Frame]) -> usize {
        held::hold("GET", path, &Answer::sse(frames));
        let bytes = Bytes::from(Frame::written(frames));
        let ways = self.state.ways.lock();
        let ways = ways.expect("the ways are held, not poisoned");
        let of = ways.iter().filter(|(at, _)| at == path);
        of.filter(|(_, way)| way.send(bytes.clone()).is_ok())
            .count()
    }

    /// Close the fake: the accept loop ends, the socket file goes away
    /// now (not when the loop task next runs), and every connection being
    /// served is cut — a client that pools keep-alive connections finds
    /// its pooled socket dead, so the next call meets the quiet of no
    /// industry and not an answer from a stopped fake.
    pub fn stop(self) {
        self.close();
    }

    /// The shutting-down of `stop` without taking the fake: shared with
    /// `Drop`, so a test that ends without its `stop` says the same thing
    /// on the wire.
    fn close(&self) {
        self.state.closed.store(true, Ordering::Relaxed);
        let _ = self.stop.send(());
        let _ = std::fs::remove_file(&self.path);
        let handles = self
            .state
            .serving
            .lock()
            .expect("the handles are held, not poisoned")
            .drain(..)
            .collect::<Vec<_>>();
        for handle in handles {
            handle.abort();
        }
    }

    async fn build(mode: Mode, expected_uid: u32) -> io::Result<FakeIndustry> {
        static MADE: AtomicUsize = AtomicUsize::new(1);
        let path = std::env::temp_dir().join(format!(
            "tehas-fake-industry-{}-{}.sock",
            std::process::id(),
            MADE.fetch_add(1, Ordering::Relaxed)
        ));
        // A left socket of an earlier run of the same number would make
        // the bind refuse: what is there is nobody's, and goes.
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path)?;
        let state = Arc::new(State {
            answers: Mutex::new(Answers {
                exact: HashMap::new(),
                prefixes: Vec::new(),
            }),
            seen: Mutex::new(Vec::new()),
            said: Mutex::new(Vec::new()),
            refused: AtomicUsize::new(0),
            accepted: AtomicUsize::new(0),
            closed: AtomicBool::new(false),
            serving: Mutex::new(Vec::new()),
            streams: Arc::new(()),
            ways: Mutex::new(Vec::new()),
        });
        let (stop, mut stopped) = mpsc::unbounded_channel();
        let task_state = Arc::clone(&state);
        let task_path = path.clone();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = stopped.recv() => break,
                    accepted = listener.accept() => {
                        // A transient accept error — a loaded runner out
                        // of descriptors for a moment — is not the death
                        // of the fake: a bound-but-dead socket would
                        // leave every later call hanging. A short breath
                        // and the loop tries again; if it never recovers,
                        // the stop signal ends the test anyway.
                        let Ok((stream, _addr)) = accepted else {
                            tokio::time::sleep(Duration::from_millis(5)).await;
                            continue;
                        };
                        // Stopped between the accept and this line: the
                        // socket file is gone and the caller is walking
                        // away; do not let the backlog keep being served.
                        if task_state.closed.load(Ordering::Relaxed) {
                            drop(stream);
                            continue;
                        }
                        // The peer check on accept, as ui.sock holds it
                        // (the design's 2.1): the uid, before a word is
                        // read, or the connection is refused and counted.
                        match stream.peer_cred() {
                            Ok(cred) if cred.uid() == expected_uid => {
                                task_state.accepted.fetch_add(1, Ordering::Relaxed);
                                let state = Arc::clone(&task_state);
                                let handle = tokio::spawn(async move {
                                    serve(stream, state, mode).await;
                                });
                                task_state
                                    .serving
                                    .lock()
                                    .expect("the handles are held, not poisoned")
                                    .push(handle);
                            }
                            _ => {
                                task_state.refused.fetch_add(1, Ordering::Relaxed);
                                drop(stream);
                            }
                        }
                    }
                }
            }
            let _ = std::fs::remove_file(&task_path);
        });
        Ok(FakeIndustry { path, stop, state })
    }
}

impl Drop for FakeIndustry {
    fn drop(&mut self) {
        // A test that ends without its stop still says the same thing on
        // the wire: the socket goes and the served connections are cut.
        self.close();
    }
}

/// One connection, in the mode the fake was built for.
async fn serve(stream: UnixStream, state: Arc<State>, mode: Mode) {
    match mode {
        Mode::Silent => {
            // Hold the stream and answer nothing: the caller's timeout
            // ends the call, and this task goes when the runtime does —
            // the shape N1's hello fake set for the quiet way.
            let _held = stream;
            std::future::pending::<()>().await;
        }
        Mode::Garbled => {
            if stream.writable().await.is_ok() {
                let _ = stream.try_write(GARBAGE);
            }
            // The drop closes the connection over the words.
        }
        Mode::Answering => {
            let service = hyper::service::service_fn(move |request: Request<Incoming>| {
                let state = Arc::clone(&state);
                async move { handle(request, state).await }
            });
            let _ = hyper::server::conn::http1::Builder::new()
                .serve_connection(TokioIo::new(stream), service)
                .await;
        }
    }
}

/// Read the call whole, record it, and answer what is recorded of it;
/// nothing recorded is a 404 problem, so a client that calls somewhere
/// the test did not record fails as a wrong call and not as silence. A
/// body that breaks off on the way in is answered where it stands. The one
/// error is an answer that is cut off: hyper then closes the connection.
async fn handle(request: Request<Incoming>, state: Arc<State>) -> io::Result<Response<Said>> {
    let method = request.method().as_str().to_owned();
    let path = request.uri().path().to_owned();
    let query = request.uri().query().map(str::to_owned);
    let headers = request
        .headers()
        .iter()
        .map(|(name, value)| (name.as_str().to_owned(), value.as_bytes().to_vec()))
        .collect();
    let body = match request.collect().await {
        Ok(collected) => collected.to_bytes(),
        Err(e) => {
            // The call itself broke off: nothing to record of a word not
            // said, and the answer says so.
            return Ok(answer_response(Answer::problem(
                400,
                "no-body",
                &format!("the call's body broke off: {e}"),
            )));
        }
    };
    let seen = Seen {
        method: method.clone(),
        path: path.clone(),
        query,
        headers,
        body,
    };
    state
        .seen
        .lock()
        .expect("the records are held, not poisoned")
        .push(seen.clone());
    let key = format!("{method} {path}");
    let person = seen.header("x-industry-person").unwrap_or_default();
    // One holding of the answers: exact first, then the families, then
    // nobody's answer. The way to one that stays open is there before another
    // can be recorded, so what is recorded and then sent reaches every caller.
    let (answer, more) = {
        let answers = state
            .answers
            .lock()
            .expect("the answers are held, not poisoned");
        let answer = answers
            .exact
            .get(&format!("{person} {key}"))
            .or_else(|| answers.exact.get(&key))
            .cloned()
            .or_else(|| {
                answers
                    .prefixes
                    .iter()
                    .find(|(prefix, _)| key.starts_with(prefix.as_str()))
                    .map(|(_, answer)| answer.clone())
            })
            .unwrap_or_else(|| {
                Answer::problem(404, "no-answer", "the fake holds no answer for that call")
            });
        let more = (answer.end == End::Open).then(|| way_to(&seen.path, &state));
        (answer, more)
    };
    let mut answer = said_before(&seen, answer, &state);
    let says = answer.headers.iter().any(|(n, _)| n == "x-industry-seen");
    let good = answer.status == 200 && answer.seen && !says;
    // The seconds of one factory are of no other.
    let of_one = path == "/v1/live" && seen.query.is_some();
    if good && method == "GET" && OF_ALL_FACTORIES.contains(&&*path) && !of_one {
        answer = answer.seen(SEEN);
    }
    let says = answer.headers.iter().any(|(n, _)| n == "age");
    let good = answer.status == 200 && answer.aged && !says;
    if good && method == "GET" && READ_ON_A_CLOCK.contains(&&*path) {
        answer = answer.header("age", AGE);
    }
    if answer.end == End::Never {
        std::future::pending::<()>().await;
    }
    tokio::time::sleep(answer.late).await;
    if answer.end == End::CutOff {
        return Err(io::Error::other("cut off"));
    }
    let stream = matches!(answer.end, End::Open | End::Again(_));
    let mut response = answer_response(answer);
    response.body_mut().stream = stream.then(|| Arc::clone(&state.streams));
    response.body_mut().more = more;
    Ok(response)
}

/// A new way to a caller of `path`, for [`FakeIndustry::send`].
fn way_to(path: &str, state: &State) -> mpsc::UnboundedReceiver<Bytes> {
    let (way, more) = mpsc::unbounded_channel();
    let mut ways = state.ways.lock().expect("the ways are held, not poisoned");
    ways.retain(|(_, way)| !way.is_closed());
    ways.push((path.to_owned(), way));
    more
}

/// What a press of 21 is answered: `answer`, and the message is kept, or what
/// the message with its key was answered. Of any other call it is `answer`.
fn said_before(seen: &Seen, answer: Answer, state: &State) -> Answer {
    let is_say = seen.path.starts_with("/v1/f/") && seen.path.ends_with("/say");
    if seen.method != "POST" || !is_say {
        return answer;
    }
    let body: serde_json::Value = serde_json::from_slice(&seen.body).unwrap_or_default();
    let word = |field: &str| body[field].as_str().map(|w| w.trim().to_owned());
    let (text, key) = (word("text").unwrap_or_default(), word(SAY_KEY));
    let person = seen.header("x-industry-person").map(str::to_owned);
    let mut said = state.said.lock();
    let said = said.as_mut().expect("the messages are held, not poisoned");
    let mut of_key = said.iter().filter(|m| key.is_some() && m.key == key);
    let first = of_key.find(|m| m.path == seen.path && m.person == person && m.text == text);
    if let Some(first) = first {
        return first.answer.clone();
    }
    if answer.status == 200 {
        said.push(Message {
            path: seen.path.clone(),
            person,
            text,
            key,
            // The answer as it was made, however it then got lost.
            answer: Answer {
                end: End::Whole,
                late: Duration::ZERO,
                ..answer.clone()
            },
        });
    }
    answer
}

/// A recorded answer as the bytes on the wire. A status or a content type
/// the builder will not have is a bug in the recording, and is answered
/// as a 500 rather than a panic in the middle of the connection — a
/// panicking task would leave the caller waiting for an answer that can
/// no longer come, which reads as the quiet and not as the bug.
fn answer_response(answer: Answer) -> Response<Said> {
    let mut builder = Response::builder().status(answer.status);
    if !answer.content_type.is_empty() {
        builder = builder.header(CONTENT_TYPE, answer.content_type);
    }
    for (name, value) in &answer.headers {
        // The bytes go as they stand; a name or a value the wire cannot
        // hold is a bug in the recording, and says so as loudly as the
        // builder's own refusals do — never a quiet dropping of the
        // header the test meant to see pass.
        let name_read = HeaderName::from_bytes(name.as_bytes());
        let value_read = HeaderValue::from_bytes(value);
        let (name, value) = match (name_read, value_read) {
            (Ok(name), Ok(value)) => (name, value),
            (Err(e), _) => return unbuildable(&format!("the header name {name:?}: {e}")),
            (_, Err(e)) => return unbuildable(&format!("the value of {name:?}: {e}")),
        };
        builder = builder.header(name, value);
    }
    builder
        .body(Said {
            again: answer.body.clone(),
            wait: None,
            bytes: Full::new(answer.body),
            end: answer.end,
            flushed: false,
            stream: None,
            more: None,
        })
        .unwrap_or_else(|e| unbuildable(&format!("the answer as a whole: {e}")))
}

/// The body of an answer: its bytes, and then its [`End`].
struct Said {
    bytes: Full<Bytes>,
    end: End,
    /// Whether a broken answer gave the bytes time to leave.
    flushed: bool,
    /// What [`End::Again`] says again, and the wait until then.
    again: Bytes,
    wait: Option<Pin<Box<tokio::time::Sleep>>>,
    /// Of a stream: what [`FakeIndustry::streams`] counts, until it is let go.
    stream: Option<Arc<()>>,
    /// What [`FakeIndustry::send`] sends down an answer that stays open.
    more: Option<mpsc::UnboundedReceiver<Bytes>>,
}

impl Said {
    fn whole(bytes: impl Into<Bytes>) -> Said {
        Said {
            again: Bytes::new(),
            wait: None,
            bytes: Full::new(bytes.into()),
            end: End::Whole,
            flushed: false,
            stream: None,
            more: None,
        }
    }
}

impl Body for Said {
    type Data = Bytes;
    type Error = io::Error;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<BodyFrame<Bytes>, io::Error>>> {
        let this = self.get_mut();
        match Pin::new(&mut this.bytes).poll_frame(cx) {
            Poll::Ready(None) => {}
            Poll::Ready(Some(Ok(frame))) => return Poll::Ready(Some(Ok(frame))),
            Poll::Ready(Some(Err(never))) => match never {},
            Poll::Pending => return Poll::Pending,
        }
        match this.end {
            End::Whole => Poll::Ready(None),
            End::Open => match this.more.as_mut().map(|more| more.poll_recv(cx)) {
                Some(Poll::Ready(Some(bytes))) => Poll::Ready(Some(Ok(BodyFrame::data(bytes)))),
                _ => Poll::Pending,
            },
            End::Never | End::CutOff => Poll::Pending,
            End::Again(every) => {
                let wait = this
                    .wait
                    .get_or_insert_with(|| Box::pin(tokio::time::sleep(every)));
                std::task::ready!(wait.as_mut().poll(cx));
                this.wait = None;
                Poll::Ready(Some(Ok(BodyFrame::data(this.again.clone()))))
            }
            // hyper writes what it holds when a body has nothing for it, and
            // drops it when a body fails: once through here first.
            End::Broken if !this.flushed => {
                this.flushed = true;
                cx.waker().wake_by_ref();
                Poll::Pending
            }
            End::Broken => Poll::Ready(Some(Err(io::Error::other("broken off")))),
        }
    }

    fn is_end_stream(&self) -> bool {
        self.end == End::Whole && self.bytes.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        match self.end {
            End::Whole => self.bytes.size_hint(),
            End::Open | End::Broken | End::Never | End::CutOff | End::Again(_) => {
                SizeHint::default()
            }
        }
    }
}

/// The 500 of a recording the fake cannot write. A panicking task would
/// leave the caller waiting for an answer that can no longer come, which
/// reads as the quiet and not as the bug.
fn unbuildable(why: &str) -> Response<Said> {
    let body = format!("the fake was shown an answer it cannot write: {why}");
    Response::builder()
        .status(500)
        .body(Said::whole(body))
        .unwrap_or_else(|_| {
            // 500 with no body is always writable; this arm is
            // unreachable, and says so if it ever is not.
            Response::new(Said::whole(""))
        })
}

/// The uid of this process, the way `ui.sock` learns a peer's: of a pair
/// of sockets, whose ends are both ours, one asks the other. A test names
/// it to [`accepting_uid`](FakeIndustry::accepting_uid) to let itself in,
/// and adds to it to be somebody else. tokio's `peer_cred` is the stable
/// road to `SO_PEERCRED`; std's is still an unstable feature, and the
/// workspace forbids unsafe of its own.
pub fn peer_uid() -> io::Result<u32> {
    let (ours, _theirs) = UnixStream::pair()?;
    Ok(ours.peer_cred()?.uid())
}
