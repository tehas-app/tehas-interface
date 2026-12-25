//! The person a press names (tehas-app/tehas-interface#149): a page drawn for
//! one person whose press goes out with another's session does nothing, on any
//! route. The rule and its words are industry's (`check_named` of its `web.rs`).

use serde_json::json;
use tehas_interface_fake_industry::{Answer, Seen};
use tehas_interface_inside::{ACCOUNT_HEADER, LOGIN_HEADER, OTHER_PERSON_HEADER};

use super::sessions::{Got, Seated, ask, hold_refusal};
use super::through_industry::{Run, handle};

const LANDING: &str = "industry.example";
const CHAT: &str = "chat.example";
const HOST: &str = "acme-host.example";

/// Each kind of press the pages send, on the sites that have it; and routes nobody has yet,
/// since the rule is no route's own.
const PRESSES: [(&str, &str, &str); 12] = [
    (LANDING, "POST", "/api/acme/ticket/7/act"),
    (LANDING, "POST", "/factory/acme/milestones"),
    (LANDING, "POST", "/api/acme/of-tomorrow"),
    (CHAT, "POST", "/api/acme/ticket/7/act"),
    (CHAT, "POST", "/api/acme/say"),
    (CHAT, "POST", "/api/acme/waits"),
    (CHAT, "POST", "/api/acme/queue"),
    (CHAT, "POST", "/api/acme/control"),
    (CHAT, "DELETE", "/api/acme/of-tomorrow"),
    (HOST, "POST", "/api/ticket/7/act"),
    (HOST, "PUT", "/host/thing"),
    (LANDING, "POST", "/relay/green/f/acme/drafts"),
];

/// What the pages' scripts read, streams among them.
const READS: [(&str, &str, &str); 10] = [
    (LANDING, "GET", "/usage.json"),
    (LANDING, "GET", "/factory/acme/usage.json"),
    (LANDING, "GET", "/factory/acme/milestones.json"),
    (LANDING, "GET", "/live"),
    (LANDING, "GET", "/relay/green/x"),
    (LANDING, "GET", "/favicon.svg"),
    (CHAT, "GET", "/api/factories"),
    (CHAT, "GET", "/api/acme/waits"),
    (CHAT, "GET", "/api/acme/events?viewer=w1&tail=5"),
    (HOST, "GET", "/api/ticket/7/events"),
];

const SENTENCE: &str = "You are signed in as person-2 now, so nothing was posted. \
                        Load the page again to go on as person-2.";

/// What a read is told instead.
const READ: [(&str, &str); 2] = [
    (
        "so nothing was posted. Load the page again to go on as",
        "and this page was drawn for somebody else. Load the page again to go on as",
    ),
    (
        "so nothing was posted",
        "and this page was drawn for a different one",
    ),
];

/// `got` is the 409 that says that somebody else is signed in, in the words of a press
/// or of a read, and by its header.
fn hold_other(got: &Got, method: &str, sentence: &str) {
    let mut words = sentence.to_owned();
    if method == "GET" {
        let told = READ.iter().find(|(press, _)| words.contains(press));
        let (press, read) = told.expect("the words of a press");
        words = words.replace(press, read);
    }
    hold_refusal(got, 409, &words);
    assert_eq!(got.header(OTHER_PERSON_HEADER), Some("true"), "{got:?}");
}

/// The program with a public route of industry behind it, and `person-2`
/// signed in.
async fn signed_in() -> (Seated, String) {
    let seated = Seated::start().await;
    let answer = Answer::json(&json!({"done": true}));
    seated.fake.record_prefix("GET /v1/public", answer);
    let cookie = seated.sign_in(LANDING, "again").await;
    (seated, cookie)
}

/// The calls that were carried to industry.
fn carried(seated: &Seated) -> Vec<Seen> {
    let mut seen = seated.fake.requests();
    seen.retain(|call| call.path.starts_with("/v1/public/"));
    seen
}

