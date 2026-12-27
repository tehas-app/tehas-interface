//! The calls that sign a person in and out, 25 to 29 (ticket #106): what each
//! asks and answers, that each goes out once, and that nothing secret is in
//! an error.

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use serde_json::{Value, json};
use tehas_interface_fake_industry::{Answer, FakeIndustry, Seen, people as made_up};
use tehas_interface_inside::{Call, Inside, PeopleError, PersonHandle, Reads, ReadsSaid};
use tehas_interface_model::people::Secret;

use crate::{caller, has_a_call};

const SITE: &str = "https://industry.example.org";
const ANNEX: &str = "https://obeya.example.org";
const STATE: &str = "hush-state";
const CODE: &str = "hush-code";
const CHALLENGE: &str = "hush-challenge-hush-challenge-hush-challeng";
/// The code host of the made-up link.
const WEB_HOST: &str = "forge.example.org";

/// The five calls: name, method, path, and whether it is for a person alone.
const LINK: Kind = ("25 people link", "POST", "/v1/people/link", false);
const EXCHANGE: Kind = ("26 people exchange", "POST", "/v1/people/exchange", false);
const READS: Kind = ("27 people reads", "GET", "/v1/people/reads/acme", false);
const SIGN_OUT: Kind = ("28 people sign-out", "DELETE", "/v1/people", true);
const FRAME: Kind = ("29 people frame", "POST", "/v1/people/frame", true);
type Kind = (&'static str, &'static str, &'static str, bool);

/// The four calls that end in an error, 27 being the one that does not.
const FAILING: [Kind; 4] = [LINK, EXCHANGE, SIGN_OUT, FRAME];

/// A call that names the made-up person and a window.
fn signed_in() -> Call {
    Call::with_request_id("r-1")
        .person(PersonHandle::new(made_up::HANDLE))
        .window("w-1")
}

/// One of [`FAILING`], and what came of it with its good answer dropped.
fn ask<'a>(
    inside: &'a Inside,
    kind: Kind,
    call: &'a Call,
) -> Pin<Box<dyn Future<Output = Result<(), PeopleError>> + Send + 'a>> {
    Box::pin(async move {
        match kind {
            LINK => {
                let state = Secret::new(STATE);
                inside
                    .sign_in_link(WEB_HOST, SITE, &state, call)
                    .await
                    .map(drop)
            }
            EXCHANGE => {
                let code = Secret::new(CODE);
                inside.exchange(SITE, &code, call).await.map(drop)
            }
            SIGN_OUT => inside.sign_out(call).await,
            FRAME => {
                let challenge = Secret::new(CHALLENGE);
                inside.frame_code(ANNEX, &challenge, call).await.map(drop)
            }
            other => panic!("{other:?} is not one of them"),
        }
    })
}

async fn fake() -> FakeIndustry {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    fake.record_people("acme");
    fake
}

/// The one call the fake saw.
fn only(fake: &FakeIndustry) -> Seen {
    let mut seen = fake.requests();
    assert_eq!(seen.len(), 1, "{seen:?}");
    seen.remove(0)
}

/// `error` when neither of its texts holds anything secret.
fn unspoken(error: PeopleError) -> PeopleError {
    let text = format!("{error} {error:?} {error:#?}");
    let secrets = [
        STATE,
        CODE,
        CHALLENGE,
        made_up::HANDLE,
        made_up::FRAME_CODE,
        made_up::TOKEN,
        "hush",
    ];
    for secret in secrets {
        assert!(!text.contains(secret), "{secret} is in: {text}");
    }
    error
}

fn asks(seen: &Seen, kind: Kind, body: Option<Value>, person: bool) {
    let (name, method, path, _) = kind;
    assert_eq!((seen.method.as_str(), seen.path.as_str()), (method, path));
    assert_eq!(seen.query, None, "{name}");
    let person = person.then_some(made_up::HANDLE);
    assert_eq!(seen.header("x-industry-person"), person, "{name}");
    assert_eq!(seen.header("x-industry-viewer"), None, "{name}");
    assert_eq!(seen.header("x-request-id"), Some("r-1"), "{name}");
    let json = body.is_some().then_some("application/json");
    assert_eq!(seen.header("content-type"), json, "{name}");
    let body = body.map(|b| b.to_string()).unwrap_or_default();
    assert_eq!(seen.body, body, "{name}");
}

