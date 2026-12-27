//! What a press on a name that is no factory's is answered: each of the six, beside
//! the same press on a factory and compared whole. While it is not known what the
//! person may do, the two have one answer. And what of a name can reach industry.

use std::collections::BTreeSet;
use std::time::Duration;

use tehas_interface_fake_industry::Answer;
use tehas_interface_inside::{ACT_BODY_MAX, PRESS_BODY_MAX};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;

use super::sessions::{Got, answer_on, ask_with, hold_refusal};
use super::through_industry::{CHAT, LANDING, Run, handle};

const REAL: &str = "acme";
/// As long as the factory's, so that no length tells them apart.
const MADE_UP: &str = "none";
/// Industry's words while it cannot tell what the person may do.
const DOUBT: &str = "What your account may do could not be checked.";
const NOTHING: &str = "There is nothing here by that name.";

/// One of the six presses.
struct Press {
    host: &'static str,
    /// Its address, with `~` for the name.
    path: &'static str,
    /// The end of the call at industry.
    call: &'static str,
    /// What the page sends, which is taken from who may.
    body: &'static str,
    /// The most bytes of a body.
    most: usize,
}

const fn press(
    host: &'static str,
    path: &'static str,
    call: &'static str,
    body: &'static str,
    most: usize,
) -> Press {
    Press {
        host,
        path,
        call,
        body,
        most,
    }
}

const SAY: Press = press(
    CHAT,
    "/api/~/say",
    "say",
    r#"{"text":"Then stop.","key":"say-1"}"#,
    PRESS_BODY_MAX,
);
const SIX: [Press; 6] = [
    press(
        LANDING,
        "/factory/~/milestones",
        "milestones",
        r#"{"version":"0.11.0","action":"release"}"#,
        PRESS_BODY_MAX,
    ),
    press(
        LANDING,
        "/api/~/ticket/7/act",
        "ticket/7/act",
        r#"{"kind":"hold","reason":"not yet"}"#,
        ACT_BODY_MAX,
    ),
    SAY,
    press(
        CHAT,
        "/api/~/waits",
        "waits",
        r#"{"issue":4,"question":"Ship it?"}"#,
        PRESS_BODY_MAX,
    ),
    press(
        CHAT,
        "/api/~/queue",
        "queue",
        r#"{"kind":"pin","pin":{"issue":10},"at":0}"#,
        PRESS_BODY_MAX,
    ),
    press(CHAT, "/api/~/control", "control", "", 0),
];

struct Seat {
    run: Run,
    landing: String,
    chat: String,
    /// The mark of the program's run, for the ids.
    mark: String,
}

impl Seat {
    /// person-1, signed in, who may press on the factory. Industry knows what they
    /// may do, and has nothing by the other name.
    async fn new() -> Seat {
        let run = Run::with_milestones(&[REAL], &[REAL]).await;
        run.fake().record_presses(REAL, 7);
        run.signs_in("person-1", &handle('a'));
        let landing = run.sign_in(LANDING).await;
        let chat = run.session_on(CHAT, &landing).await;
        let page = "/factory/acme/milestones";
        let page = run.get(LANDING, page, Some(&landing)).await;
        let (_, mark) = page.body.split_once(" data-run=\"").expect("a mark");
        let mark = mark.split_once('"').expect("its end").0.to_owned();
        let seat = Seat {
            run,
            landing,
            chat,
            mark,
        };
        seat.says(MADE_UP, &Answer::problem(404, "not-found", NOTHING));
        seat
    }

    /// Industry answers every press on `name` so.
    fn says(&self, name: &str, answer: &Answer) {
        for press in &SIX {
            let path = format!("/v1/f/{name}/{}", press.call);
            self.run.fake().record("POST", &path, answer.clone());
        }
    }

    /// It is not known any more what the person may do. Industry then has one answer
    /// for every name and carries nothing out.
    fn in_doubt(&self) {
        for name in [REAL, MADE_UP] {
            self.says(name, &Answer::problem(503, "unsure", DOUBT));
        }
    }

    fn id(&self, n: usize) -> String {
        format!("{}-{n:032x}", self.mark)
    }