async fn press(
    seated: &Seated,
    (host, method, path): (&str, &str, &str),
    cookie: &str,
    name: Option<&str>,
) -> Got {
    let mut with = vec![("cookie", cookie)];
    with.extend(name.map(|name| (LOGIN_HEADER, name)));
    seated.ask(host, method, path, &with).await
}

#[tokio::test]
async fn a_press_for_another_person_does_nothing_and_says_why() {
    let (seated, cookie) = signed_in().await;
    for at in PRESSES {
        for name in ["person-1", "", "person-22"] {
            let got = press(&seated, at, &cookie, Some(name)).await;
            hold_other(&got, at.1, SENTENCE);
            assert!(got.body.contains("urn:tehas:industry:conflict"), "{got:?}");
            // Under the relay it is the relay's own word, or the framed view
            // would take it for its annex's answer.
            let relays = at.2.starts_with("/relay/").then_some("refused");
            assert_eq!(got.header("x-industry-relay"), relays, "{at:?}");
        }
    }
    // Since the start industry was asked for its hello and nothing else.
    let asked = seated.fake.requests();
    let asked: Vec<&str> = asked.iter().map(|call| call.path.as_str()).collect();
    assert_eq!(asked, ["/v1/hello"]);
    seated.stop().await;
}

const OTHER_ACCOUNT: &str = "You are signed in to another account now, so nothing was posted. \
                             Load the page again to go on.";

/// A press of a page of one account does nothing with the session of another one of
/// the same login, on any route and under the relay, and so it is with a read and a
/// stream. A page with a number is not of a sign-in without one. Where the page has
/// none, or an empty one, the login alone decides.
#[tokio::test]
async fn a_press_for_another_account_of_the_same_login_does_nothing() {
    for own in [Some("4712"), None] {
        let run = Run::with(&["acme"]).await;
        let mut who = json!({"login": "person-1", "handle": handle('b'), "ends_at": null});
        if let Some(own) = own {
            who["account"] = json!(own);
        }
        run.fake()
            .record("POST", "/v1/people/exchange", Answer::json(&who));
        let landing = run.sign_in(LANDING).await;
        let chat = run.session_on(CHAT, &landing).await;
        let host = run.session_on(HOST, &landing).await;
        let before = run.fake().requests().len();
        for (at, method, path) in PRESSES.into_iter().chain(READS) {
            let cookie = match at {
                LANDING => &landing,
                CHAT => &chat,
                _ => &host,
            };
            for (login, account, refused) in [
                (Some("person-1"), Some("4711"), true),
                (Some("PERSON-1"), Some("471"), true),
                (None, Some("4711"), true),
                (Some("person-1"), Some("4712"), own.is_none()),
                (Some("person-1"), None, false),
                (Some("person-1"), Some(""), false),
            ] {
                let mut with = vec![("cookie", cookie.as_str())];
                with.extend(login.map(|login| (LOGIN_HEADER, login)));
                with.extend(account.map(|account| (ACCOUNT_HEADER, account)));
                let asked = run.fake().requests().len();
                let got = ask(run.port, at, method, path, &with).await;
                if refused {
                    hold_other(&got, method, OTHER_ACCOUNT);
                    let relays = path.starts_with("/relay/").then_some("refused");
                    assert_eq!(got.header("x-industry-relay"), relays, "{path}");
                    assert_eq!(run.fake().requests().len(), asked, "{path}");
                } else {
                    assert!(!got.body.contains("You are signed in"), "{path}: {got:?}");
                    assert_eq!(got.header(OTHER_PERSON_HEADER), None, "{path}");
                }
            }
            // Another login is told by its name, whatever the number.
            for account in ["4711", "4712"] {
                let with = [
                    ("cookie", cookie.as_str()),
                    (LOGIN_HEADER, "person-2"),
                    (ACCOUNT_HEADER, account),
                ];
                let got = ask(run.port, at, method, path, &with).await;
                hold_other(&got, method, &SENTENCE.replace("person-2", "person-1"));
            }
        }
        for call in run.fake().requests().into_iter().skip(before) {
            assert_eq!(call.header(ACCOUNT_HEADER), None, "{call:?}");
        }
        run.stop().await;
    }
}

