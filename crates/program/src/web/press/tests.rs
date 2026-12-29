//! Every kind of press, over a made-up industry: the milestones', which its page
//! sends, and those of the ticket's page and the chat, which use the same
//! function. `tests/it/press.rs` has the way through the listener.

use std::path::Path;
use std::time::Duration;

use axum::http::HeaderValue;
use axum::http::header::CONTENT_LENGTH;
use serde_json::{Value, json};
use tehas_interface_auth::{COOKIE, Given, Person, Secret, SignIn, Site as People};
use tehas_interface_fake_industry::{Answer, FakeIndustry};
use tehas_interface_inside::{ACT_BODY_MAX, PRESS_BODY_MAX, PRESS_HEADER};
use tehas_interface_model::hello::Hello;
use tehas_interface_pages::routes::Handler;
use tokio::sync::mpsc;

use super::*;
use crate::sessions::{Industry, Mounted, auth_from, default_bar, system_clock};
use crate::web::Sse;

/// The name, the path at industry, the most bytes, and whether it names a window.
type Kind = (&'static str, &'static str, usize, bool);
const MILESTONE: Kind = ("milestone", "/v1/f/acme/milestones", PRESS_BODY_MAX, false);
const ACT: Kind = ("act", "/v1/f/acme/ticket/7/act", ACT_BODY_MAX, false);
const SAY: Kind = ("say", "/v1/f/acme/say", PRESS_BODY_MAX, true);
const WAIT: Kind = ("wait", "/v1/f/acme/waits", PRESS_BODY_MAX, true);
const MOVE: Kind = ("move", "/v1/f/acme/queue", PRESS_BODY_MAX, true);
const CONTROL: Kind = ("control", "/v1/f/acme/control", 0, true);
const SIX: [Kind; 6] = [MILESTONE, ACT, SAY, WAIT, MOVE, CONTROL];

const HANDLE: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
/// As a page may write it: odd spacing, and a field nobody here knows.
const BODY: &str = r#"{ "text":"a word",  "version": "0.11.0", "later": [1.50] }"#;
const CHAT: &str = "http://chat.example";

struct Rig {
    fake: FakeIndustry,
    state: Arc<State>,
    auth: Arc<tehas_interface_auth::Auth>,
    cookie: HeaderMap,
}

impl Rig {
    async fn new() -> Rig {
        let fake = FakeIndustry::start().await.expect("a fake ui.sock");
        fake.record_people("acme");
        fake.record_presses("acme", 7);
        let origin = |name: &str, mut site: Value| {
            site["host"] = json!(format!("{name}.example"));
            site["origin"] = json!(format!("http://{name}.example"));
            site
        };
        let hello: Hello = serde_json::from_value(json!({
            "industry": "", "interface": "", "api": 1, "listen": "",
            "origins": [
                origin("industry", json!({"site": "landing"})),
                origin("chat", json!({"site": "chat"})),
                origin("acme-host", json!({"site": "host", "factory": "acme"})),
            ],
            "factories": ["acme"], "milestones": ["acme"],
            "adapter": {"label": "", "web_host": ""},
        }))
        .expect("a hello");
        let auth = auth_from(&hello).expect("the sessions");
        let sign_in = SignIn::new(
            Given {
                auth: Arc::clone(&auth),
                exchange: Industry::at(fake.path(), ""),
                bar: default_bar(),
                clock: system_clock(),
                log: Box::new(|_| ()),
            },
            tehas_interface_auth::places::Size::WHOLE,
        );
        let seats = Arc::new(Mounted::new(sign_in));
        let copies = Path::new("/nowhere").to_owned();
        let state = State::started_signed(
            &hello,
            fake.path(),
            seats,
            system_clock(),
            copies,
            tehas_interface_auth::places::Size::WHOLE,
        );
        let mut rig = Rig {
            fake,
            state,
            auth,
            cookie: HeaderMap::new(),
        };
        rig.signs_in("person-1", HANDLE);
        rig
    }

    /// The presses from now on are those of `login`, signed in anew.
    fn signs_in(&mut self, login: &str, handle: &str) {
        let person = Person::new(login.to_owned(), Secret::new(handle), None);
        let id = self.auth.session_for(person, system_clock()());
        let id = id.expect("an id");
        let cookie = HeaderValue::from_str(&format!("{COOKIE}={id}")).expect("a cookie");
        let cookie = [(axum::http::header::COOKIE, cookie)];
        self.cookie = cookie.into_iter().collect();
    }