    /// The headers of a press as the page sends it, with `more` in their place. One
    /// of no value is left out.
    fn headers(&self, press: &Press, more: &[(&str, &str)]) -> Vec<(String, String)> {
        let cookie = if press.host == CHAT {
            &self.chat
        } else {
            &self.landing
        };
        let mut with = vec![
            ("cookie".to_owned(), cookie.clone()),
            ("origin".to_owned(), format!("http://{}", press.host)),
            ("content-type".to_owned(), "application/json".to_owned()),
            ("x-industry-login".to_owned(), "person-1".to_owned()),
            ("x-viewer".to_owned(), "w1".to_owned()),
        ];
        for (name, value) in more {
            with.retain(|(had, _)| had != name);
            if !value.is_empty() {
                with.push(((*name).to_owned(), (*value).to_owned()));
            }
        }
        with
    }

    async fn press(&self, press: &Press, name: &str, body: &str, more: &[(&str, &str)]) -> Got {
        let with = self.headers(press, more);
        let with: Vec<_> = with.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
        let path = press.path.replace('~', name);
        ask_with(self.run.port, (press.host, "POST", &path), &with, body).await
    }

    /// What industry was asked after its first `before` calls, with `~` for the name.
    fn asked(&self, before: usize, name: &str) -> Vec<String> {
        let calls = self.run.fake().requests().split_off(before);
        let of = format!("/v1/f/{name}/");
        let one = |path: &str| path.replace(&of, "/v1/f/~/");
        let calls = calls.iter();
        calls
            .map(|c| format!("{} {}", c.method, one(&c.path)))
            .collect()
    }

    fn calls(&self) -> usize {
        self.run.fake().requests().len()
    }
}

/// All of an answer but its time.
fn whole(got: Got) -> (u16, Vec<(String, String)>, String) {
    let mut headers = got.headers;
    headers.retain(|(name, _)| !name.eq_ignore_ascii_case("date"));
    (got.status, headers, got.body)
}

/// Whatever is right or wrong with a press in doubt, both names have one answer,
/// whole, after the same calls, and so has the same press again.
#[tokio::test]
async fn a_press_in_doubt_does_not_tell_whether_there_is_such_a_factory() {
    let seat = Seat::new().await;
    seat.in_doubt();
    let mut n = 0;
    for press in &SIX {
        let long = " ".repeat(press.most + 1);
        for (what, body, more) in [
            ("as the page sends it", press.body, None),
            ("no JSON", "{\"text\":", None),
            ("too large", long.as_str(), None),
            ("no window", press.body, Some(("x-viewer", ""))),
            ("an odd window", press.body, Some(("x-viewer", "a b"))),
            ("no kind", press.body, Some(("content-type", ""))),
            ("an odd id", press.body, Some(("x-industry-press", "1"))),
            (
                "another site",
                press.body,
                Some(("origin", "http://other.example")),
            ),
        ] {
            for with_id in [false, true] {
                let why = format!("{}, {what}, with an id: {with_id}", press.path);
                let mut told = Vec::new();
                for name in [REAL, MADE_UP] {
                    n += 1;
                    let id = seat.id(n);
                    let mut with: Vec<_> = more.into_iter().collect();
                    if with_id && what != "an odd id" {
                        with.push(("x-industry-press", id.as_str()));
                    }
                    let before = seat.calls();
                    let first = whole(seat.press(press, name, body, &with).await);
                    let again = whole(seat.press(press, name, body, &with).await);
                    told.push((first, again, seat.asked(before, name)));
                }
                assert_eq!(told[0], told[1], "{why}");
                let ((status, _, said), _, calls) = &told[0];
                assert!(![200, 404].contains(status), "{why}: {said}");
                if what == "as the page sends it" {
                    assert_eq!(*status, 503, "{why}: {said}");
                    assert!(said.contains(DOUBT), "{why}: {said}");
                    // The one call, and no question beside it.
                    let call = format!("POST /v1/f/~/{}", press.call);
                    let times = if with_id { 1 } else { 2 };
                    assert_eq!(*calls, vec![call; times], "{why}");
                }
            }
        }
    }
    seat.run.stop().await;
}