#[tokio::test]
async fn each_call_goes_and_comes_back_whole() {
    let call = signed_in();

    let industry = fake().await;
    let state = Secret::new(STATE);
    let url = caller(&industry)
        .sign_in_link(WEB_HOST, SITE, &state, &call)
        .await;
    assert_eq!(url.expect("25").expose(), made_up::LINK);
    let body = json!({"site": SITE, "state": STATE});
    asks(&only(&industry), LINK, Some(body), false);

    let industry = fake().await;
    let code = Secret::new(CODE);
    let who = caller(&industry).exchange(SITE, &code, &call).await;
    let who = who.expect("26");
    assert_eq!(who.login, made_up::LOGIN);
    assert_eq!(who.ends_at, Some(made_up::ENDS_AT));
    assert_eq!(who.account.as_deref(), Some(made_up::ACCOUNT));
    assert!(who.handle == PersonHandle::new(made_up::HANDLE));
    assert!(!format!("{who:?}").contains(made_up::HANDLE));
    let body = json!({"site": SITE, "code": CODE});
    asks(&only(&industry), EXCHANGE, Some(body), false);

    let industry = fake().await;
    assert_eq!(caller(&industry).reads("acme", &call).await, Reads::Yes);
    asks(&only(&industry), READS, None, true);

    let industry = fake().await;
    caller(&industry).sign_out(&call).await.expect("28");
    asks(&only(&industry), SIGN_OUT, None, true);

    let industry = fake().await;
    let challenge = Secret::new(CHALLENGE);
    let code = caller(&industry).frame_code(ANNEX, &challenge, &call).await;
    assert_eq!(code.expect("29").expose(), made_up::FRAME_CODE);
    let body = json!({"origin": ANNEX, "challenge": CHALLENGE});
    asks(&only(&industry), FRAME, Some(body), true);
}

/// 27 for nobody goes without the header. 28 and 29 do not go.
#[tokio::test]
async fn a_call_for_nobody() {
    let industry = fake().await;
    let inside = caller(&industry);
    let nobody = Call::with_request_id("r-1");
    for kind in [SIGN_OUT, FRAME] {
        let got = ask(&inside, kind, &nobody).await.expect_err(kind.0);
        assert!(matches!(got, PeopleError::NotSent { .. }), "{got:?}");
    }
    assert_eq!(industry.connections(), 0);
    assert_eq!(inside.reads("acme", &nobody).await, Reads::Yes);
    asks(&only(&industry), READS, None, false);
}

/// A token sent by mistake goes nowhere: the sign-in fails, and no text of
/// the error has it.
#[tokio::test]
async fn an_answer_of_26_with_a_field_more_is_refused() {
    let industry = fake().await;
    let inside = caller(&industry);
    let call = Call::none();
    let as_a_name = json!({
        "login": made_up::LOGIN, "handle": made_up::HANDLE, "ends_at": made_up::ENDS_AT,
        (made_up::TOKEN): 1,
    });
    for answer in [
        Answer::exchanged_with_a_token().odd(),
        Answer::json(&as_a_name).odd(),
        Answer::bytes(
            200,
            "text/html",
            json!({"login": made_up::LOGIN, "handle": made_up::HANDLE, "ends_at": made_up::ENDS_AT})
                .to_string(),
        )
        .odd(),
        // In the place of the handle.
        Answer::json(&json!({"login": made_up::LOGIN, "handle": made_up::TOKEN, "ends_at": made_up::ENDS_AT})),
        // An account that is no text.
        Answer::json(
            &json!({"login": made_up::LOGIN, "handle": made_up::HANDLE, "ends_at": made_up::ENDS_AT, "account": null}),
        ).odd(),
        Answer::json(
            &json!({"login": made_up::LOGIN, "handle": made_up::HANDLE, "ends_at": made_up::ENDS_AT, "account": 4711}),
        ).odd(),
        // Without the end of the sign-in.
        Answer::json(&json!({"login": made_up::LOGIN, "handle": made_up::HANDLE})),
        Answer::json(&json!([made_up::LOGIN, made_up::HANDLE])).odd(),
    ] {
        industry.record(EXCHANGE.1, EXCHANGE.2, answer);
        let got = ask(&inside, EXCHANGE, &call).await.expect_err("refused");
        let got = unspoken(got);
        assert!(matches!(got, PeopleError::Answer { .. }), "{got:?}");
    }
}