    fn session(&self) -> Option<tehas_interface_auth::Session> {
        let seats = self.state.seats.as_ref().expect("the sessions");
        seats.session(&People::Industry, &self.cookie)
    }

    /// A press of `kind` from the chat's site.
    async fn press(&self, kind: Kind, mut request: Request) -> Response {
        let asked = Asked {
            state: &self.state,
            site: &Site::Chat,
            handler: Handler::Say,
            session: self.session(),
            request: &mut request,
        };
        let (_, _, body, window) = kind;
        let time = if kind == ACT { LOG_TIME } else { PRESS_TIME };
        let takes = Takes { body, time, window };
        match kind {
            MILESTONE => {
                let send = |to: Arc<Inside>, body, call| async move {
                    to.press_milestone("acme", body, &call).await
                };
                press(asked, "acme", takes, send).await
            }
            ACT => {
                let send = |to: Arc<Inside>, body, call| async move {
                    to.act_on_ticket("acme", 7, body, &call).await
                };
                press(asked, "acme", takes, send).await
            }
            SAY => {
                let send =
                    |to: Arc<Inside>, body, call| async move { to.say("acme", body, &call).await };
                press(asked, "acme", takes, send).await
            }
            WAIT => {
                let send = |to: Arc<Inside>, body, call| async move {
                    to.press_wait("acme", body, &call).await
                };
                press(asked, "acme", takes, send).await
            }
            MOVE => {
                let send = |to: Arc<Inside>, body, call| async move {
                    to.move_queue("acme", body, &call).await
                };
                press(asked, "acme", takes, send).await
            }
            _ => {
                let send =
                    |to: Arc<Inside>, _, call| async move { to.take_control("acme", &call).await };
                press(asked, "acme", takes, send).await
            }
        }
    }