/// The same person in other letters, and a press that names nobody, are taken
/// alike, and neither is stopped for its person.
#[tokio::test]
async fn a_press_for_its_own_person_or_for_nobody_goes_on() {
    let (seated, cookie) = signed_in().await;
    for at in PRESSES {
        let mut said = Vec::new();
        for name in [None, Some("person-2"), Some("PerSon-2")] {
            let got = press(&seated, at, &cookie, name).await;
            assert!(!got.body.contains("signed in as"), "{at:?}: {got:?}");
            said.push((got.status, got.body));
        }
        assert!(said.iter().all(|s| *s == said[0]), "{at:?}: {said:?}");
    }
    seated.stop().await;
}

/// A live stream that a page asks for is not opened with the session of another
/// person, or of another account of the same login, and industry is asked nothing. So it
/// is with the file by which an open page asks whose it is. It is
/// for the page's own person, and with no session the name changes nothing.
#[tokio::test]
async fn a_stream_for_another_person_is_not_opened() {
    let run = Run::with(&["acme"]).await;
    let who =
        json!({"login": "person-1", "handle": handle('b'), "ends_at": null, "account": "4712"});
    run.fake()
        .record("POST", "/v1/people/exchange", Answer::json(&who));
    let landing = run.sign_in(LANDING).await;
    let chat = run.session_on(CHAT, &landing).await;
    let host = run.session_on(HOST, &landing).await;
    for (at, path, cookie) in [
        (LANDING, "/live", &landing),
        (LANDING, "/factory/acme/live", &landing),
        (CHAT, "/api/acme/events?viewer=w1&tail=5", &chat),
        (CHAT, "/api/acme/ticket/7/events", &chat),
        (HOST, "/api/ticket/7/events", &host),
        (LANDING, "/favicon.svg", &landing),
        (CHAT, "/favicon.svg", &chat),
        (HOST, "/favicon.svg", &host),
    ] {
        let named = SENTENCE.replace("person-2", "person-1");
        for (login, account, refusal) in [
            ("person-2", "4712", Some(&*named)),
            ("person-1", "4711", Some(OTHER_ACCOUNT)),
            ("person-1", "4712", None),
        ] {
            let with = [
                ("cookie", cookie.as_str()),
                (LOGIN_HEADER, login),
                (ACCOUNT_HEADER, account),
            ];
            let asked = run.fake().requests().len();
            let got = ask(run.port, at, "GET", path, &with).await;
            match refusal {
                Some(words) => {
                    hold_other(&got, "GET", words);
                    assert!(got.body.contains("urn:tehas:industry:conflict"), "{got:?}");
                    assert_eq!(run.fake().requests().len(), asked, "{path}");
                }
                None => assert_ne!(got.status, 409, "{path}: {got:?}"),
            }
        }
        let nobody = [(LOGIN_HEADER, "person-1"), (ACCOUNT_HEADER, "4711")];
        let got = ask(run.port, at, "GET", path, &nobody).await;
        assert_ne!(got.status, 409, "{path}: {got:?}");
    }
    run.stop().await;
}

/// The sign-in's own routes are compared with nobody, and the calls
/// of programs are refused as programs' whomever they name.
#[tokio::test]
async fn the_sign_in_and_a_programs_call_are_left_alone() {
    let (seated, cookie) = signed_in().await;
    let name = Some("person-1");
    for (at, want) in [
        ((LANDING, "GET", "/auth/signin"), 303),
        ((LANDING, "POST", "/annex/obeya/take"), 404),
        ((LANDING, "POST", "/auth/signout"), 303),
    ] {
        let origin = format!("http://{LANDING}");
        let mut with = vec![("cookie", cookie.as_str()), ("origin", origin.as_str())];
        with.extend(name.map(|name| (LOGIN_HEADER, name)));
        let got = seated.ask(at.0, at.1, at.2, &with).await;
        assert_eq!(got.status, want, "{at:?}: {}", got.body);
    }
    seated.stop().await;
}