/// A press that went out before the doubt still has its answer, and its id tells no
/// more on another name than it does on the factory.
#[tokio::test]
async fn a_press_sent_before_the_doubt_has_its_answer() {
    let seat = Seat::new().await;
    for (n, press) in SIX.iter().enumerate() {
        let id = seat.id(n);
        let with = [("x-industry-press", id.as_str())];
        let done = seat.press(press, REAL, press.body, &with).await;
        assert_eq!(done.status, 200, "{}: {}", press.path, done.body);
    }
    let sent = seat.calls();
    seat.in_doubt();
    for (n, press) in SIX.iter().enumerate() {
        let id = seat.id(n);
        let with = [("x-industry-press", id.as_str())];
        let again = seat.press(press, REAL, press.body, &with).await;
        assert_eq!(again.status, 200, "{}: {}", press.path, again.body);
        let elsewhere = whole(seat.press(press, MADE_UP, press.body, &with).await);
        assert_eq!(elsewhere.0, 400, "{}: {}", press.path, elsewhere.2);
        // The factory's own with another body. Control has none to differ in.
        if press.most > 0 {
            let other = whole(seat.press(press, REAL, "{}", &with).await);
            assert_eq!(other, elsewhere, "{}", press.path);
        }
    }
    assert_eq!(seat.calls(), sent, "one went out again");
    seat.run.stop().await;
}

/// Where it is known what the person may do, the factory takes the press and a name
/// that is none is not there, in industry's words.
#[tokio::test]
async fn a_name_that_is_none_is_not_there_once_the_right_is_known() {
    let seat = Seat::new().await;
    for press in &SIX {
        let got = seat.press(press, REAL, press.body, &[]).await;
        assert_eq!(got.status, 200, "{}: {}", press.path, got.body);
        let before = seat.calls();
        let got = seat.press(press, MADE_UP, press.body, &[]).await;
        hold_refusal(&got, 404, NOTHING);
        assert_eq!(seat.calls(), before + 1, "{}", press.path);
    }
    seat.run.stop().await;
}

/// An industry that breaks off, fails with words or without, or is not there is told
/// alike of both names.
#[tokio::test]
async fn an_industry_that_does_not_answer_is_told_alike_of_every_name() {
    let seat = Seat::new().await;
    let compared = async |status: u16| {
        for press in &SIX {
            let mut told = Vec::new();
            for name in [REAL, MADE_UP] {
                told.push(whole(seat.press(press, name, press.body, &[]).await));
            }
            assert_eq!(told[0], told[1], "{}", press.path);
            assert_eq!(told[0].0, status, "{}: {}", press.path, told[0].2);
        }
    };
    for (answer, status) in [
        (Answer::bytes(500, "text/plain", "no").odd(), 504),
        (Answer::problem(502, "bad-gateway", "Look first."), 502),
        // The last, since the fake keeps the answer that a message once had.
        (Answer::never().cut_off(), 504),
    ] {
        seat.says(REAL, &answer);
        seat.says(MADE_UP, &answer);
        compared(status).await;
    }
    std::fs::remove_file(seat.run.fake().path()).expect("no socket any more");
    compared(503).await;
    seat.run.stop().await;
}

/// Four presses of a person are under way: the next has no place, on any name.
#[tokio::test]
async fn a_press_with_no_place_is_told_alike_on_every_name() {
    let seat = Seat::new().await;
    seat.in_doubt();
    let late = Answer::problem(503, "unsure", DOUBT).after(Duration::from_secs(4));
    let path = format!("/v1/f/{REAL}/{}", SAY.call);
    seat.run.fake().record("POST", &path, late);
    let before = seat.calls();
    let four = (0..4).map(|_| seat.press(&SAY, REAL, SAY.body, &[]));
    let four = futures_util::future::join_all(four);
    let next = async {
        while seat.calls() < before + 4 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        for press in &SIX {
            let mut told = Vec::new();
            for name in [REAL, MADE_UP] {
                told.push(whole(seat.press(press, name, press.body, &[]).await));
            }
            assert_eq!(told[0], told[1], "{}", press.path);
            assert_eq!(told[0].0, 429, "{}: {}", press.path, told[0].2);
        }
        assert_eq!(seat.calls(), before + 4);
    };
    tokio::join!(four, next);
    seat.run.stop().await;
}

