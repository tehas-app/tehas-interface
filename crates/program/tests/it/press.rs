//! A person's press through the listener, as the milestones page sends it
//! (tehas-app/tehas-interface#108). The unit tests of `web/press.rs` have every
//! kind of press.

use std::time::Duration;

use serde_json::json;
use tehas_interface_fake_industry::Answer;
use tehas_interface_pages::routes::{Site, core_routes};
use tehas_interface_routes::{Audience, Methods};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;

use super::sessions::{Got, answer_on, ask, ask_with, hold_refusal};
use super::through_industry::{CHAT, HOST, LANDING, Run, handle, signed_out};

const PATH: &str = "/factory/acme/milestones";
const CALL: &str = "/v1/f/acme/milestones";
/// With a space and a field that the page's own would not have: the body goes on as
/// it was written.
const BODY: &str = r#"{"version":"0.11.0", "action":"release","later":1.50}"#;
const ORIGIN: &str = "http://industry.example";

/// The program with the milestones of acme, beta without any, and the cookie of
/// person-1 on the landing site.
async fn start() -> (Run, String) {
    let run = Run::with_milestones(&["acme", "beta"], &["acme"]).await;
    run.fake().record_presses("acme", 7);
    run.signs_in("person-1", &handle('a'));
    let cookie = run.sign_in(LANDING).await;
    (run, cookie)
}

fn page<'a>(cookie: &'a str, origin: &'a str) -> [(&'a str, &'a str); 4] {
    [
        ("cookie", cookie),
        ("origin", origin),
        ("content-type", "application/json"),
        ("x-industry-login", "person-1"),
    ]
}

async fn press(run: &Run, path: &str, with: &[(&str, &str)]) -> Got {
    ask_with(run.port, (LANDING, "POST", path), with, BODY).await
}

fn pressed(run: &Run) -> usize {
    run.fake().arrived("POST", CALL)
}

#[tokio::test]
async fn a_press_on_the_milestones_goes_to_industry_once() {
    let (run, cookie) = start().await;
    let before = run.fake().requests().len();
    let got = press(&run, PATH, &page(&cookie, ORIGIN)).await;
    assert_eq!(got.status, 200, "{}", got.body);
    assert_eq!(got.body, json!({"ok": true, "said": "Done."}).to_string());
    let calls = run.fake().requests().split_off(before);
    let [call] = calls.as_slice() else {
        panic!("one call: {calls:?}");
    };
    assert_eq!(
        (call.path.as_str(), &call.body[..]),
        (CALL, BODY.as_bytes())
    );
    let person = handle('a');
    assert_eq!(call.header("x-industry-person"), Some(person.as_str()));
    for lost in ["cookie", "origin", "x-industry-login"] {
        assert_eq!(call.header(lost), None);
    }
    run.stop().await;
}

/// A managed user of an enterprise signs in, is shown by their whole login,
/// and presses: on the milestones, and a hold on a ticket.
#[tokio::test]
async fn a_managed_user_signs_in_is_shown_and_presses() {
    const MANAGED: &str = "person-1_acme";
    let (run, _) = start().await;
    run.signs_in(MANAGED, &handle('b'));
    let cookie = run.sign_in(LANDING).await;
    let shown = ask_with(run.port, (LANDING, "GET", PATH), &[("cookie", &cookie)], "").await;
    let login = format!("data-login=\"{MANAGED}\"");
    assert!(shown.body.contains(&login), "{}", shown.body);
    let mut with = page(&cookie, ORIGIN);
    with[3].1 = MANAGED;
    let hold = r#"{"kind":"hold","reason":"not yet"}"#;
    let act = ("/api/acme/ticket/7/act", "/v1/f/acme/ticket/7/act", hold);
    for (path, call, body) in [(PATH, CALL, BODY), act] {
        let got = ask_with(run.port, (LANDING, "POST", path), &with, body).await;
        assert_eq!(got.status, 200, "{path}: {}", got.body);
        let sent = run.fake().requests();
        let sent = sent.iter().rfind(|r| r.path == call).expect(call);
        assert_eq!(sent.body, body.as_bytes());
        assert_eq!(sent.header("x-industry-person"), Some(&*handle('b')));
    }
    run.stop().await;
}

