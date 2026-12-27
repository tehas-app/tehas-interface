//! What is pressed in the chat: a message, a choice on what waits, a move in the
//! queue and control, over a fake industry (tehas-app/tehas-interface#108).
//! `press.rs` beside this one has what every press has to pass, and the unit
//! tests of `web/press.rs` each answer.

use std::time::Duration;

use serde_json::json;
use tehas_interface_fake_industry::{Answer, Frame};
use tehas_interface_inside::PRESS_BODY_MAX;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::chat;
use super::sessions::{Got, ask_with, hold_refusal};
use super::through_industry::{CHAT, LANDING, Run, handle, signed_out};

const WORD: &str = r#"{"text":"Take the \"second\" way.\nThen stop.", "key":"say-1","later":1.50}"#;
/// Each press as the page writes it. The spaces are not the page's own: the body
/// goes on as it was written.
const PRESSES: [(&str, &str); 4] = [
    ("say", WORD),
    ("waits", r#"{"issue":4, "question":"Ship it\u2026?"}"#),
    ("queue", r#"{"kind":"pin","pin":{"issue":10}, "at":0}"#),
    ("control", ""),
];

/// The program with the chats of acme and beta, and person-1 on the chat's site.
async fn start() -> (Run, String) {
    let (run, cookie) = chat::start().await;
    run.fake().record_presses("acme", 7);
    (run, cookie)
}

fn call(rest: &str) -> String {
    format!("/v1/f/acme/{rest}")
}

/// Presses as the page's script does from the window `viewer`, with `more`
/// headers.
async fn press_with(
    run: &Run,
    cookie: &str,
    (rest, body): (&str, &str),
    viewer: &str,
    more: &[(&str, &str)],
) -> Got {
    let origin = format!("http://{CHAT}");
    let mut with = vec![
        ("cookie", cookie),
        ("origin", &origin),
        ("content-type", "application/json"),
        ("x-industry-login", "person-1"),
    ];
    with.extend_from_slice(more);
    if !viewer.is_empty() {
        with.push(("x-viewer", viewer));
    }
    let path = format!("/api/acme/{rest}");
    ask_with(run.port, (CHAT, "POST", &path), &with, body).await
}

async fn press(run: &Run, cookie: &str, what: (&str, &str)) -> Got {
    press_with(run, cookie, what, "w1", &[]).await
}

/// Each goes out once, for the person and from the window, as it was written, and
/// nothing is asked of industry beside it. The answer is industry's own.
#[tokio::test]
async fn each_press_goes_to_industry_once_as_it_was_written() {
    let (run, cookie) = start().await;
    let answer = r#"{ "ok":true, "holder":"Viewer 1", "order":[7], "more":1.50}"#;
    for what in PRESSES {
        let done = Answer::bytes(200, "application/json", answer);
        run.fake().record("POST", &call(what.0), done);
        let before = run.fake().requests().len();
        let got = press(&run, &cookie, what).await;
        assert_eq!((got.status, got.body.as_str()), (200, answer), "{what:?}");
        let calls = run.fake().requests().split_off(before);
        let [one] = calls.as_slice() else {
            panic!("one call: {calls:?}");
        };
        assert_eq!((&*one.method, &*one.path), ("POST", &*call(what.0)));
        assert_eq!(&one.body[..], what.1.as_bytes(), "{what:?}");
        let person = handle('a');
        assert_eq!(one.header("x-industry-person"), Some(person.as_str()));
        assert_eq!(one.header("x-industry-viewer"), Some("w1"));
        for lost in ["cookie", "x-viewer", "x-industry-login"] {
            assert_eq!(one.header(lost), None, "{what:?}");
        }
    }
    run.stop().await;
}

/// A press goes to the factory of its address, whichever that is, and to no
/// other. The other sites have no presses of the chat.
#[tokio::test]
async fn a_press_goes_to_the_factory_of_its_address() {
    let (run, cookie) = start().await;
    run.fake().record_presses("beta", 7);
    let landing = run.sign_in(LANDING).await;
    let person = [
        ("content-type", "application/json"),
        ("x-viewer", "w1"),
        ("x-industry-login", "person-1"),
    ];
    for (rest, body) in PRESSES {
        for factory in ["beta", "acme"] {
            let path = format!("/api/{factory}/{rest}");
            for (site, cookie, calls) in [(CHAT, &cookie, 1), (LANDING, &landing, 0)] {
                let origin = format!("http://{site}");
                let mut with = person.to_vec();
                with.extend([("cookie", cookie.as_str()), ("origin", &origin)]);
                let before = run.fake().requests().len();
                let got = ask_with(run.port, (site, "POST", &path), &with, body).await;
                let went = run.fake().requests().split_off(before);
                let went: Vec<_> = went.iter().map(|c| c.path.clone()).collect();
                let want = vec![format!("/v1/f/{factory}/{rest}"); calls];
                assert_eq!(went, want, "{site} {path}: {}", got.status);
                assert_eq!(got.status == 200, calls == 1, "{site} {path}");
            }
        }
    }
    run.stop().await;
}

/// Without a window, or with one that is none, nothing is sent. Nor is a press that
/// is too long, and one of another website. That a chat is not there industry says.
#[tokio::test]
async fn what_is_no_press_of_the_chat_goes_nowhere() {
    let (run, cookie) = start().await;
    let before = run.fake().requests().len();
    let long = " ".repeat(PRESS_BODY_MAX + 1);
    for (rest, body) in PRESSES {
        let got = press_with(&run, &cookie, (rest, body), "", &[]).await;
        hold_refusal(&got, 400, "X-Viewer is missing");
        for odd in ["a b", "w\u{e4}", &"w".repeat(65)] {
            let got = press_with(&run, &cookie, (rest, body), odd, &[]).await;
            hold_refusal(&got, 400, "X-Viewer is not a viewer id");
        }
        // Control has no body at all.
        let over = if body.is_empty() { "{}" } else { &long };
        let got = press(&run, &cookie, (rest, over)).await;
        hold_refusal(&got, 413, "the request is too big");
        let title = "There is nothing here by that name.";
        let no = Answer::problem(404, "not-found", title);
        let gone = format!("/v1/f/none/{rest}");
        run.fake().record("POST", &gone, no);
        let path = format!("/api/none/{rest}");
        let with = [
            ("cookie", cookie.as_str()),
            ("origin", "http://chat.example"),
            ("content-type", "application/json"),
            ("x-viewer", "w1"),
            ("x-industry-login", "person-1"),
        ];
        let got = ask_with(run.port, (CHAT, "POST", &path), &with, body).await;
        hold_refusal(&got, 404, title);
        assert_eq!(run.fake().arrived("POST", &gone), 1, "{rest}");
        let mut other = with;
        other[1].1 = "https://other.example";
        let path = format!("/api/acme/{rest}");
        let got = ask_with(run.port, (CHAT, "POST", &path), &other, body).await;
        hold_refusal(&got, 403, "press from the site itself");
    }
    assert_eq!(run.fake().requests().len(), before + PRESSES.len());
    run.stop().await;
}

/// Who has control comes to the page by name, and so does what industry says of
/// a press that it did not take, or does not know the end of.
#[tokio::test]
async fn a_press_that_is_not_taken_says_why() {
    let (run, cookie) = start().await;
    for (status, body) in [
        (
            423,
            json!({"status": 423, "title": "Viewer 3 has control of this chat.", "holder": "Viewer 3"}),
        ),
        (
            409,
            json!({"status": 409, "title": "It asks something else now."}),
        ),
        (
            403,
            json!({"status": 403, "title": "Only the labellers act here."}),
        ),
        (502, json!({"status": 502, "title": "The move is kept."})),
    ] {
        let body = body.to_string();
        for what in PRESSES {
            // Not every press has each of these.
            let answer = Answer::bytes(status, "application/problem+json", body.clone()).odd();
            run.fake().record("POST", &call(what.0), answer);
            let got = press(&run, &cookie, what).await;
            assert_eq!((got.status, &got.body), (status, &body), "{what:?}");
            assert_eq!(got.header("content-type"), Some("application/problem+json"));
        }
    }
    run.stop().await;
}

/// A lost answer is told as not known. The page's words may go again under the
/// key they had, and industry posts them once.
#[tokio::test]
async fn a_message_whose_answer_is_lost_is_posted_once() {
    let (run, cookie) = start().await;
    let look = "It is not known whether this was done. Look before you press again.";
    for what in PRESSES {
        let before = run.fake().arrived("POST", &call(what.0));
        // Done, but nobody hears of it.
        let lost = Answer::json(&json!({"ok": true})).cut_off();
        run.fake().record("POST", &call(what.0), lost);
        let got = press(&run, &cookie, what).await;
        hold_refusal(&got, 504, look);
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(run.fake().arrived("POST", &call(what.0)), before + 1);
    }
    run.fake().record_presses("acme", 7);
    let before = run.fake().messages("acme");
    for _ in 0..2 {
        assert_eq!(press(&run, &cookie, PRESSES[0]).await.status, 200);
    }
    assert!(run.fake().messages("acme") <= before + 1);
    assert_eq!(run.fake().messages("acme"), 1);
    run.stop().await;
}

/// A press that the browser sends again by itself makes no second call, from
/// whichever window it says it is.
#[tokio::test]
async fn a_press_that_comes_twice_is_one_call() {
    let (run, cookie) = start().await;
    let page = run.get(CHAT, "/chat/acme", Some(&cookie)).await;
    let mark = page.body.split("data-run=\"").nth(1).expect("the mark");
    let mark = mark.split('"').next().expect("the mark");
    for (n, what) in PRESSES.into_iter().enumerate() {
        let id = format!("{mark}-{n:032x}");
        let with = [("x-industry-press", id.as_str())];
        let first = press_with(&run, &cookie, what, "w1", &with).await;
        let again = press_with(&run, &cookie, what, "w1", &with).await;
        assert_eq!((first.status, &first.body), (200, &again.body), "{what:?}");
        assert_eq!(run.fake().arrived("POST", &call(what.0)), 1, "{what:?}");
    }
    run.stop().await;
}

/// The end of the person's sign-in at the provider ends their sessions here, and
/// a visitor has no press at all.
#[tokio::test]
async fn a_sign_in_that_is_over_presses_nothing() {
    for what in PRESSES {
        let (run, cookie) = start().await;
        run.fake().record("POST", &call(what.0), signed_out());
        let got = press(&run, &cookie, what).await;
        hold_refusal(&got, 401, "sign in first");
        assert!(!run.is_in(CHAT, &cookie).await, "{what:?}");
        let before = run.fake().arrived("POST", &call(what.0));
        for cookie in [cookie.as_str(), ""] {
            let got = press(&run, cookie, what).await;
            hold_refusal(&got, 401, "sign in first");
        }
        assert_eq!(run.fake().arrived("POST", &call(what.0)), before);
        run.stop().await;
    }
}

/// One person with twelve windows open: each has its own stream, and each press
/// is said to be of the window it came from.
#[tokio::test]
async fn twelve_windows_of_one_person_each_press_for_themselves() {
    let (run, cookie) = start().await;
    let here = Answer::sse(&[Frame::Event {
        id: None,
        event: Some("presence".to_owned()),
        data: "{}".to_owned(),
    }]);
    let events = "/v1/f/acme/events";
    run.fake().record("GET", events, here.left_open());
    let mut windows = Vec::new();
    for n in 0..12 {
        let mut s = TcpStream::connect(("127.0.0.1", run.port)).await.unwrap();
        let path = format!("/api/acme/events?viewer=w{n}&tail=9");
        let ask = format!("GET {path} HTTP/1.1\r\nHost: {CHAT}\r\nCookie: {cookie}\r\n\r\n");
        s.write_all(ask.as_bytes()).await.unwrap();
        let mut head = [0; 15];
        s.read_exact(&mut head).await.unwrap();
        assert_eq!(&head, b"HTTP/1.1 200 OK", "window {n}");
        windows.push(s);
    }
    assert_eq!(run.fake().streams(), 12);
    let before = run.fake().requests().len();
    let names: Vec<String> = (0..12).map(|n| format!("w{n}")).collect();
    for (n, name) in names.iter().enumerate() {
        let got = press_with(&run, &cookie, PRESSES[n % 4], name, &[]).await;
        assert_eq!(got.status, 200, "{name}: {}", got.body);
    }
    let calls = run.fake().requests().split_off(before).into_iter();
    let from: Vec<String> = calls
        .filter(|c| c.method == "POST")
        .map(|c| c.header("x-industry-viewer").expect("a window").to_owned())
        .collect();
    assert_eq!(from, names);
    assert_eq!(run.fake().streams(), 12, "a press ended a stream");
    drop(windows);
    run.stop().await;
}