/// The session ends while the body is on its way: nothing goes out, on any name.
#[tokio::test]
async fn a_session_that_ends_on_the_way_is_told_alike_on_every_name() {
    let mut seat = Seat::new().await;
    let mut told = Vec::new();
    for name in [REAL, MADE_UP] {
        let mut head = format!("POST {} HTTP/1.1\r\n", SAY.path.replace('~', name));
        head.push_str(&format!("Host: {CHAT}\r\nConnection: close\r\n"));
        for (name, value) in seat.headers(&SAY, &[]) {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        let (first, rest) = SAY.body.split_at(9);
        head.push_str(&format!(
            "content-length: {}\r\n\r\n{first}",
            SAY.body.len()
        ));
        let mut stream = TcpStream::connect(("127.0.0.1", seat.run.port))
            .await
            .unwrap();
        stream.write_all(head.as_bytes()).await.unwrap();
        // The program has let it in and reads on.
        tokio::time::sleep(Duration::from_millis(200)).await;
        seat.run.sign_out(CHAT, &seat.chat).await;
        stream.write_all(rest.as_bytes()).await.unwrap();
        told.push(whole(answer_on(stream).await));
        seat.landing = seat.run.sign_in(LANDING).await;
        seat.chat = seat.run.session_on(CHAT, &seat.landing).await;
    }
    assert_eq!(told[0], told[1]);
    assert_eq!(told[0].0, 401, "{}", told[0].2);
    let went = seat.run.fake().requests();
    assert!(!went.iter().any(|c| c.path.starts_with("/v1/f/")));
    seat.run.stop().await;
}

/// What can be no factory's name is not there at once, and industry hears nothing of
/// it: no such name is a second segment, a query or a step up in the path of a call.
#[tokio::test]
async fn what_can_be_no_name_reaches_no_call() {
    let seat = Seat::new().await;
    let before = seat.calls();
    let long = "a".repeat(64);
    for press in &SIX {
        for name in [
            "",
            ".",
            "..",
            "%2e%2e",
            "..%2facme",
            "acme%2fsay",
            "acme%2Fcontrol",
            "acme/control",
            "acme/../beta",
            "acme%252fsay",
            "acme%3fx=1",
            "acme?x=1",
            "acme%23",
            "acme%5csay",
            "acme%00",
            "acme%20",
            "acme%0d%0a",
            "%61cme",
            "Acme",
            "acme.",
            "acme;x",
            "-acme",
            "acme-",
            "\u{e4}cme",
            &long,
        ] {
            let got = seat.press(press, name, press.body, &[]).await;
            let refused = [400, 404].contains(&got.status);
            assert!(
                refused,
                "{} {name:?}: {} {}",
                press.path, got.status, got.body
            );
        }
        // An address with an escape is no route's. These come to the press itself.
        for name in ["Acme", "acme.", "acme;x", "acme-", &long] {
            let got = seat.press(press, name, press.body, &[]).await;
            assert_eq!(got.status, 404, "{} {name:?}: {}", press.path, got.body);
        }
    }
    assert_eq!(seat.asked(before, "~"), [""; 0]);
    seat.run.stop().await;
}

/// Every name that a factory can have reaches the one call that the press is for, as
/// one segment, though `hello` does not name it.
#[tokio::test]
async fn every_name_a_factory_can_have_reaches_its_press_and_no_other_call() {
    let seat = Seat::new().await;
    let long = "a".repeat(63);
    let mut went = BTreeSet::new();
    for name in [
        "a", "0", "7-eleven", "a--b", "v1", "people", "control", &long,
    ] {
        assert!(tehas_interface_model::is_name(name), "{name}");
        for press in &SIX {
            let before = seat.calls();
            let got = seat.press(press, name, press.body, &[]).await;
            assert_eq!(got.status, 404, "{} {name}: {}", press.path, got.body);
            let call = format!("POST /v1/f/~/{}", press.call);
            assert_eq!(seat.asked(before, name), [call.as_str()], "{name}");
            went.insert(call);
        }
    }
    assert_eq!(went.len(), 6);
    seat.run.stop().await;
}