#[tokio::test]
async fn a_bad_login_handle_or_code_is_an_error() {
    let industry = fake().await;
    let inside = caller(&industry);
    let call = signed_in();
    let handle = made_up::HANDLE;
    let who = |login: &str, handle: &str| json!({"login": login, "handle": handle, "ends_at": made_up::ENDS_AT});
    let mut bad = Vec::new();
    let long = "p".repeat(40);
    // A person's token is longer than any login.
    let token = format!("ghu_{}", "madeUp".repeat(6));
    for login in [
        "",
        "person 1",
        "person\n1",
        "\u{a0}",
        "p\u{e9}rson",
        "_person",
        "person/1",
        &token,
        "<b>",
        "-person",
        &long,
    ] {
        bad.push((EXCHANGE, who(login, handle)));
    }
    let upper = handle.to_uppercase();
    let long = format!("{handle}0");
    for id in ["", &handle[1..], &long, &upper, &handle.replace('0', "\n")] {
        bad.push((EXCHANGE, who(made_up::LOGIN, id)));
        bad.push((FRAME, json!({"code": id})));
    }
    for url in [
        "",
        "/x",
        "http://forge.example.org/",
        "https://forge.example.org/ b",
        "javascript:1",
        "https://",
        "https:///x",
        "https://forge.example.org",
        "https://evil.example/",
        "https://forge.example.org.evil.example/",
        "https://forge.example.org@evil.example/",
        "https://person-1@forge.example.org/",
        "https://forge.example.org:8443/",
        "https://forge.example.org\\@evil.example/",
    ] {
        bad.push((LINK, json!({"url": url})));
    }
    for (kind, answer) in bad {
        industry.forget();
        industry.record_people("acme");
        industry.record(kind.1, kind.2, Answer::json(&answer));
        let got = unspoken(ask(&inside, kind, &call).await.expect_err(kind.0));
        assert!(
            matches!(got, PeopleError::Answer { .. }),
            "{answer}: {got:?}"
        );
    }
}

