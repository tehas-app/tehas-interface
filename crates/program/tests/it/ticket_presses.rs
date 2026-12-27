//! What is pressed on a ticket's page, an act or a text for the logbook, on the
//! three sites that have the page, over a fake industry
//! (tehas-app/tehas-interface#108). `press.rs` beside this one has what every
//! press has to pass, and the unit tests of `web/press.rs` each answer.

use std::time::Duration;

use serde_json::{Value, json};
use tehas_interface_fake_industry::{Answer, Frame};
use tehas_interface_inside::ACT_BODY_MAX;
use tehas_interface_model::ISSUE_MAX;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::sessions::{Got, answer_on, ask_with, hold_refusal};
use super::through_industry::{BETA_HOST, CHAT, HOST, LANDING, Run, handle, signed_out};

/// Each site with where its page sends a press.
const SITES: [(&str, &str); 3] = [
    (LANDING, "/api/acme/ticket/42/act"),
    (CHAT, "/api/acme/ticket/42/act"),
    (HOST, "/api/ticket/42/act"),
];
const CALL: &str = "/v1/f/acme/ticket/42/act";

/// A press of each form that the page writes. The spaces and the field `later`
/// are not the page's own: each body goes on as it was written.
const PRESSES: [&str; 8] = [
    r#"{"kind":"start"}"#,
    r#"{"kind":"hold", "reason":"Waits for a word \u2013 yours"}"#,
    r#"{"issue":42,"choice":"option:2","by":"person-1","question":7}"#,
    r#"{"issue":42,"choice":"retry","by":"person-1", "question":8, "later":1.50}"#,
    r#"{"kind":"reply","text":"Take the \"second\" way.\nThen ask again.","question":7}"#,
    r#"{ "question":7, "text":"  Yes. ", "kind":"reply" }"#,
    r#"{"kind":"log","text":"A note for the logbook.","key":"log-00112233445566778899aabbccddeeff"}"#,
    r#"{"key":" log-1 ","text":"One\r\nTwo","kind":"log"}"#,
];
const REPLY: &str = PRESSES[4];
const NOTE: &str = PRESSES[6];

/// The program with the ticket pages of acme and none of beta, and person-1
/// signed in on each site, in the order of [`SITES`].
async fn start() -> (Run, [String; 3]) {
    let run = Run::with(&["acme"]).await;
    let known = json!({
        "factories": ["acme", "beta"],
        "repos": {"acme": "example/acme", "beta": "example/beta"},
        "endpoints": [],
    });
    run.fake().record("GET", "/v1/known", Answer::json(&known));
    run.fake().record_presses("acme", 42);
    run.signs_in("person-1", &handle('a'));
    let landing = run.sign_in(LANDING).await;
    let chat = run.session_on(CHAT, &landing).await;
    let host = run.session_on(HOST, &landing).await;
    (run, [landing, chat, host])
}

/// Presses `body` as the page at `path` of `site` does, but from `origin` and as
/// `kind`.
async fn sent(
    run: &Run,
    (site, path): (&str, &str),
    cookie: &str,
    (origin, kind): (&str, &str),
    body: &str,
) -> Got {
    let with = [
        ("cookie", cookie),
        ("origin", origin),
        ("content-type", kind),
        ("x-industry-login", "person-1"),
    ];
    ask_with(run.port, (site, "POST", path), &with, body).await
}

async fn press(run: &Run, at: (&str, &str), cookie: &str, body: &str) -> Got {
    let origin = format!("http://{}", at.0);
    sent(run, at, cookie, (&origin, "application/json"), body).await
}

fn pressed(run: &Run) -> usize {
    run.fake().arrived("POST", CALL)
}