/// The header goes no further than the program: industry never sees it on the
/// route that is carried.
#[tokio::test]
async fn the_named_person_is_passed_on_to_nobody() {
    let (seated, cookie) = signed_in().await;
    let at = ("acme.example", "GET", "/host/thing");
    press(&seated, at, &cookie, Some("PERSON-2")).await;
    let seen = carried(&seated);
    assert_eq!(seen.len(), 1);
    for call in seen {
        assert_eq!(call.header(LOGIN_HEADER), None, "{call:?}");
        let said = format!("{call:?}");
        assert!(!said.contains("PERSON-2"), "{said}");
    }
    seated.stop().await;
}

/// Only the program says that somebody else is signed in: an answer that it passes on
/// says so to no page.
#[tokio::test]
async fn an_answer_that_is_passed_on_is_of_nobody_else() {
    let seated = Seated::start().await;
    let answer = Answer::problem(409, "conflict", "Taken.").header(OTHER_PERSON_HEADER, "true");
    let answer = answer.header("x-of-industry", "1");
    seated.fake.record_prefix("GET /v1/public", answer);
    let cookie = seated.sign_in(LANDING, "again").await;
    let at = ("acme.example", "GET", "/host/thing");
    let got = press(&seated, at, &cookie, Some("person-2")).await;
    hold_refusal(&got, 409, "Taken.");
    assert_eq!(got.header("x-of-industry"), Some("1"), "{got:?}");
    assert_eq!(got.header(OTHER_PERSON_HEADER), None, "{got:?}");
    seated.stop().await;
}

/// It is no sign-in: with no session the name opens nothing, and changes no
/// answer.
#[tokio::test]
async fn the_named_person_is_no_sign_in() {
    let (seated, _) = signed_in().await;
    let at = (CHAT, "POST", "/api/acme/say");
    for name in [None, Some("person-2")] {
        let got = press(&seated, at, "", name).await;
        hold_refusal(&got, 401, "sign in first");
    }
    seated.stop().await;
}

/// The header is read in one place, the check that refuses, so it is in no log
/// line and nobody is taken from it. The one of the account likewise.
#[test]
fn the_named_person_is_read_in_one_place() {
    fn sources(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sources(&path, out);
            } else if path.extension().is_some_and(|x| x == "rs") {
                out.push(path);
            }
        }
    }
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut found = Vec::new();
    for krate in std::fs::read_dir(&crates).unwrap() {
        let src = krate.unwrap().path().join("src");
        let mut files = Vec::new();
        if src.is_dir() {
            sources(&src, &mut files);
        }
        for file in files {
            for line in std::fs::read_to_string(&file).unwrap().lines() {
                let line = line.trim();
                let named = [
                    "LOGIN_HEADER",
                    LOGIN_HEADER,
                    "ACCOUNT_HEADER",
                    ACCOUNT_HEADER,
                ];
                let names = named.iter().any(|name| line.contains(name));
                if names && !line.starts_with("//") && !line.contains("use ") {
                    let name = file.strip_prefix(&crates).unwrap().display().to_string();
                    found.push(format!("{name}: {line}"));
                }
            }
        }
    }
    found.sort();
    assert_eq!(
        found,
        [
            "inside/src/lib.rs: ACCOUNT_HEADER, CALLER_HEADER, CALLER_WORD, LOGIN_HEADER, OTHER_PERSON_HEADER, PRESS_HEADER,",
            "inside/src/public.rs: ACCOUNT_HEADER,",
            "inside/src/public.rs: LOGIN_HEADER,",
            "inside/src/public.rs: pub const ACCOUNT_HEADER: &str = \"x-industry-account\";",
            "inside/src/public.rs: pub const LOGIN_HEADER: &str = \"x-industry-login\";",
            "program/src/named.rs: let account = request.headers().get(ACCOUNT_HEADER);",
            "program/src/named.rs: let login = request.headers().get(LOGIN_HEADER);",
        ]
    );
}