    /// Waits until `n` presses have reached industry.
    async fn has_sent(&self, n: usize) {
        for _ in 0..1000 {
            if self.sent() >= n {
                return;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        panic!("{} of {n} reached industry", self.sent());
    }

    /// How many presses reached industry.
    fn sent(&self) -> usize {
        let calls = self.fake.requests();
        calls
            .iter()
            .filter(|c| c.path.starts_with("/v1/f/"))
            .count()
    }
}

/// What the page of `kind` sends, with `body` where it has one.
fn from_page(kind: Kind, body: impl Into<axum::body::Body>) -> Request {
    let mut request = Request::new(if kind.2 == 0 {
        axum::body::Body::empty()
    } else {
        body.into()
    });
    for (name, value) in [
        ("origin", CHAT),
        ("content-type", "application/json"),
        ("x-viewer", "window-1"),
    ] {
        let value = HeaderValue::from_static(value);
        request.headers_mut().insert(name, value);
    }
    request
}

async fn read(answer: Response) -> (u16, String) {
    let (head, body) = answer.into_parts();
    assert_eq!(head.headers["cache-control"], "no-cache");
    assert_eq!(head.headers["x-content-type-options"], "nosniff");
    let kind = if head.status == StatusCode::OK {
        "application/json"
    } else {
        "application/problem+json"
    };
    assert_eq!(head.headers[CONTENT_TYPE], kind);
    let body = body.collect().await.expect("a body").to_bytes();
    let body = String::from_utf8(body.to_vec()).expect("text");
    (head.status.as_u16(), body)
}

/// The status and the title of a refusal.
async fn refusal(answer: Response) -> (u16, String) {
    let (status, body) = read(answer).await;
    let body: Value = serde_json::from_str(&body).expect("JSON");
    assert_eq!(body["status"], status);
    (status, body["title"].as_str().expect("a title").to_owned())
}

#[tokio::test]
async fn each_kind_goes_out_once_as_the_page_wrote_it() {
    for kind in SIX {
        let rig = Rig::new().await;
        let done = r#"{ "ok":true,  "holder": "window-1" }"#;
        let answer = Answer::bytes(200, "application/json", done);
        rig.fake.record("POST", kind.1, answer);
        let answer = rig.press(kind, from_page(kind, BODY)).await;
        assert_eq!(read(answer).await, (200, done.to_owned()), "{}", kind.0);
        let calls = rig.fake.requests();
        assert_eq!(calls.len(), 1, "{}: {calls:?}", kind.0);
        let call = &calls[0];
        assert_eq!((call.method.as_str(), call.path.as_str()), ("POST", kind.1));
        assert_eq!(call.header("x-industry-person"), Some(HANDLE));
        let window = kind.3.then_some("window-1");
        assert_eq!(call.header("x-industry-viewer"), window, "{}", kind.0);
        let body = if kind.2 == 0 { "" } else { BODY };
        assert_eq!(call.body, body, "{}", kind.0);
    }
}

/// The cookie comes with a press from a sibling site too. Only the page's own
/// site may send one, once named, and only as JSON.
#[tokio::test]
async fn another_website_presses_nothing() {
    let rig = Rig::new().await;
    for kind in SIX {
        for from in [
            None,
            Some("null"),
            Some(""),
            Some("http://industry.example"),
            Some("http://acme-host.example"),
            Some("https://chat.example"),
            Some("http://chat.example:81"),
            Some("http://chat.example.org"),
            Some("http://chat.example, http://chat.example"),
        ] {
            let mut request = from_page(kind, BODY);
            request.headers_mut().remove(ORIGIN);
            if let Some(from) = from {
                let from = HeaderValue::from_static(from);
                request.headers_mut().insert(ORIGIN, from);
            }
            let got = refusal(rig.press(kind, request).await).await;
            let want = (403, "press from the site itself".to_owned());
            assert_eq!(got, want, "{} {from:?}", kind.0);
        }
        let mut twice = from_page(kind, BODY);
        let other = HeaderValue::from_static("http://other.example");
        twice.headers_mut().append(ORIGIN, other);
        assert_eq!(refusal(rig.press(kind, twice).await).await.0, 403);
        for sent_as in [
            "",
            "text/plain",
            "application/x-www-form-urlencoded",
            "multipart/form-data; boundary=x",
            "text/plain; application/json",
            "application/jsonp",
        ] {
            let mut request = from_page(kind, BODY);
            request.headers_mut().remove(CONTENT_TYPE);
            if !sent_as.is_empty() {
                let sent_as = HeaderValue::from_static(sent_as);
                request.headers_mut().insert(CONTENT_TYPE, sent_as);
            }
            if kind == CONTROL {
                continue;
            }
            let got = refusal(rig.press(kind, request).await).await;
            let want = (415, "a press is sent as application/json".to_owned());
            assert_eq!(got, want, "{} {sent_as}", kind.0);
        }
    }
    assert_eq!(rig.sent(), 0);
    let mut request = from_page(SAY, BODY);
    let kind = HeaderValue::from_static("Application/JSON; charset=utf-8");
    request.headers_mut().insert(CONTENT_TYPE, kind);
    assert_eq!(rig.press(SAY, request).await.status(), StatusCode::OK);
}

/// Industry's own words, for the four that name the window. The two others are
/// asked for none.
#[tokio::test]
async fn a_press_of_the_chat_names_its_window() {
    let long = "w".repeat(65);
    for kind in SIX {
        let rig = Rig::new().await;
        for (window, why) in [
            (None, "X-Viewer is missing"),
            (Some(""), "X-Viewer is not a viewer id"),
            (Some("a b"), "X-Viewer is not a viewer id"),
            (Some(&*long), "X-Viewer is not a viewer id"),
        ] {
            let mut request = from_page(kind, BODY);
            request.headers_mut().remove(WINDOW);
            if let Some(window) = window {
                let window = HeaderValue::from_str(window).expect("a value");
                request.headers_mut().insert(WINDOW, window);
            }
            let answer = rig.press(kind, request).await;
            if kind.3 {
                assert_eq!(refusal(answer).await, (400, why.to_owned()), "{}", kind.0);
            } else {
                assert_eq!(answer.status(), StatusCode::OK, "{}", kind.0);
            }
        }
        assert_eq!(rig.sent(), if kind.3 { 0 } else { 4 }, "{}", kind.0);
    }
}

/// An id as long as a window's may be is one.
#[tokio::test]
async fn the_longest_id_of_a_window_is_one() {
    let rig = Rig::new().await;
    let mut request = from_page(SAY, BODY);
    let longest = HeaderValue::from_str(&"w".repeat(64)).expect("a value");
    request.headers_mut().insert(WINDOW, longest);
    assert_eq!(rig.press(SAY, request).await.status(), StatusCode::OK);
}

/// What came of a press is told as it is known: as nothing done only where that
/// is so. And whatever came back, it went out once.
#[tokio::test]
async fn what_came_of_a_press_is_told_as_it_is_known() {
    let problem = "application/problem+json";
    let words = |status: u16| {
        format!("{{ \"title\":\"<b>Not</b> now.\",  \"status\": {status}, \"more\": 1.50 }}")
    };
    let locked = r#"{ "title":"Taken.", "status":423, "holder": "Viewer 2" }"#;
    let echo = format!("{{\"title\":\"Not now.\",\"status\":403,\"detail\":\"{HANDLE}\"}}");
    for kind in SIX {
        let rig = Rig::new().await;
        // As industry wrote it, also with a status that this press never has.
        for status in [400, 403, 404, 409, 413, 429, 503, 500, 502, 504] {
            let before = rig.sent();
            let answer = Answer::bytes(status, problem, words(status)).odd();
            rig.fake.record("POST", kind.1, answer);
            let got = read(rig.press(kind, from_page(kind, BODY)).await).await;
            assert_eq!(got, (status, words(status)), "{}", kind.0);
            assert_eq!(rig.sent(), before + 1, "{} {status}", kind.0);
        }
        let answer = Answer::bytes(423, problem, locked).odd();
        rig.fake.record("POST", kind.1, answer);
        let got = read(rig.press(kind, from_page(kind, BODY)).await).await;
        assert_eq!(got, (423, locked.to_owned()), "{}", kind.0);
        // In the program's words, since industry's are none to show.
        let half = Answer::bytes(200, "application/json", "{\"ok\"").broken_off();
        let unshown = r#"{"title":"one\ntwo","status":503}"#;
        for (answer, status, title) in [
            (Answer::bytes(403, problem, echo.clone()), 403, REFUSED),
            (Answer::bytes(404, "text/html", "<p>x</p>"), 404, REFUSED),
            (Answer::bytes(409, problem, "{"), 409, REFUSED),
            (Answer::bytes(503, problem, unshown), 503, REFUSED),
            (Answer::bytes(503, "text/html", "<p>x</p>"), 504, NOT_KNOWN),
            (Answer::bytes(503, problem, "{}"), 504, NOT_KNOWN),
            (Answer::bytes(502, "text/plain", "x"), 504, NOT_KNOWN),
            (Answer::bytes(200, "text/html", "<p>x</p>"), 504, NOT_KNOWN),
            (Answer::bytes(202, "application/json", "{}"), 504, NOT_KNOWN),
            (Answer::bytes(303, "text/plain", ""), 504, NOT_KNOWN),
            (Answer::never().cut_off(), 504, NOT_KNOWN),
            (half, 504, NOT_KNOWN),
        ] {
            let before = rig.sent();
            let said = format!("{} {answer:?}", kind.0);
            rig.fake.record("POST", kind.1, answer.odd());
            let got = refusal(rig.press(kind, from_page(kind, BODY)).await).await;
            assert_eq!(got, (status, title.to_owned()), "{said}");
            assert_eq!(rig.sent(), before + 1, "{said}");
        }
        assert!(rig.session().is_some(), "{}: the sign-in is over", kind.0);
        let Rig {
            fake,
            state,
            auth,
            cookie,
        } = rig;
        fake.stop();
        let fake = FakeIndustry::start().await.expect("another");
        let gone = Rig {
            fake,
            state,
            auth,
            cookie,
        };
        let got = refusal(gone.press(kind, from_page(kind, BODY)).await).await;
        assert_eq!(got, (503, NOT_REACHED.to_owned()), "{}", kind.0);
    }
}

/// A key too long for industry is not sent, and the page is told so.
#[tokio::test]
async fn what_cannot_be_sent_did_nothing() {
    let rig = Rig::new().await;
    let body = json!({"text": "a word", "key": "k".repeat(201)}).to_string();
    let got = refusal(rig.press(SAY, from_page(SAY, body)).await).await;
    assert_eq!(got, (400, NOT_SENT.to_owned()));
    assert_eq!(rig.sent(), 0);
}

#[tokio::test]
async fn a_body_has_its_most_bytes() {
    let rig = Rig::new().await;
    for kind in [MILESTONE, ACT, SAY, WAIT, MOVE] {
        let before = rig.sent();
        let whole = from_page(kind, " ".repeat(kind.2));
        assert_eq!(rig.press(kind, whole).await.status(), StatusCode::OK);
        let too_big = (413, "the request is too big".to_owned());
        let over = from_page(kind, " ".repeat(kind.2 + 1));
        assert_eq!(refusal(rig.press(kind, over).await).await, too_big);
        // By its own word it is refused before any of it is there.
        let (_open, body) = mpsc::channel(1);
        let mut declared = from_page(kind, axum::body::Body::new(Sse(body)));
        let length = HeaderValue::from(kind.2 as u64 + 1);
        declared.headers_mut().insert(CONTENT_LENGTH, length);
        let answer = tokio::time::timeout(Duration::from_secs(5), rig.press(kind, declared));
        let answer = answer.await.expect("it waits for the body");
        assert_eq!(refusal(answer).await, too_big);
        assert_eq!(rig.sent(), before + 1, "{}", kind.0);
    }
    let mut full = from_page(CONTROL, "");
    *full.body_mut() = axum::body::Body::from("{}");
    assert_eq!(refusal(rig.press(CONTROL, full).await).await.0, 413);
}

const TOO_LATE: &str =
    "This did not arrive whole in time, and nothing was done with it. Send it again.";

/// A body that does not come ends the press after ten seconds, and not before.
#[tokio::test]
async fn a_body_that_does_not_come_is_not_waited_for() {
    let rig = Rig::new().await;
    tokio::time::pause();
    let begun = tokio::time::Instant::now();
    let (open, body) = mpsc::channel(1);
    let half = Bytes::from_static(b"{\"text\":");
    open.send(half).await.expect("it is read");
    let request = from_page(SAY, axum::body::Body::new(Sse(body)));
    let got = refusal(rig.press(SAY, request).await).await;
    assert_eq!(got, (400, TOO_LATE.to_owned()));
    let waited = begun.elapsed();
    assert!((10..12).contains(&waited.as_secs()), "{waited:?}");
    assert_eq!(rig.sent(), 0);
}

/// Four presses of a login are under way at once, whatever their kinds, with an
/// id and without, and also when their browser has gone. The fifth does nothing and says so before its
/// body is there, and there is a place again once industry has answered.
#[tokio::test]
async fn a_login_has_four_presses_under_way() {
    let rig = Arc::new(Rig::new().await);
    let (_open, body) = mpsc::channel(1);
    let slow = from_page(MILESTONE, axum::body::Body::new(Sse(body)));
    let mut under = Vec::new();
    let of = Arc::clone(&rig);
    under.push(tokio::spawn(async move { of.press(MILESTONE, slow).await }));
    for kind in [SAY, ACT, CONTROL] {
        let ok = Answer::json(&json!({"ok": true})).after(Duration::from_secs(1));
        rig.fake.record("POST", kind.1, ok);
        let request = match kind {
            SAY => numbered(&rig, SAY, 1, BODY),
            _ => from_page(kind, BODY),
        };
        let of = Arc::clone(&rig);
        under.push(tokio::spawn(async move { of.press(kind, request).await }));
    }
    rig.has_sent(3).await;
    for task in &under[1..] {
        task.abort();
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    let full = async || {
        let (_open, body) = mpsc::channel(1);
        let request = from_page(WAIT, axum::body::Body::new(Sse(body)));
        let answer = tokio::time::timeout(Duration::from_millis(300), rig.press(WAIT, request));
        refusal(answer.await.expect("it waits")).await
    };
    let why = "Too many of your presses are still under way. Nothing was done.";
    assert_eq!(full().await, (429, why.to_owned()));
    assert_eq!(rig.sent(), 3);
    // The one whose body never came gives its place back by going.
    under[0].abort();
    tokio::time::sleep(Duration::from_millis(50)).await;
    let done = rig.press(WAIT, from_page(WAIT, BODY)).await;
    assert_eq!(done.status(), StatusCode::OK);
    tokio::time::sleep(Duration::from_millis(1200)).await;
    for _ in 0..5 {
        let done = rig.press(WAIT, from_page(WAIT, BODY)).await;
        assert_eq!(done.status(), StatusCode::OK);
    }
}

/// A browser that opens many presses without an id has four of them under way:
/// the rest is refused at once, and industry hears of none of those.
#[tokio::test]
async fn presses_without_an_id_are_counted() {
    let rig = Arc::new(Rig::new().await);
    let ok = Answer::json(&json!({"ok": true})).after(Duration::from_secs(1));
    rig.fake.record("POST", ACT.1, ok);
    let all = (0..40).map(|_| rig.press(ACT, from_page(ACT, BODY)));
    let all = futures_util::future::join_all(all).await;
    let of = |status| all.iter().filter(|a| a.status() == status).count();
    let (done, full) = (of(StatusCode::OK), of(StatusCode::TOO_MANY_REQUESTS));
    assert_eq!((done, full, rig.sent()), (4, 36, 4));
}

/// The body of a press is let go once industry has answered, also where the
/// press's id is kept.
#[tokio::test]
async fn the_body_of_a_press_is_not_kept_after_its_answer() {
    struct Seen {
        _held: Arc<()>,
    }
    impl AsRef<[u8]> for Seen {
        fn as_ref(&self) -> &[u8] {
            BODY.as_bytes()
        }
    }
    let rig = Rig::new().await;
    let held = Arc::new(());
    for n in 0..2 {
        let body = Bytes::from_owner(Seen {
            _held: Arc::clone(&held),
        });
        let request = if n == 0 {
            from_page(ACT, body)
        } else {
            numbered(&rig, ACT, n, body)
        };
        assert_eq!(Arc::strong_count(&held), 2);
        let answer = rig.press(ACT, request).await;
        assert_eq!(answer.status(), StatusCode::OK);
        assert_eq!(Arc::strong_count(&held), 1, "{n}");
    }
}

/// One that is sent again and finds no place is not told that nothing was done.
/// The listener asks [`unless_sent`] for each answer.
#[tokio::test]
async fn a_press_sent_again_with_no_place_is_not_known() {
    let rig = Arc::new(Rig::new().await);
    let ok = Answer::json(&json!({"ok": true})).after(Duration::from_secs(1));
    rig.fake.record("POST", SAY.1, ok);
    let mut under = Vec::new();
    for n in 0..4 {
        let of = Arc::clone(&rig);
        under.push(tokio::spawn(async move {
            of.press(SAY, numbered(&of, SAY, n, BODY)).await
        }));
    }
    rig.has_sent(4).await;
    for n in [1, 9] {
        let id = format!("{}-{n:032x}", rig.state.presses.run());
        let answer = rig.press(SAY, numbered(&rig, SAY, n, BODY)).await;
        assert_eq!(answer.status(), StatusCode::TOO_MANY_REQUESTS);
        let told = unless_sent(&rig.state, &id, answer).status().as_u16();
        assert_eq!(told, if n == 1 { 504 } else { 429 });
    }
    assert_eq!(rig.sent(), 4);
}

/// Industry's `signed-out` ends the login, also when the browser has gone, and
/// no press goes out for it from then on.
#[tokio::test]
async fn a_sign_in_that_is_over_presses_nothing_more() {
    let out = Answer::problem(401, "signed-out", "Sign in again.");
    for kind in SIX {
        for gone in [false, true] {
            let rig = Arc::new(Rig::new().await);
            let answer = out.clone().after(Duration::from_millis(100));
            rig.fake.record("POST", kind.1, answer);
            let of = Arc::clone(&rig);
            let task = tokio::spawn(async move { of.press(kind, from_page(kind, BODY)).await });
            if gone {
                rig.has_sent(1).await;
                task.abort();
                assert!(task.await.is_err());
                for _ in 0..500 {
                    if rig.session().is_none() {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            } else {
                let got = refusal(task.await.expect("an answer")).await;
                assert_eq!(got, (401, "sign in first".to_owned()), "{}", kind.0);
            }
            assert!(rig.session().is_none(), "{}: gone {gone}", kind.0);
            let got = refusal(rig.press(kind, from_page(kind, BODY)).await).await;
            assert_eq!(got, (401, "sign in first".to_owned()), "{}", kind.0);
            assert_eq!(rig.sent(), 1, "{}", kind.0);
        }
    }
}

/// A call that ends with no word of its own is not known.
#[tokio::test]
async fn a_call_that_breaks_is_not_known() {
    let rig = Rig::new().await;
    let mut request = numbered(&rig, SAY, 1, BODY);
    let asked = Asked {
        state: &rig.state,
        site: &Site::Chat,
        handler: Handler::Say,
        session: rig.session(),
        request: &mut request,
    };
    let takes = Takes {
        body: PRESS_BODY_MAX,
        time: PRESS_TIME,
        window: true,
    };
    let send = |_, _, _| async move { panic!("made up") };
    let got = refusal(press(asked, "acme", takes, send).await).await;
    assert_eq!(got, (504, NOT_KNOWN.to_owned()));
    let got = refusal(rig.press(SAY, numbered(&rig, SAY, 1, BODY)).await).await;
    assert_eq!(got, (504, NOT_KNOWN.to_owned()));
    assert_eq!(rig.sent(), 0);
}

/// [`from_page`] as the press `n` of a page of this run.
fn numbered(rig: &Rig, kind: Kind, n: usize, body: impl Into<axum::body::Body>) -> Request {
    let mut request = from_page(kind, body);
    let id = format!("{}-{n:032x}", rig.state.presses.run());
    let id = HeaderValue::from_str(&id).expect("a value");
    request.headers_mut().insert(PRESS_HEADER, id);
    request
}

/// The same request twice at once, and once more after: one call, and the same
/// answer for all three, whatever it is.
#[tokio::test]
async fn a_press_that_comes_again_is_told_the_first_one_s_answer() {
    let late = Duration::from_millis(200);
    let done = r#"{ "ok":true,  "more": 1.50 }"#;
    let taken = "Another question waits.";
    for kind in SIX {
        // Not every press has each of these.
        for (answer, status) in [
            (Answer::bytes(200, "application/json", done), 200),
            (Answer::problem(409, "conflict", taken).odd(), 409),
            (Answer::problem(503, "unavailable", "Not now.").odd(), 503),
            (Answer::never().cut_off(), 504),
        ] {
            let rig = Rig::new().await;
            rig.fake.record("POST", kind.1, answer.after(late));
            let press = || rig.press(kind, numbered(&rig, kind, 1, BODY));
            let (one, two) = tokio::join!(press(), press());
            // Industry would refuse it by now.
            let gone = Answer::problem(409, "conflict", "That was done.").odd();
            rig.fake.record("POST", kind.1, gone);
            let (one, two, three) = (read(one).await, read(two).await, read(press().await).await);
            assert_eq!(one.0, status, "{}", kind.0);
            assert_eq!((&two, &three), (&one, &one), "{}", kind.0);
            assert_eq!(rig.sent(), 1, "{} {status}", kind.0);
            // The next press is another one.
            let next = rig.press(kind, numbered(&rig, kind, 2, BODY)).await;
            assert_eq!(next.status(), 409);
            assert_eq!(rig.sent(), 2);
        }
    }
}

/// The browser let go of the first request, and the second hears how it ended.
#[tokio::test]
async fn a_press_whose_browser_went_is_told_when_it_comes_again() {
    for kind in SIX {
        let rig = Arc::new(Rig::new().await);
        let late = Answer::json(&json!({"ok": "first"})).after(Duration::from_millis(300));
        rig.fake.record("POST", kind.1, late);
        let of = Arc::clone(&rig);
        let task = tokio::spawn(async move {
            let request = numbered(&of, kind, 1, BODY);
            of.press(kind, request).await
        });
        rig.has_sent(1).await;
        task.abort();
        assert!(task.await.is_err());
        let got = read(rig.press(kind, numbered(&rig, kind, 1, BODY)).await).await;
        let first = json!({"ok": "first"}).to_string();
        assert_eq!(got, (200, first), "{}", kind.0);
        assert_eq!(rig.sent(), 1, "{}", kind.0);
    }
}

/// With another body or to another address the id is refused. For another person,
/// and for another sign-in of the same one, it is not known: nobody gets an
/// answer that is not theirs, and no call goes out.
#[tokio::test]
async fn an_id_is_held_to_its_sign_in_its_address_and_its_body() {
    // Two paths of one length, so that it is not the length that tells them apart.
    let at = |rig: &Rig, path: &str, body: &'static str| {
        let mut request = numbered(rig, SAY, 1, body);
        *request.uri_mut() = path.parse().expect("a path");
        request
    };
    let mut rig = Rig::new().await;
    let first = rig.press(SAY, at(&rig, "/api/acme/say", BODY)).await;
    assert_eq!(first.status(), StatusCode::OK);
    let other = (400, OTHER_PRESS.to_owned());
    let body = rig.press(SAY, at(&rig, "/api/acme/say", "{}")).await;
    assert_eq!(refusal(body).await, other);
    let request = at(&rig, "/api/beta/say", BODY);
    assert_eq!(refusal(rig.press(SAY, request).await).await, other);
    // The same path on another site is another address, as two hosts' tickets are.
    let mut request = at(&rig, "/api/acme/say", BODY);
    let origin = HeaderValue::from_static("http://industry.example");
    request.headers_mut().insert("origin", origin);
    let asked = Asked {
        state: &rig.state,
        site: &Site::Landing,
        handler: Handler::Say,
        session: rig.session(),
        request: &mut request,
    };
    let takes = Takes {
        body: PRESS_BODY_MAX,
        time: PRESS_TIME,
        window: true,
    };
    let send = |_, _, _| async move { panic!("a second call") };
    assert_eq!(
        refusal(press(asked, "acme", takes, send).await).await,
        other
    );
    let first = rig.cookie.clone();
    for (login, handle) in [("person-1", "b"), ("person-2", "c")] {
        rig.signs_in(login, &handle.repeat(64));
        let got = refusal(rig.press(SAY, at(&rig, "/api/acme/say", BODY)).await).await;
        assert_eq!(got, (504, NOT_KNOWN.to_owned()), "{login}");
    }
    rig.cookie = first;
    let again = rig.press(SAY, at(&rig, "/api/acme/say", BODY)).await;
    assert_eq!(again.status(), StatusCode::OK);
    assert_eq!(rig.sent(), 1);
}

/// A page with no mark gives no id: each request is a press.
#[tokio::test]
async fn a_press_without_an_id_is_taken_as_before() {
    let rig = Rig::new().await;
    for n in 1..3 {
        let answer = rig.press(SAY, from_page(SAY, BODY)).await;
        assert_eq!(answer.status(), StatusCode::OK);
        assert_eq!(rig.sent(), n);
    }
}

/// With as many presses under way as a login may have ids, the next is not made,
/// and is told so: it did not go out, so that is known.
#[tokio::test]
async fn a_press_whose_id_has_no_place_does_nothing() {
    let rig = Rig::new().await;
    let person = rig.session().expect("a session").person;
    let id = |n: usize| format!("{}-{n:032x}", rig.state.presses.run());
    let mut open = Vec::new();
    while let Begun::First(first) = rig.state.presses.begin(id(open.len()), &person, "/", b"") {
        open.push(first);
    }
    let answer = rig.press(SAY, numbered(&rig, SAY, 9999, BODY)).await;
    let told = refusal(unless_sent(&rig.state, &id(9999), answer)).await;
    assert_eq!(told, (429, TOO_MANY.to_owned()));
    assert_eq!(rig.sent(), 0);
    open.pop();
    let answer = rig.press(SAY, numbered(&rig, SAY, 9999, BODY)).await;
    assert_eq!(answer.status(), StatusCode::OK);
}

/// Each page that presses has the mark, also one that is drawn with no bar.
#[tokio::test]
async fn every_page_that_presses_has_the_mark_of_the_run() {
    use tehas_interface_pages::pages;
    let rig = Rig::new().await;
    let bar = pages::Shell::bar(Some("person-1"), Vec::new());
    let mark = format!("<html data-run=\"{}\"", rig.state.presses.run());
    for shell in [None, Some(&bar)] {
        for html in [
            pages::milestones("acme", None, shell),
            pages::ticket("acme", 7, Some("person-1"), shell),
            pages::chat(Some("person-1"), shell),
            pages::room(shell),
        ] {
            let page = crate::web::page_under(&rig.state, "", html.clone());
            let page = page.into_body().collect().await.expect("a page").to_bytes();
            let page = String::from_utf8(page.to_vec()).expect("text");
            assert_eq!(page.matches("data-run").count(), 1, "{page}");
            assert_eq!(page.replacen(&mark, "<html", 1), html);
        }
    }
}