/// Each form of press goes out once, as the page wrote it, with its question or
/// its key, for the person, and nothing is asked of industry beside it. The
/// answer is industry's own.
#[tokio::test]
async fn each_press_goes_to_industry_once_as_it_was_written() {
    let (run, cookies) = start().await;
    let view = r#"{ "issue":42, "parts":{"head":"<h1>\u00e4</h1>", "progress":"","chat":"","logbook":""}, "more":1.50}"#;
    let answer = Answer::bytes(200, "application/json", view);
    run.fake().record("POST", CALL, answer);
    for (at, cookie) in SITES.into_iter().zip(&cookies) {
        for body in PRESSES {
            let before = run.fake().requests().len();
            let got = press(&run, at, cookie, body).await;
            assert_eq!((got.status, got.body.as_str()), (200, view), "{at:?}");
            assert_eq!(got.header("content-type"), Some("application/json"));
            let calls = run.fake().requests().split_off(before);
            let [call] = calls.as_slice() else {
                panic!("one call: {calls:?}");
            };
            let to = (call.method.as_str(), call.path.as_str());
            assert_eq!(to, ("POST", CALL), "{at:?}");
            assert_eq!(&call.body[..], body.as_bytes(), "{at:?}");
            let person = handle('a');
            assert_eq!(call.header("x-industry-person"), Some(person.as_str()));
            assert_eq!(call.header("x-industry-viewer"), None);
        }
    }
    run.stop().await;
}

