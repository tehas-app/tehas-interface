//! The person a press names (tehas-app/tehas-interface#149): a page drawn for
//! one person whose press goes out with another's session does nothing, on any
//! route. The rule and its words are industry's (`check_named` of its `web.rs`).

use serde_json::json;
use tehas_interface_fake_industry::{Answer, Seen};
use tehas_interface_inside::LOGIN_HEADER;

use super::sessions::{Got, Seated, hold_refusal};

const LANDING: &str = "industry.example";
const CHAT: &str = "chat.example";
const HOST: &str = "acme-host.example";

/// Each kind of press the pages send, on the sites that have it; a message and
/// a host route, which are carried to industry; and two routes nobody has yet,
/// since the rule is no route's own.
const PRESSES: [(&str, &str, &str); 13] = [
    (LANDING, "POST", "/api/acme/ticket/7/act"),
    (LANDING, "POST", "/factory/acme/milestones"),
    (LANDING, "POST", "/api/acme/of-tomorrow"),
    (CHAT, "POST", "/api/acme/ticket/7/act"),
    (CHAT, "POST", "/api/acme/say"),
    (CHAT, "POST", "/api/acme/waits"),
    (CHAT, "POST", "/api/acme/queue"),
    (CHAT, "POST", "/api/acme/control"),
    (CHAT, "POST", "/api/acme/messages"),
    (CHAT, "DELETE", "/api/acme/of-tomorrow"),
    (HOST, "POST", "/api/ticket/7/act"),
    (HOST, "PUT", "/host/thing"),
    (LANDING, "POST", "/relay/green/f/acme/drafts"),
];

const SENTENCE: &str = "You are signed in as person-2 now, so nothing was posted. \
                        Load the page again to go on as person-2.";

/// The program with a public route of industry behind it, and `person-2`
/// signed in.
async fn signed_in() -> (Seated, String) {
    let seated = Seated::start().await;
    let answer = Answer::json(&json!({"done": true}));
    for method in ["POST", "PUT", "GET"] {
        let prefix = format!("{method} /v1/public");
        seated.fake.record_prefix(&prefix, answer.clone());
    }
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
            hold_refusal(&got, 409, SENTENCE);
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

/// The same person in other letters, and a press that names nobody, are taken
/// alike, and neither is stopped for its person.
#[tokio::test]
async fn a_press_for_its_own_person_or_for_nobody_goes_on() {
    let (seated, cookie) = signed_in().await;
    for at in PRESSES {
        let mut said = Vec::new();
        for name in [None, Some("person-2"), Some("PerSon-2")] {
            let before = carried(&seated).len();
            let got = press(&seated, at, &cookie, name).await;
            assert!(!got.body.contains("signed in as"), "{at:?}: {got:?}");
            said.push((got.status, got.body, carried(&seated).len() - before));
        }
        assert!(said.iter().all(|s| *s == said[0]), "{at:?}: {said:?}");
    }
    // A message is carried to industry: it was done.
    let before = carried(&seated).len();
    let message = (CHAT, "POST", "/api/acme/messages");
    let got = press(&seated, message, &cookie, Some("PERSON-2")).await;
    assert_eq!((got.status, carried(&seated).len() - before), (200, 1));
    seated.stop().await;
}

/// A read, the sign-in's own routes and an annex's call are compared with
/// nobody.
#[tokio::test]
async fn a_read_the_sign_in_and_an_annexs_call_are_left_alone() {
    let (seated, cookie) = signed_in().await;
    let name = Some("person-1");
    for (at, want) in [
        ((LANDING, "GET", "/room"), 200),
        ((LANDING, "POST", "/annex/obeya/take"), 200),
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

/// The header goes no further than the program: industry, and an annex behind
/// it, never see it, on any route that is carried.
#[tokio::test]
async fn the_named_person_is_passed_on_to_nobody() {
    let (seated, cookie) = signed_in().await;
    let calls = [
        (CHAT, "POST", "/api/acme/messages"),
        (HOST, "PUT", "/host/thing"),
        (LANDING, "POST", "/annex/obeya/f/acme/ticket/7/act"),
        (HOST, "GET", "/host/thing"),
    ];
    for at in calls {
        press(&seated, at, &cookie, Some("PERSON-2")).await;
    }
    let seen = carried(&seated);
    assert_eq!(seen.len(), calls.len());
    for call in seen {
        assert_eq!(call.header(LOGIN_HEADER), None, "{call:?}");
        let said = format!("{call:?}");
        assert!(!said.contains("PERSON-2"), "{said}");
    }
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
/// line and nobody is taken from it.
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
                let names = line.contains("LOGIN_HEADER") || line.contains(LOGIN_HEADER);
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
            "inside/src/public.rs: const STRIPPED: [&str; 3] = [\"x-industry-person\", \"x-industry-viewer\", LOGIN_HEADER];",
            "inside/src/public.rs: pub const LOGIN_HEADER: &str = \"x-industry-login\";",
            "program/src/named.rs: let named = request.headers().get(LOGIN_HEADER)?;",
        ]
    );
}