/// It is not sent again when its answer is lost, and the page is told to look.
#[tokio::test]
async fn a_press_whose_answer_is_lost_is_sent_once() {
    let (run, cookie) = start().await;
    let lost = Answer::never().cut_off();
    run.fake().record("POST", CALL, lost);
    let got = press(&run, PATH, &page(&cookie, ORIGIN)).await;
    let why = "It is not known whether this was done. Look before you press again.";
    hold_refusal(&got, 504, why);
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(pressed(&run), 1);
    run.stop().await;
}

/// The browser brings the cookie with what a page of another site sends, so
/// that alone presses nothing. Neither does a press for another person.
#[tokio::test]
async fn another_website_cannot_press_for_a_person() {
    let (run, cookie) = start().await;
    let before = run.fake().requests().len();
    for origin in [
        "null",
        "https://other.example",
        "http://chat.example",
        "http://acme.example",
        "http://green-view.example",
        "https://industry.example",
    ] {
        let got = press(&run, PATH, &page(&cookie, origin)).await;
        hold_refusal(&got, 403, "press from the site itself");
    }
    let got = press(&run, PATH, &page(&cookie, ORIGIN)[..1]).await;
    hold_refusal(
        &got,
        400,
        "This press does not say whose page it is from, so nothing was posted. \
         Load the page again.",
    );
    let named = [page(&cookie, ORIGIN)[0], page(&cookie, ORIGIN)[3]];
    let got = press(&run, PATH, &named).await;
    hold_refusal(&got, 403, "press from the site itself");
    let form = [
        ("cookie", cookie.as_str()),
        ("origin", ORIGIN),
        ("content-type", "text/plain"),
        ("x-industry-login", "person-1"),
    ];
    let got = press(&run, PATH, &form).await;
    hold_refusal(&got, 415, "a press is sent as application/json");
    let mut other = page(&cookie, ORIGIN);
    other[3].1 = "person-2";
    assert_eq!(press(&run, PATH, &other).await.status, 409);
    assert_eq!(run.fake().requests().len(), before);
    run.stop().await;
}

/// Each press of every site is a 401 for who is not signed in, which the page's
/// script reads: never the sign-in's page. Industry is not asked.
#[tokio::test]
async fn a_press_wants_a_session() {
    let (run, over) = start().await;
    run.sign_out(LANDING, &over).await;
    run.hears_of(&[handle('a')]).await;
    let before = run.fake().requests().len();
    let mut asked = 0;
    for (site, host) in Site::ALL.into_iter().zip([LANDING, CHAT, HOST]) {
        for path in presses_of(site) {
            let origin = format!("http://{host}");
            for cookie in ["", over.as_str()] {
                let with = page(cookie, &origin);
                let got = ask_with(run.port, (host, "POST", &path), &with, BODY).await;
                hold_refusal(&got, 401, "sign in first");
                asked += 1;
            }
        }
    }
    // Two of the landing site, five of the chat's, one of the host's.
    assert_eq!(asked, 16);
    assert_eq!(run.fake().requests().len(), before);
    run.stop().await;
}