/// The longest text the logbook takes, each character in JSON's longest form,
/// goes out whole. One byte more is refused here, with nothing sent.
#[tokio::test]
async fn the_longest_text_for_the_logbook_goes_out() {
    let (run, cookies) = start().await;
    let text = r"\ud83d\ude00".repeat(60_000);
    let body = format!(r#"{{"kind":"log","text":"{text}","key":"log-1"}}"#);
    let full = format!("{body}{}", " ".repeat(ACT_BODY_MAX - body.len()));
    let over = format!("{full} ");
    for (at, cookie) in SITES.into_iter().zip(&cookies) {
        let before = pressed(&run);
        let got = press(&run, at, cookie, &full).await;
        assert_eq!(got.status, 200, "{at:?}: {}", got.body);
        let got = press(&run, at, cookie, &over).await;
        hold_refusal(&got, 413, "the request is too big");
        assert_eq!(pressed(&run), before + 1, "{at:?}");
    }
    let last = run.fake().requests().pop().expect("a call");
    assert_eq!(last.body.len(), ACT_BODY_MAX);
    run.stop().await;
}

/// What industry says of a press that it did not do, or does not know the end
/// of, is the page's as it wrote it. The page reads the status: a 409 has it
/// draw the ticket anew.
#[tokio::test]
async fn what_industry_says_of_a_press_is_the_page_s() {
    let (run, cookies) = start().await;
    for (status, title) in [
        (400, "the question is not a number"),
        (403, "Only who may read the repository sees this."),
        (409, "The page showed another question. Nothing was sent."),
        (413, "the request is too big"),
        (503, "It could not be read which question waits."),
        (502, "The press is done, but the ticket could not be shown."),
        (504, "Look at the logbook before you add it again."),
    ] {
        let words = format!(r#"{{ "title":"{title}","status":{status}, "more":1.50 }}"#);
        let answer = Answer::bytes(status, "application/problem+json", words.clone()).odd();
        run.fake().record("POST", CALL, answer);
        for (at, cookie) in SITES.into_iter().zip(&cookies) {
            for body in [REPLY, NOTE] {
                let before = pressed(&run);
                let got = press(&run, at, cookie, body).await;
                assert_eq!((got.status, &got.body), (status, &words), "{at:?}");
                hold_refusal(&got, status, title);
                assert_eq!(pressed(&run), before + 1, "{at:?} {status}");
            }
        }
    }
    run.stop().await;
}

/// A press whose answer is lost is not sent again here, a text with a key
/// neither. When the person presses the same text again, its key goes out
/// again, and industry knows it by that.
#[tokio::test]
async fn a_press_whose_answer_is_lost_is_sent_once() {
    let (run, cookies) = start().await;
    let why = "It is not known whether this was done. Look before you press again.";
    for (at, cookie) in SITES.into_iter().zip(&cookies) {
        for body in [REPLY, NOTE] {
            let before = pressed(&run);
            run.fake().record("POST", CALL, Answer::never().cut_off());
            let got = press(&run, at, cookie, body).await;
            hold_refusal(&got, 504, why);
            tokio::time::sleep(Duration::from_millis(100)).await;
            assert_eq!(pressed(&run), before + 1, "{at:?}");
            run.fake().record_presses("acme", 42);
            assert_eq!(press(&run, at, cookie, body).await.status, 200);
            let calls = run.fake().requests();
            let sent: Vec<_> = calls.iter().filter(|c| c.path == CALL).collect();
            let [.., first, second] = sent.as_slice() else {
                panic!("two presses: {sent:?}");
            };
            assert_eq!(first.body, second.body, "{at:?}");
        }
    }
    run.stop().await;
}

/// A press comes from the page's own site, as JSON, and for the person the
/// page was drawn for: from no other site, one of ours among them.
#[tokio::test]
async fn another_website_cannot_press_on_a_ticket() {
    let (run, cookies) = start().await;
    let before = run.fake().requests().len();
    for (at, cookie) in SITES.into_iter().zip(&cookies) {
        let own = format!("http://{}", at.0);
        let ours = [LANDING, CHAT, HOST, "acme.example", "green-view.example"];
        let ours = ours.map(|host| format!("http://{host}"));
        let others = ["null", "https://other.example"].map(str::to_owned);
        // The page's own host by the other scheme is another site too.
        let scheme = [format!("https://{}", at.0)];
        for origin in ours
            .iter()
            .chain(&others)
            .chain(&scheme)
            .filter(|o| **o != own)
        {
            let from = (origin.as_str(), "application/json");
            let got = sent(&run, at, cookie, from, REPLY).await;
            hold_refusal(&got, 403, "press from the site itself");
        }
        for kind in ["text/plain", "application/x-www-form-urlencoded"] {
            let got = sent(&run, at, cookie, (&own, kind), NOTE).await;
            hold_refusal(&got, 415, "a press is sent as application/json");
        }
        let with = [
            ("cookie", cookie.as_str()),
            ("origin", &own),
            ("content-type", "application/json"),
            ("x-industry-login", "person-2"),
        ];
        let got = ask_with(run.port, (at.0, "POST", at.1), &with, NOTE).await;
        assert_eq!(got.status, 409, "{at:?}: {}", got.body);
    }
    assert_eq!(run.fake().requests().len(), before);
    run.stop().await;
}

/// The session of a person that ends while the text is on its way posts
/// nothing.
#[tokio::test]
async fn nothing_goes_out_for_a_session_that_ends_on_the_way() {
    for (i, at) in SITES.into_iter().enumerate() {
        let (run, cookies) = start().await;
        let mut stream = TcpStream::connect(("127.0.0.1", run.port)).await.unwrap();
        let (first, rest) = NOTE.split_at(20);
        let head = format!(
            "POST {path} HTTP/1.1\r\nHost: {site}\r\nConnection: close\r\ncookie: {cookie}\r\n\
             origin: http://{site}\r\ncontent-type: application/json\r\n\
             x-industry-login: person-1\r\ncontent-length: {length}\r\n\r\n{first}",
            path = at.1,
            site = at.0,
            cookie = cookies[i],
            length = NOTE.len(),
        );
        stream.write_all(head.as_bytes()).await.unwrap();
        // The program has let it in and reads on.
        tokio::time::sleep(Duration::from_millis(200)).await;
        run.sign_out(LANDING, &cookies[0]).await;
        stream.write_all(rest.as_bytes()).await.unwrap();
        hold_refusal(&answer_on(stream).await, 401, "sign in first");
        let got = press(&run, at, &cookies[i], NOTE).await;
        hold_refusal(&got, 401, "sign in first");
        assert_eq!(pressed(&run), 0, "{at:?}");
        run.stop().await;
    }
}

/// Industry's `signed-out` ends the login on every site, wherever it was
/// pressed.
#[tokio::test]
async fn a_press_that_hears_signed_out_ends_the_login() {
    for (i, at) in SITES.into_iter().enumerate() {
        let (run, cookies) = start().await;
        run.fake().record("POST", CALL, signed_out());
        let got = press(&run, at, &cookies[i], REPLY).await;
        hold_refusal(&got, 401, "sign in first");
        for ((site, _), cookie) in SITES.into_iter().zip(&cookies) {
            assert!(!run.is_in(site, cookie).await, "{at:?}: {site}");
        }
        assert_eq!(pressed(&run), 1, "{at:?}");
        run.stop().await;
    }
}

/// A press goes to the factory and the ticket of its address: a second factory
/// on the sites that name one, a host site's own whichever is the first of the
/// program, and the longest number a ticket has. The page of one factory's host
/// site cannot press on another's.
#[tokio::test]
async fn a_press_goes_to_the_factory_and_the_ticket_of_its_address() {
    let run = Run::with(&["beta", "acme"]).await;
    run.signs_in("person-1", &handle('a'));
    run.fake().record_presses("acme", ISSUE_MAX);
    run.fake().record_presses("beta", ISSUE_MAX);
    let landing = run.sign_in(LANDING).await;
    let chat = run.session_on(CHAT, &landing).await;
    let host = run.session_on(HOST, &landing).await;
    let beta = run.session_on(BETA_HOST, &landing).await;
    for (site, cookie, named, own) in [
        (LANDING, &landing, "/acme", "acme"),
        (LANDING, &landing, "/beta", "beta"),
        (CHAT, &chat, "/acme", "acme"),
        (CHAT, &chat, "/beta", "beta"),
        (HOST, &host, "", "acme"),
        (BETA_HOST, &beta, "", "beta"),
    ] {
        let path = format!("/api{named}/ticket/{ISSUE_MAX}/act");
        let before = run.fake().requests().len();
        let got = press(&run, (site, &path), cookie, REPLY).await;
        assert_eq!(got.status, 200, "{site}{path}: {}", got.body);
        let calls = run.fake().requests().split_off(before);
        let paths: Vec<&str> = calls.iter().map(|call| call.path.as_str()).collect();
        let call = format!("/v1/f/{own}/ticket/{ISSUE_MAX}/act");
        assert_eq!(paths, [call.as_str()], "{site}{path}");
    }
    let before = run.fake().requests().len();
    let path = format!("/api/ticket/{ISSUE_MAX}/act");
    for (site, cookie, other) in [(HOST, &host, BETA_HOST), (BETA_HOST, &beta, HOST)] {
        let from = (&*format!("http://{other}"), "application/json");
        let got = sent(&run, (site, &path), cookie, from, REPLY).await;
        hold_refusal(&got, 403, "press from the site itself");
    }
    assert_eq!(run.fake().requests().len(), before);
    run.stop().await;
}

/// The log of presses: a line for each whose end is not known, with the call and
/// the status, and in no line anything of the request, of the text, of the
/// person or of what industry said, whether it did the press, refused it, failed
/// or gave no answer. This test runs itself once more, to read what the program
/// writes; it says there which cookies it had.
#[tokio::test]
async fn the_log_of_a_press_has_no_cookie_no_text_and_no_sentence() {
    const INNER: &str = "TEHAS_INTERFACE_TEST_LOG";
    const SAID: &str = "a sentence of industry's";
    const TEXT: &str = "words for the logbook";
    const KEY: &str = "log-of-the-test";
    const ID: &str = "0123456789abcdef";
    if std::env::var_os(INNER).is_none() {
        let me = std::env::current_exe().expect("this test's program");
        let name = "ticket_presses::the_log_of_a_press_has_no_cookie_no_text_and_no_sentence";
        let mut again = std::process::Command::new(me);
        again.args(["--exact", name, "--nocapture"]).env(INNER, "1");
        let out = again.output().expect("it does not run");
        let log = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{log}");
        assert_eq!(
            log.matches("not known whether it was done").count(),
            9,
            "{log}"
        );
        let told = String::from_utf8_lossy(&out.stdout);
        let cookies = told.lines().filter_map(|line| line.split_once("cookie: "));
        let cookies: Vec<&str> = cookies.map(|(_, cookie)| cookie).collect();
        assert_eq!(cookies.len(), 3, "{told}");
        let values = cookies.iter().filter_map(|c| c.split_once('='));
        let person = handle('a');
        let sent = [TEXT, KEY, SAID, ID, "person-1", &person, "application/json"];
        for hush in values.map(|(_, value)| value).chain(sent) {
            assert!(
                !hush.is_empty() && !log.contains(hush),
                "{hush} is in: {log}"
            );
        }
        return;
    }
    let (run, cookies) = start().await;
    let body = format!(r#"{{"kind":"log","text":"{TEXT}","key":"{KEY}"}}"#);
    for (at, cookie) in SITES.into_iter().zip(&cookies) {
        println!("\ncookie: {cookie}");
        for answer in [
            Answer::json(&json!({"parts": {"logbook": SAID}})),
            Answer::problem(403, "not-a-reader", SAID),
            Answer::problem(409, "conflict", SAID),
            Answer::problem(502, "bad-gateway", SAID),
            Answer::bytes(500, "text/plain", SAID).odd(),
            Answer::json(&json!({"parts": {"logbook": SAID}})).cut_off(),
        ] {
            run.fake().record("POST", CALL, answer);
            press(&run, at, cookie, &body).await;
        }
        // One that names itself, and is refused for its name.
        let own = format!("http://{}", at.0);
        let with = [
            ("cookie", cookie.as_str()),
            ("origin", &own),
            ("content-type", "application/json"),
            ("x-industry-press", ID),
        ];
        ask_with(run.port, (at.0, "POST", at.1), &with, &body).await;
    }
    run.stop().await;
}

/// A number that is no ticket's is refused as the page is, and industry is not
/// asked. That a factory has no ticket pages industry says.
#[tokio::test]
async fn a_press_on_no_ticket_goes_nowhere() {
    let (run, cookies) = start().await;
    let title = "There is nothing here by that name.";
    for (at, cookie) in SITES.into_iter().zip(&cookies) {
        let before = run.fake().requests().len();
        for number in ["0", "042", "abc", "-1", "1000000000"] {
            let path = at.1.replace("42", number);
            let got = press(&run, (at.0, &path), cookie, REPLY).await;
            let why = "the issue number is not a number from 1 to 999999999";
            hold_refusal(&got, 400, why);
        }
        assert_eq!(run.fake().requests().len(), before);
        if at.0 == HOST {
            continue;
        }
        for name in ["beta", "none"] {
            let call = CALL.replace("acme", name);
            let no = Answer::problem(404, "not-found", title);
            run.fake().record("POST", &call, no);
            let before = run.fake().arrived("POST", &call);
            let path = at.1.replace("acme", name);
            let got = press(&run, (at.0, &path), cookie, REPLY).await;
            hold_refusal(&got, 404, title);
            assert_eq!(run.fake().arrived("POST", &call), before + 1);
        }
    }
    run.stop().await;
}

/// While every read hangs at industry and the page follows its ticket, a press
/// goes through at once, and nothing is asked before it, not even who may read.
#[tokio::test]
async fn a_press_waits_for_no_read() {
    let (run, cookies) = start().await;
    let events = "/v1/f/acme/ticket/42/events";
    let head = Frame::Event {
        id: None,
        event: Some("head".to_owned()),
        data: "\"<p>1</p>\"".to_owned(),
    };
    let quiet = Answer::sse(&[head]).left_open();
    run.fake().record("GET", events, quiet);
    let mut open = Vec::new();
    for ((site, path), cookie) in SITES.into_iter().zip(&cookies) {
        let path = path.replace("/act", "/events");
        let mut stream = TcpStream::connect(("127.0.0.1", run.port)).await.unwrap();
        let ask = format!("GET {path} HTTP/1.1\r\nHost: {site}\r\ncookie: {cookie}\r\n\r\n");
        stream.write_all(ask.as_bytes()).await.unwrap();
        let mut head = [0; 12];
        stream.read_exact(&mut head).await.unwrap();
        assert_eq!(&head, b"HTTP/1.1 200", "{site}");
        open.push(stream);
    }
    for read in [
        "/v1/known",
        "/v1/annexes",
        "/v1/people/reads/acme",
        "/v1/f/acme/ticket/42",
    ] {
        run.fake().record("GET", read, Answer::never());
    }
    for (at, cookie) in SITES.into_iter().zip(&cookies) {
        for body in [REPLY, NOTE] {
            let before = pressed(&run);
            let got = tokio::time::timeout(Duration::from_secs(3), press(&run, at, cookie, body));
            let got = got.await.expect("the press waits behind the reads");
            assert_eq!(got.status, 200, "{at:?}: {}", got.body);
            assert_eq!(pressed(&run), before + 1, "{at:?}");
        }
    }
    drop(open);
    run.stop().await;
}

/// The browser sends a press again by itself, with the id that the page gave it:
/// each site's page has the mark for that. Industry hears of it once, and on each
/// site the second is told what the first was. The id is no other site's.
#[tokio::test]
async fn a_press_that_comes_again_is_one_call() {
    let (run, cookies) = start().await;
    for (i, (at, cookie)) in SITES.into_iter().zip(&cookies).enumerate() {
        let page = ["/f/acme/t/42", "/acme/ticket/42", "/ticket/42"][i];
        let page = run.get(at.0, page, Some(cookie)).await;
        let mark = page.body.split(" data-run=\"").nth(1).expect("a mark");
        let id = format!("{}-{:032x}", mark.split('"').next().unwrap(), i);
        let origin = format!("http://{}", at.0);
        let again = async |(site, path): (&str, &str), cookie: &str, origin: &str| {
            let with = [
                ("cookie", cookie),
                ("origin", origin),
                ("content-type", "application/json"),
                ("x-industry-login", "person-1"),
                ("x-industry-press", &id),
            ];
            ask_with(run.port, (site, "POST", path), &with, REPLY).await
        };
        let before = pressed(&run);
        let first = again(at, cookie, &origin).await;
        assert_eq!(first.status, 200, "{at:?}: {}", first.body);
        run.fake()
            .record("POST", CALL, Answer::problem(409, "conflict", "Sent."));
        let second = again(at, cookie, &origin).await;
        assert_eq!((second.status, second.body), (200, first.body), "{at:?}");
        if at.0 == LANDING {
            let got = again(SITES[1], &cookies[1], "http://chat.example").await;
            assert_eq!(got.status, 400, "{}", got.body);
        }
        assert_eq!(pressed(&run), before + 1, "{at:?}");
        run.fake().record_presses("acme", 42);
    }
    run.stop().await;
}

/// What the page itself writes into its buttons is among [`PRESSES`]: an answer
/// names its question, and the person as the view did.
#[test]
fn the_answers_pressed_here_are_the_page_s() {
    let view = json!({
        "issue": 42, "you": "person-1",
        "question": {"id": 7, "answers": [{"choice": "option:2", "label": "Second"}]},
    });
    let part = tehas_interface_pages::ticket_parts::chat(&view);
    let (_, press) = part.split_once("data-press=\"").expect("a button");
    let (press, _) = press.split_once('"').expect("its press");
    let press: Value = serde_json::from_str(&press.replace("&quot;", "\"")).expect("JSON");
    let here: Value = serde_json::from_str(PRESSES[2]).expect("JSON");
    assert_eq!(press, here);
}