/// An answer may name no account. One that is named is written as an account's id is,
/// or the sign-in fails and its handle is given back.
#[tokio::test]
async fn an_account_is_named_well_or_not_at_all() {
    let industry = fake().await;
    let inside = caller(&industry);
    let code = Secret::new(CODE);
    let (long, longer) = ("9".repeat(19), "9".repeat(20));
    let (letters, twice) = ("a1".repeat(20), "a1".repeat(32));
    for (account, good) in [
        (None, true),
        (Some("4711"), true),
        (Some("an-Account-1"), true),
        (Some(&*long), true),
        (Some("1b4e28ba-2fa1-11d2-883f-B9A761BDE3FB"), true),
        (Some(&*longer), false),
        (Some(&*letters), false),
        (Some(&*twice), false),
        (Some("1b4e28ba2fa111d2883fb9a761bde3fb"), false),
        (Some("1b4e28ba-2fa1-11d2-883f-b9a761bde3fg"), false),
        (Some("1b4e28ba-2fa1-11d2-883fb-9a761bde3fb"), false),
        (Some(""), false),
        (Some("47 11"), false),
        (Some("an_account"), false),
        (Some("4711\n"), false),
    ] {
        industry.forget();
        industry.record_people("acme");
        let mut who = json!({"login": made_up::LOGIN, "handle": made_up::HANDLE, "ends_at": made_up::ENDS_AT});
        if let Some(account) = account {
            who["account"] = json!(account);
        }
        industry.record(EXCHANGE.1, EXCHANGE.2, Answer::json(&who));
        let before = industry.requests().len();
        let got = inside.exchange(SITE, &code, &Call::none()).await;
        assert_eq!(got.is_ok(), good, "{account:?}");
        if let Ok(who) = got {
            assert_eq!(who.account.as_deref(), account);
            continue;
        }
        for _ in 0..200 {
            if industry.requests().len() > before + 1 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let back = industry.requests().split_off(before + 1);
        assert_eq!(back.len(), 1, "{account:?}");
        assert_eq!(back[0].method, "DELETE", "{account:?}");
        assert_eq!(back[0].header("x-industry-person"), Some(made_up::HANDLE));
    }
}

/// The longest login, and the one with every kind of character, is one. A
/// login that is none leaves its handle with nobody: 28 gives it back, and
/// the refusal does not wait for its answer.
#[tokio::test]
async fn an_answer_with_no_login_gives_its_handle_back() {
    let industry = fake().await;
    let inside = caller(&industry);
    let code = Secret::new(CODE);
    let long = "p".repeat(39);
    let longer = "p".repeat(40);
    for (login, good) in [
        ("a", true),
        ("Person-1-b", true),
        (&long, true),
        ("person-1_acme", true),
        ("a-", true),
        ("a--b", true),
        ("_a", false),
        ("-a", false),
        ("a b", false),
        ("a/b", false),
        ("..", false),
        ("a\n", false),
        ("", false),
        (&longer, false),
    ] {
        let who = json!({"login": login, "handle": made_up::HANDLE, "ends_at": made_up::ENDS_AT});
        industry.record(EXCHANGE.1, EXCHANGE.2, Answer::json(&who));
        industry.record(SIGN_OUT.1, SIGN_OUT.2, Answer::never());
        let before = industry.requests().len();
        let call = Call::none();
        let asked = inside.exchange(SITE, &code, &call);
        let got = tokio::time::timeout(Duration::from_secs(5), asked).await;
        assert_eq!(got.expect("it waits for 28").is_ok(), good, "{login}");
        for _ in 0..200 {
            if good || industry.requests().len() > before + 1 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let calls = industry.requests().split_off(before + 1);
        let back: Vec<_> = calls
            .iter()
            .map(|c| (c.method.as_str(), c.header("x-industry-person")))
            .collect();
        let given = [("DELETE", Some(made_up::HANDLE))];
        assert_eq!(back, if good { &given[..0] } else { &given[..] }, "{login}");
    }
}

/// What is no sentence for a page is not handed on: one too long, one with a
/// control character, and one that repeats what was sent.
#[tokio::test]
async fn an_odd_title_is_no_sentence() {
    let industry = fake().await;
    let inside = caller(&industry);
    let call = signed_in();
    for (kind, sent) in [
        (LINK, STATE),
        (EXCHANGE, CODE),
        (SIGN_OUT, made_up::HANDLE),
        (FRAME, CHALLENGE),
        (FRAME, ANNEX),
        (FRAME, made_up::HANDLE),
    ] {
        for (title, shown) in [
            ("\u{e9}".repeat(200), true),
            ("\u{e9}".repeat(201), false),
            ("No.\r\nx".to_owned(), false),
            ("No.\u{1b}[2J".to_owned(), false),
            (format!("No: {sent}."), false),
        ] {
            let (status, word) = match kind {
                SIGN_OUT => (401, "sign-in"),
                _ => (400, "bad-request"),
            };
            let answer = Answer::problem(status, word, &title);
            industry.record(kind.1, kind.2, answer);
            let got = unspoken(ask(&inside, kind, &call).await.expect_err(kind.0));
            let PeopleError::Refused(refusal) = got else {
                panic!("{}: {got:?}", kind.0);
            };
            let title = shown.then_some(title.as_str());
            assert_eq!(refusal.title(), title, "{}", kind.0);
        }
    }
}

/// The title reaches the person as it was written. The detail reaches nobody,
/// and an error prints neither.
#[tokio::test]
async fn a_refusal_hands_on_its_title_alone() {
    let industry = fake().await;
    let inside = caller(&industry);
    let call = signed_in();
    let title = "The sign-in did not finish.  Try again: \u{201c}hush\u{201d}";
    let problem = json!({
        "type": format!("urn:tehas:industry:{CODE}"), "title": title,
        "detail": format!("{STATE} {CODE} {CHALLENGE} {}", made_up::HANDLE),
        "token": made_up::TOKEN,
    });
    for kind in FAILING {
        for status in [400, 401, 403, 409, 429, 503] {
            let kind_of_body = "application/problem+json";
            let answer = Answer::bytes(status, kind_of_body, problem.to_string()).odd();
            industry.record(kind.1, kind.2, answer);
            let got = unspoken(ask(&inside, kind, &call).await.expect_err(kind.0));
            let PeopleError::Refused(refusal) = got else {
                panic!("{}, {status}: {got:?}", kind.0);
            };
            assert_eq!(refusal.status().as_u16(), status);
            assert_eq!(refusal.title(), Some(title));
        }
        // No problem, no sentence.
        industry.record(kind.1, kind.2, Answer::bytes(400, "text/plain", CODE).odd());
        let got = unspoken(ask(&inside, kind, &call).await.expect_err(kind.0));
        assert!(
            matches!(&got, PeopleError::Refused(r) if r.title().is_none()),
            "{got:?}"
        );
    }
}

/// `signed-out` ends the login of the person a call names. A call that names
/// nobody has none to end.
#[tokio::test]
async fn signed_out_is_for_a_named_person() {
    let industry = fake().await;
    let inside = caller(&industry);
    let urn = r#"{"type":"urn:tehas:industry:signed-out","title":"Sign in again."}"#;
    for (_, method, path, _) in [LINK, EXCHANGE, READS, SIGN_OUT, FRAME] {
        // Three of them never have it.
        let answer = Answer::bytes(401, "application/problem+json", urn).odd();
        industry.record(method, path, answer);
    }
    let call = signed_in();
    for kind in FAILING {
        let got = unspoken(ask(&inside, kind, &call).await.expect_err(kind.0));
        let ends = matches!(got, PeopleError::SignedOut { endpoint } if endpoint == kind.0);
        assert_eq!(ends, kind.3, "{got:?}");
    }
    assert_eq!(inside.reads("acme", &call).await, Reads::SignedOut);
    assert_eq!(inside.reads("acme", &Call::none()).await, Reads::Unsure);
}

/// 27 says yes, no, no factory or signed out only on the exact answer.
#[tokio::test]
async fn whatever_else_27_answers_is_unsure() {
    let industry = fake().await;
    let inside = caller(&industry);
    let call = signed_in();
    let json = |text: &str| Answer::bytes(200, "application/json", text.to_owned());
    let long = format!(r#"{{"reads":"yes"}}{}"#, " ".repeat(16 << 10));
    for (answer, reads) in [
        (json(r#"{"reads":"yes"}"#), Reads::Yes),
        (json(r#"{"reads":"no"}"#), Reads::No),
        (json(r#"{"reads":"none"}"#), Reads::NoFactory),
        (json(r#"{"reads":"unsure"}"#), Reads::Unsure),
        (json(r#"{"reads":"YES"}"#).odd(), Reads::Unsure),
        (json(r#"{"reads":true}"#).odd(), Reads::Unsure),
        (json(r#"{"reads":{"yes":null}}"#).odd(), Reads::Unsure),
        (json(r#"{"reads":"no","reads":"yes"}"#), Reads::Unsure),
        (json(r#"{"reads":"yes","until":1}"#).odd(), Reads::Unsure),
        (
            Answer::bytes(200, "text/html", r#"{"reads":"yes"}"#).odd(),
            Reads::Unsure,
        ),
        (
            Answer::bytes(200, "application/problem+json", r#"{"reads":"yes"}"#).odd(),
            Reads::Unsure,
        ),
        (
            Answer::bytes(200, "application/json; charset=utf-8", r#"{"reads":"no"}"#).odd(),
            Reads::No,
        ),
        (json(r#"["yes"]"#).odd(), Reads::Unsure),
        (json(r#""yes""#).odd(), Reads::Unsure),
        (json(r#"{"reads":"yes""#).odd(), Reads::Unsure),
        (json("").odd(), Reads::Unsure),
        (json(&long), Reads::Unsure),
        (json(r#"{"reads":"yes"}"#).broken_off(), Reads::Unsure),
        (
            Answer::bytes(201, "application/json", r#"{"reads":"yes"}"#).odd(),
            Reads::Unsure,
        ),
        (Answer::problem(401, "sign-in", "No.").odd(), Reads::Unsure),
        (Answer::problem(403, "forbidden", "No."), Reads::Unsure),
        (
            Answer::problem(404, "not-found", "No.").odd(),
            Reads::Unsure,
        ),
        (Answer::problem(500, "internal", "No.").odd(), Reads::Unsure),
        (Answer::problem(503, "unavailable", "No."), Reads::Unsure),
    ] {
        let said = format!("{answer:?}");
        industry.record(READS.1, READS.2, answer);
        assert_eq!(inside.reads("acme", &call).await, reads, "{said}");
    }

    // Nothing is kept: the last word is asked for again each time.
    industry.record(READS.1, READS.2, json(r#"{"reads":"yes"}"#));
    assert_eq!(inside.reads("acme", &call).await, Reads::Yes);
    industry.record(READS.1, READS.2, json(r#"{"reads":"no"}"#));
    assert_eq!(inside.reads("acme", &call).await, Reads::No);

    // What cannot be sent is not sent in some other shape: a bad handle does
    // not ask for nobody.
    let before = industry.connections();
    for name in ["", "..", "a/b", "acme?x=1", "Acme"] {
        assert_eq!(inside.reads(name, &call).await, Reads::NoFactory, "{name}");
    }
    let odd = Call::none().person(PersonHandle::new("hush\r\nx: 1"));
    assert_eq!(inside.reads("acme", &odd).await, Reads::Unsure);
    assert_eq!(industry.connections(), before);

    industry.stop();
    assert_eq!(inside.reads("acme", &call).await, Reads::Unsure);
}

/// A refusal of 27 says why there is no word on a person, with a sentence that is
/// fit to show, where industry marks it so. Any other is a doubt that may pass, and
/// for nobody each is.
#[tokio::test]
async fn a_refusal_of_27_says_why_there_is_no_word() {
    let industry = fake().await;
    let inside = caller(&industry);
    let call = signed_in();
    let named = format!("It is {}.", made_up::HANDLE);
    let long = "a".repeat(201);
    for (status, kind, title, said) in [
        (403, "forbidden", "You may not.", Some(Some(403))),
        (503, "unavailable", "Not reached.", Some(Some(503))),
        (503, "no-way-to-tell", "Not found.", Some(None)),
        (403, "forbidden", "Two\nlines.", Some(None)),
        (403, "forbidden", named.as_str(), Some(None)),
        (403, "forbidden", long.as_str(), Some(None)),
        (403, "not-a-reader", "You may not.", None),
        (404, "forbidden", "You may not.", None),
        (502, "unavailable", "Not reached.", None),
        (503, "unsure", "Try again.", None),
        (429, "too-many", "Later.", None),
    ] {
        let answer = Answer::problem(status, kind, title);
        // Those that say nothing are none of industry's.
        let answer = if said.is_none() { answer.odd() } else { answer };
        industry.record(READS.1, READS.2, answer);
        let got = match inside.reads_said("acme", &call).await {
            None => None,
            Some(ReadsSaid::Shut(own)) => Some(own.map(|own| {
                assert_eq!(own.title(), Some(title));
                own.status().as_u16()
            })),
            Some(ReadsSaid::Word(word)) => panic!("{status} {kind}: {word:?}"),
        };
        assert_eq!(got, said, "{status} {kind} {title:?}");
        assert_eq!(inside.reads("acme", &call).await, Reads::Unsure, "{kind}");
        let nobodys = inside.reads_said("acme", &Call::none()).await;
        assert!(nobodys.is_none(), "{status} {kind}: {nobodys:?}");
    }
}

/// Every way a call fails says which call it was, nothing secret, and is not
/// tried again.
#[tokio::test]
async fn a_failed_call_is_sent_once_and_says_nothing_secret() {
    let call = signed_in();
    let long = format!("{{\"{CODE}\":\"{}\"}}", "x".repeat(16 << 10));
    for kind in FAILING {
        for (answer, quiet) in [
            (Answer::bytes(200, "application/json", "{\"hush"), false),
            (
                Answer::json(&json!({"url": 4711, "login": CODE, "code": {}})),
                false,
            ),
            (Answer::json(&json!(CODE)), false),
            (Answer::bytes(202, "application/json", "{}"), false),
            (Answer::bytes(302, "text/plain", CODE), false),
            (Answer::bytes(200, "application/json", long.clone()), false),
            (
                Answer::bytes(200, "application/json", "{\"hush").broken_off(),
                true,
            ),
            (Answer::problem(500, "hush", CODE), true),
            (Answer::problem(502, "hush", CODE), true),
            (Answer::bytes(503, "text/plain", CODE), true),
        ] {
            let industry = fake().await;
            let said = format!("{} {answer:?}", kind.0);
            industry.record(kind.1, kind.2, answer.odd());
            let inside = caller(&industry);
            let got = unspoken(ask(&inside, kind, &call).await.expect_err(kind.0));
            assert!(got.to_string().starts_with(kind.0), "{got}");
            assert_eq!(
                matches!(got, PeopleError::Quiet { .. }),
                quiet,
                "{said}: {got:?}"
            );
            only(&industry);
            assert_eq!(industry.connections(), 1, "{said}");
        }

        let garbled = FakeIndustry::garbled().await.expect("the fake binds");
        let inside = caller(&garbled);
        let got = unspoken(ask(&inside, kind, &call).await.expect_err(kind.0));
        assert!(matches!(got, PeopleError::Quiet { .. }), "{got:?}");
        assert_eq!(garbled.connections(), 1, "{}", kind.0);

        garbled.stop();
        let got = unspoken(ask(&inside, kind, &call).await.expect_err(kind.0));
        assert!(matches!(got, PeopleError::Quiet { .. }), "{got:?}");
    }
}

/// No call takes a connection an earlier one left: one that industry closed
/// meanwhile would fail a sign-in, or send its code again.
#[tokio::test]
async fn each_call_has_a_connection_of_its_own() {
    let industry = fake().await;
    let inside = caller(&industry);
    for n in 1..=3 {
        ask(&inside, EXCHANGE, &Call::none()).await.expect("26");
        assert_eq!(industry.connections(), n);
    }
}

/// The limits, by the clock of the tests: a call that is heard and not
/// answered ends by itself.
#[tokio::test]
async fn a_call_that_is_not_answered_ends_by_itself() {
    let call = signed_in();
    for (kind, limit) in [
        (LINK, 5),
        (EXCHANGE, 45),
        (READS, 10),
        (SIGN_OUT, 5),
        (FRAME, 10),
    ] {
        // Before the first byte, and in the middle of the answer.
        for answer in [Answer::never(), Answer::json(&json!({})).left_open().odd()] {
            let industry = fake().await;
            industry.record(kind.1, kind.2, answer);
            let inside = caller(&industry);
            let asked = async {
                if kind == READS {
                    assert_eq!(inside.reads("acme", &call).await, Reads::Unsure);
                    return;
                }
                let got = unspoken(ask(&inside, kind, &call).await.expect_err(kind.0));
                assert!(
                    matches!(
                        got,
                        PeopleError::Quiet {
                            why: "the time limit passed",
                            ..
                        }
                    ),
                    "{got:?}"
                );
            };
            // Once the fake has the call, the clock runs ahead.
            let heard = async {
                has_a_call(&industry).await;
                tokio::time::pause();
            };
            let began = tokio::time::Instant::now();
            tokio::join!(asked, heard);
            let took = began.elapsed();
            tokio::time::resume();
            let limit = Duration::from_secs(limit);
            assert!(
                took >= limit && took < limit + Duration::from_secs(5),
                "{}: {took:?}",
                kind.0
            );
            only(&industry);
            assert_eq!(industry.connections(), 1, "{}", kind.0);
        }
    }
}

#[tokio::test]
async fn what_is_too_long_or_no_header_is_not_sent() {
    let industry = fake().await;
    let inside = caller(&industry);
    let long = Secret::new("hush".repeat(4 << 10));
    let call = signed_in();
    let mut refused = vec![
        inside
            .sign_in_link(WEB_HOST, SITE, &long, &call)
            .await
            .map(drop),
        inside.exchange(SITE, &long, &call).await.map(drop),
        inside.frame_code(ANNEX, &long, &call).await.map(drop),
    ];
    let odd = Call::none().person(PersonHandle::new("hush\r\nx: 1"));
    for kind in [SIGN_OUT, FRAME] {
        refused.push(ask(&inside, kind, &odd).await);
    }
    let odd = Call::with_request_id("hush\r\nx: 1");
    refused.push(ask(&inside, EXCHANGE, &odd).await);
    for got in refused {
        let got = unspoken(got.expect_err("not sent"));
        assert!(matches!(got, PeopleError::NotSent { .. }), "{got:?}");
    }
    assert_eq!(industry.connections(), 0);
}