/// Whether the person may press is industry's to say. When it says no, each press
/// of every site ends in that refusal as industry wrote it: the program asks
/// nothing else for the person and adds nothing that it knows of the factory.
#[tokio::test]
async fn a_press_of_who_may_not_ends_in_industry_s_refusal_and_no_more() {
    let (run, landing) = start().await;
    let on = [
        landing.clone(),
        run.session_on(CHAT, &landing).await,
        run.session_on(HOST, &landing).await,
    ];
    let title = "Only who may read the repository sees this.";
    let kind = "urn:tehas:industry:not-a-reader";
    let words = format!(r#"{{ "type":"{kind}", "title":"{title}","status":403, "more":1.50 }}"#);
    for rest in [
        "milestones",
        "ticket/7/act",
        "say",
        "waits",
        "queue",
        "control",
    ] {
        let no = Answer::bytes(403, "application/problem+json", words.clone());
        run.fake().record("POST", &format!("/v1/f/acme/{rest}"), no);
    }
    let person = handle('a');
    let mut asked = 0;
    for ((site, host), cookie) in Site::ALL.into_iter().zip([LANDING, CHAT, HOST]).zip(&on) {
        for path in presses_of(site) {
            let origin = format!("http://{host}");
            let mut with = page(cookie, &origin).to_vec();
            with.push(("x-viewer", "w1"));
            let before = run.fake().requests().len();
            // Taking control has no body.
            let body = if path.ends_with("/control") { "" } else { BODY };
            let got = ask_with(run.port, (host, "POST", &path), &with, body).await;
            hold_refusal(&got, 403, title);
            assert_eq!(got.body, words, "{path}");
            let calls = run.fake().requests().split_off(before);
            let [call] = calls.as_slice() else {
                panic!("{path}: one call: {calls:?}");
            };
            assert_eq!(call.method, "POST", "{path}");
            assert_eq!(call.header("x-industry-person"), Some(person.as_str()));
            asked += 1;
        }
    }
    assert_eq!(asked, 8);
    run.stop().await;
}

/// The addresses of `site` that take a person's press, of acme and ticket 7.
pub(super) fn presses_of(site: Site) -> Vec<String> {
    let mut paths = Vec::new();
    for route in core_routes(site) {
        let is = route.registration;
        let posts = matches!(&is.methods, Methods::Only(m) if m.iter().any(|m| m.name() == "POST"));
        if posts && is.audience == Audience::SignedIn {
            let path = is.prefix.as_str().replace("{factory}", "acme");
            paths.push(path.replace("{n}", "7"));
        }
    }
    paths
}

/// A session that ends while the body is on its way presses nothing, and
/// neither does one that ended before.
#[tokio::test]
async fn nothing_is_pressed_for_a_session_that_has_ended() {
    session_ended(false).await;
    session_ended(true).await;
}

async fn session_ended(with_id: bool) {
    let (run, cookie) = start().await;
    let mark = run_of(&run, &cookie).await;
    let mut stream = TcpStream::connect(("127.0.0.1", run.port)).await.unwrap();
    let (first, rest) = BODY.split_at(9);
    let mut head = format!("POST {PATH} HTTP/1.1\r\nHost: {LANDING}\r\nConnection: close\r\n");
    for (name, value) in page(&cookie, ORIGIN) {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    if with_id {
        head.push_str(&format!("x-industry-press: {mark}-{:032x}\r\n", 1));
    }
    head.push_str(&format!("content-length: {}\r\n\r\n{first}", BODY.len()));
    stream.write_all(head.as_bytes()).await.unwrap();
    // The program has let it in and reads on.
    tokio::time::sleep(Duration::from_millis(200)).await;
    run.sign_out(LANDING, &cookie).await;
    stream.write_all(rest.as_bytes()).await.unwrap();
    let got = answer_on(stream).await;
    hold_refusal(&got, 401, "sign in first");
    let got = press(&run, PATH, &page(&cookie, ORIGIN)).await;
    hold_refusal(&got, 401, "sign in first");
    assert_eq!(pressed(&run), 0);
    run.stop().await;
}

/// Industry's `signed-out` to a press ends the login on every site.
#[tokio::test]
async fn a_press_that_hears_signed_out_ends_the_login() {
    let (run, landing) = start().await;
    let chat = run.session_on(CHAT, &landing).await;
    run.fake().record("POST", CALL, signed_out());
    let got = press(&run, PATH, &page(&landing, ORIGIN)).await;
    hold_refusal(&got, 401, "sign in first");
    for (host, cookie) in [(LANDING, &landing), (CHAT, &chat)] {
        assert!(!run.is_in(host, cookie).await, "{host}");
    }
    assert_eq!(pressed(&run), 1);
    run.stop().await;
}

/// While every read of industry hangs, and the person's pages with them, a
/// press goes through at once and asks for nothing else.
#[tokio::test]
async fn a_press_waits_for_no_read() {
    let (run, cookie) = start().await;
    for read in [
        "/v1/status",
        "/v1/known",
        "/v1/usage",
        "/v1/activity",
        "/v1/line",
        "/v1/annexes",
        "/v1/people/reads/acme",
        "/v1/people/reads/beta",
        CALL,
    ] {
        run.fake().record("GET", read, Answer::never());
    }
    let before = run.fake().requests().len();
    let mut pages = tokio::task::JoinSet::new();
    for _ in 0..12 {
        for path in ["/", PATH, "/factory/acme/milestones.json"] {
            let (port, cookie) = (run.port, cookie.clone());
            pages.spawn(async move {
                let with = [("cookie", cookie.as_str())];
                ask(port, LANDING, "GET", path, &with).await
            });
        }
    }
    // Until the reads hang at industry.
    for _ in 0..1000 {
        if run.fake().requests().len() >= before + 8 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert!(run.fake().requests().len() >= before + 8, "no page reads");
    tokio::time::sleep(Duration::from_millis(100)).await;
    let before = run.fake().requests().len();
    let with = page(&cookie, ORIGIN);
    let got = tokio::time::timeout(Duration::from_secs(3), press(&run, PATH, &with));
    let got = got.await.expect("the press waits behind the reads");
    assert_eq!(got.status, 200, "{}", got.body);
    let asked = run.fake().requests().split_off(before);
    let reads = asked.iter().filter(|c| c.method != "POST").count();
    assert_eq!((asked.len(), reads), (1, 0), "{asked:?}");
    pages.shutdown().await;
    run.stop().await;
}

/// A name with no milestones has nothing to press, and it is industry that says so.
#[tokio::test]
async fn a_factory_without_milestones_takes_no_press() {
    let (run, cookie) = start().await;
    let title = "There is nothing here by that name.";
    for name in ["beta", "none"] {
        let call = format!("/v1/f/{name}/milestones");
        let no = Answer::problem(404, "not-found", title);
        run.fake().record("POST", &call, no);
        let before = run.fake().requests().len();
        let path = format!("/factory/{name}/milestones");
        let got = press(&run, &path, &page(&cookie, ORIGIN)).await;
        hold_refusal(&got, 404, title);
        let went = run.fake().requests().split_off(before);
        let went: Vec<_> = went.iter().map(|c| c.path.as_str()).collect();
        assert_eq!(went, [call.as_str()]);
    }
    run.stop().await;
}

/// The mark of the program's run, as the milestones page has it.
async fn run_of(run: &Run, cookie: &str) -> String {
    let got = run.get(LANDING, PATH, Some(cookie)).await;
    let (_, mark) = got.body.split_once(" data-run=\"").expect("a mark");
    let (mark, _) = mark.split_once('"').expect("its end");
    assert_eq!(got.body.matches("data-run=").count(), 1);
    assert_eq!(mark.len(), 16, "{mark}");
    mark.to_owned()
}

/// A press of a page with the mark `mark`, the `n`th.
async fn numbered(run: &Run, cookie: &str, mark: &str, n: usize) -> Got {
    let id = format!("{mark}-{n:032x}");
    let mut with = page(cookie, ORIGIN).to_vec();
    with.push(("x-industry-press", &id));
    press(run, PATH, &with).await
}

const NOT_KNOWN: &str = "It is not known whether this was done. Look before you press again.";

/// The connection ends while industry works, and the browser sends the same
/// request again: one call, and its answer.
#[tokio::test]
async fn a_press_that_the_browser_sends_again_is_one_call() {
    let (run, cookie) = start().await;
    let mark = run_of(&run, &cookie).await;
    let slow = Answer::json(&json!({"ok": true, "said": "Released."}));
    let slow = slow.after(Duration::from_millis(400));
    run.fake().record("POST", CALL, slow);
    let mut stream = TcpStream::connect(("127.0.0.1", run.port)).await.unwrap();
    let mut head = format!("POST {PATH} HTTP/1.1\r\nHost: {LANDING}\r\n");
    for (name, value) in page(&cookie, ORIGIN) {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str(&format!("x-industry-press: {mark}-{:032x}\r\n", 1));
    head.push_str(&format!("content-length: {}\r\n\r\n{BODY}", BODY.len()));
    stream.write_all(head.as_bytes()).await.unwrap();
    for _ in 0..1000 {
        if pressed(&run) == 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    drop(stream);
    for _ in 0..2 {
        let got = numbered(&run, &cookie, &mark, 1).await;
        assert_eq!(got.status, 200, "{}", got.body);
        assert!(got.body.contains("Released."), "{}", got.body);
    }
    assert_eq!(pressed(&run), 1);
    let calls = run.fake().requests();
    let call = calls.iter().find(|c| c.path == CALL && c.method == "POST");
    assert_eq!(call.expect("the call").header("x-industry-press"), None);
    run.stop().await;
}

/// A check that refuses the second request does not say that nothing was done:
/// not when the person has signed out by then, nor when somebody else is signed
/// in, nor when the request is not whole.
#[tokio::test]
async fn a_press_that_went_out_is_never_told_as_not_done() {
    let (run, cookie) = start().await;
    let mark = run_of(&run, &cookie).await;
    assert_eq!(numbered(&run, &cookie, &mark, 1).await.status, 200);
    run.signs_in("person-2", &handle('b'));
    let other = run.sign_in(LANDING).await;
    hold_refusal(&numbered(&run, &other, &mark, 1).await, 504, NOT_KNOWN);
    let id = format!("{mark}-{:032x}", 1);
    let bare = [("cookie", cookie.as_str()), ("x-industry-press", &id)];
    hold_refusal(&press(&run, PATH, &bare).await, 504, NOT_KNOWN);
    run.sign_out(LANDING, &cookie).await;
    hold_refusal(&numbered(&run, &cookie, &mark, 1).await, 504, NOT_KNOWN);
    // Of one that never went out the refusals say what they always do.
    let got = numbered(&run, &cookie, &mark, 2).await;
    hold_refusal(&got, 401, "sign in first");
    assert_eq!(numbered(&run, &other, &mark, 2).await.status, 409);
    assert_eq!(pressed(&run), 1);
    run.stop().await;
}

/// The program was started again since the page was drawn. Whether the press
/// went out before is not known then, with a session or without: it makes no call.
#[tokio::test]
async fn a_press_of_a_page_from_before_a_restart_is_not_known() {
    let (before, cookie) = start().await;
    let mark = run_of(&before, &cookie).await;
    assert_eq!(numbered(&before, &cookie, &mark, 1).await.status, 200);
    before.stop().await;
    let (run, anew) = start().await;
    assert_ne!(run_of(&run, &anew).await, mark);
    let why = "This page is from before a restart, so it is not known whether this was done. \
               Load the page again, sign in, and look before you press again.";
    for cookie in [&cookie, &anew] {
        for n in [1, 2] {
            hold_refusal(&numbered(&run, cookie, &mark, n).await, 504, why);
        }
    }
    assert_eq!(pressed(&run), 0);
    run.stop().await;
}

/// An id with another body is another press's: nothing is done, and it is not told
/// as not known.
#[tokio::test]
async fn an_id_with_another_body_is_refused() {
    let (run, cookie) = start().await;
    let mark = run_of(&run, &cookie).await;
    assert_eq!(numbered(&run, &cookie, &mark, 1).await.status, 200);
    let id = format!("{mark}-{:032x}", 1);
    let mut with = page(&cookie, ORIGIN).to_vec();
    with.push(("x-industry-press", &id));
    let got = ask_with(run.port, (LANDING, "POST", PATH), &with, "{}").await;
    let why = "This id belongs to another press. Nothing was done.";
    hold_refusal(&got, 400, why);
    assert_eq!(pressed(&run), 1);
    run.stop().await;
}

#[tokio::test]
async fn an_id_of_the_wrong_shape_is_refused() {
    let (run, cookie) = start().await;
    let mark = run_of(&run, &cookie).await;
    for id in ["1", "", &mark, &format!("{mark}-1")] {
        let mut with = page(&cookie, ORIGIN).to_vec();
        with.push(("x-industry-press", id));
        let got = press(&run, PATH, &with).await;
        hold_refusal(
            &got,
            400,
            "The id of this press does not read. Nothing was done.",
        );
    }
    assert_eq!(pressed(&run), 0);
    run.stop().await;
}

/// A body that ends half way is no press, and the milestones take no more than
/// their 64 KiB.
#[tokio::test]
async fn a_body_that_is_not_whole_or_is_too_long_presses_nothing() {
    let (run, cookie) = start().await;
    let mut stream = TcpStream::connect(("127.0.0.1", run.port)).await.unwrap();
    let mut head = format!("POST {PATH} HTTP/1.1\r\nHost: {LANDING}\r\n");
    for (name, value) in page(&cookie, ORIGIN) {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str(&format!("content-length: {}\r\n\r\n", BODY.len()));
    stream.write_all(head.as_bytes()).await.unwrap();
    stream.write_all(&BODY.as_bytes()[..9]).await.unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    drop(stream);
    tokio::time::sleep(Duration::from_millis(300)).await;
    let long = format!("{BODY}{}", " ".repeat((64 << 10) + 1 - BODY.len()));
    let at = (LANDING, "POST", PATH);
    let got = ask_with(run.port, at, &page(&cookie, ORIGIN), &long).await;
    hold_refusal(&got, 413, "the request is too big");
    assert_eq!(pressed(&run), 0);
    let got = ask_with(run.port, at, &page(&cookie, ORIGIN), &long[1..]).await;
    assert_eq!(got.status, 200, "{}", got.body);
    run.stop().await;
}
