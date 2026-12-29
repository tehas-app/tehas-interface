//! What the pages of all factories tell a person: what industry gave to them,
//! and nothing the program knows beside that. Industry filters by the person of
//! the call, so the laws here are that every such call names them, and that no
//! page has a word from anywhere else.

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tehas_interface_fake_industry::{Answer, Frame};
use tehas_interface_pages::routes::{Site, core_routes};
use tehas_interface_routes::Methods;

use super::through_industry::{CHAT, HOST, LANDING, Run, handle, open_stream};
use super::until;

const SITES: [(Site, &str); 3] = [
    (Site::Landing, LANDING),
    (Site::Chat, CHAT),
    (Site::Host, HOST),
];

/// A factory that the reader of the pages may not read. No other word of a page
/// has this in it.
pub(super) const HIDDEN: &str = "zebrafish";

/// The calls that may name nobody while somebody is signed in: the start of the
/// program, and the sign-in itself, which has no person yet. A card whose call
/// forgets the person is not in the list.
pub(super) const FOR_NOBODY: [&str; 3] = ["/v1/hello", "/v1/people/link", "/v1/people/exchange"];

/// The answers of all factories as industry gives them to who may read acme:
/// `more` stands in every text there is, and is a factory of its own beside it.
pub(super) fn answers(more: Option<&str>) -> Vec<(&'static str, Answer)> {
    let mut names = vec!["acme"];
    names.extend(more);
    let word = more.unwrap_or("so");
    let factory = |name: &&str| {
        json!({
            "name": name, "priority": "high", "tag": word, "installed": word, "running": 1,
            "cycles": 2, "plan": true, "why": word, "held": 1, "stuck": true, "stuck_for": 1,
            "blockers": [word], "problem": word,
            "alerts": [{"kind": "frozen", "since": 0, "text": word,
                "link": format!("https://forge.example.org/{word}")}],
        })
    };
    let status = json!({
        "api": 2, "at": 0, "hold": true,
        "pools": [{"name": "main", "ceiling": 4, "max_wait": 60, "running": 3,
            "factories": names.iter().map(factory).collect::<Vec<_>>()}],
        "liveness": [{"name": word, "failing_since": 0, "why": word}],
        "annexes": [{"name": "green", "factories": names, "release": "v1.1.0",
            "reachable": true, "view_list_at": 0, "fault": word}],
    });
    let row = |name: &str| {
        json!({"factory": name, "person": word, "issue": null, "pool": "main", "model": "m",
            "requests": 1, "unknown": 0, "input": 1, "output": 1, "cached": 0})
    };
    let rows: Vec<Value> = names.iter().map(|n| row(n)).collect();
    // What is in flight and the last minutes have fewer fields.
    let without = |out: &[&str]| -> Vec<Value> {
        let mut rows = rows.clone();
        for row in rows.iter_mut().filter_map(Value::as_object_mut) {
            row.retain(|field, _| !out.contains(&field.as_str()));
        }
        rows
    };
    let flights = without(&["issue", "unknown", "input", "output", "cached"]);
    let flows = without(&["issue"]);
    let at = |hour: &str| {
        let with = rows.iter().map(|r| {
            let mut r = r.clone();
            r["at"] = json!(hour);
            r
        });
        with.collect::<Vec<_>>()
    };
    let usage = json!({
        "at": "2026-11-01T10:00:00Z", "live_at": "2026-11-01T10:00:00Z", "behind_bytes": 0,
        "in_flight": flights, "last_5m": flows,
        "hours": at("2026-11-01T10"), "days": at("2026-11-01"),
        "unreadable": 2, "first_error": word,
    });
    let acts: Vec<Value> = names
        .iter()
        .map(|n| json!({"seq": 1, "at": 0, "factory": n, "issue": 7, "verb": word, "detail": word}))
        .collect();
    let line = json!({"head": word, "columns": names,
        "rows": [[word, names.iter().map(|_| json!([word, true])).collect::<Vec<_>>()]]});
    let annexes = json!({"annexes": [{"name": "green", "origin": "http://green.example",
        "view_origin": "http://green-view.example", "served": true, "pinned": "v1.1.0",
        "factories": names}]});
    let list = names.iter().map(|n| json!({"name": n, "waiting": false}));
    let repos: serde_json::Map<_, _> = names
        .iter()
        .map(|n| ((*n).to_owned(), json!(format!("example/{n}"))))
        .collect();
    let known = json!({"factories": names, "repos": repos,
        "endpoints": [{"pool": word, "url": word, "models": [word]}]});
    vec![
        ("/v1/status", Answer::json(&status)),
        ("/v1/usage", Answer::json(&usage)),
        ("/v1/live", Answer::sse(&[])),
        ("/v1/known", Answer::json(&known)),
        ("/v1/activity", Answer::json(&json!(acts))),
        ("/v1/line", Answer::json(&line)),
        ("/v1/factories", Answer::json(&Value::Array(list.collect()))),
        ("/v1/annexes", Answer::json(&annexes)),
    ]
}

/// The program over an industry that has acme and [`HIDDEN`], with every answer
/// that is of acme alone. What `hello` says, which has no person, names both.
pub(super) async fn start() -> Run {
    let run = Run::with(&["acme", HIDDEN]).await;
    let of = |rest: &str| format!("/v1/f/acme/{rest}");
    for rest in [
        "milestones",
        "releases",
        "ticket/7",
        "lines",
        "queue",
        "waits",
        "held",
    ] {
        let answer = Answer::json(&json!({"of": "acme"}));
        run.fake().record("GET", &of(rest), answer);
    }
    let event = Frame::Event {
        id: None,
        event: Some("presence".to_owned()),
        data: "{}".to_owned(),
    };
    for rest in ["ticket/7/events", "events"] {
        let answer = Answer::sse(std::slice::from_ref(&event));
        run.fake().record("GET", &of(rest), answer);
    }
    run
}

/// Every address of every site that answers a `GET`, of acme and ticket 7.
pub(super) fn addresses() -> Vec<(&'static str, String)> {
    let mut all = Vec::new();
    for (site, host) in SITES {
        for route in core_routes(site) {
            let is = route.registration;
            let gets = match &is.methods {
                Methods::Only(m) => m.iter().any(|m| m.name() == "GET"),
                _ => true,
            };
            if !gets {
                continue;
            }
            let mut path = is.prefix.as_str().to_owned();
            for (name, value) in [
                ("{factory}", "acme"),
                ("{n}", "7"),
                ("{id}", "1"),
                ("{part}", "green"),
                ("{view}", "main"),
            ] {
                path = path.replace(name, value);
            }
            assert!(!path.contains('{'), "a name that is not known here: {path}");
            if path.ends_with("/events") {
                path.push_str("?viewer=w1&tail=1");
            }
            all.push((host, path));
        }
    }
    all
}

/// The whole of what each address says to `cookies`, one for each site.
pub(super) async fn said(run: &Run, cookies: Option<&[String; 3]>) -> Vec<(String, String)> {
    let mut all = Vec::new();
    for (host, path) in addresses() {
        let site = SITES.iter().position(|(_, h)| *h == host).expect("a site");
        let cookie = cookies.map(|c| c[site].as_str());
        let got = run.get(host, &path, cookie);
        let got = tokio::time::timeout(Duration::from_secs(20), got).await;
        let got = got.unwrap_or_else(|_| panic!("{host}{path} did not end"));
        all.push((
            format!("{host}{path}"),
            format!("{:?}\n{}", got.headers, got.body),
        ));
    }
    all
}

/// A person who may not read a factory meets its name nowhere, and neither does
/// a visitor. Industry's answers without a person hold it here, as `hello` does,
/// so a page that asks for nobody, or draws from what the program itself knows,
/// is found; and each call says for whom it is.
#[tokio::test]
async fn no_page_names_a_factory_its_reader_may_not_read() {
    let run = start().await;
    let me = handle('a');
    for (path, answer) in answers(Some(HIDDEN)) {
        run.fake().record("GET", path, answer);
    }
    for (path, answer) in answers(None) {
        run.fake().record_for(&me, "GET", path, answer);
    }
    run.signs_in("person-1", &me);
    let landing = run.sign_in(LANDING).await;
    let cookies = [
        landing.clone(),
        run.session_on(CHAT, &landing).await,
        run.session_on(HOST, &landing).await,
    ];
    let before = run.fake().requests().len();
    let pages = said(&run, Some(&cookies)).await;
    for (at, page) in &pages {
        assert!(!page.contains(HIDDEN), "{at}: {page}");
    }
    let of = |at: &str| &pages.iter().find(|(a, _)| a == at).expect("a page").1;
    for at in [LANDING, CHAT] {
        assert!(of(&format!("{at}/")).contains("/factory/acme"), "{at}");
    }
    for call in &run.fake().requests()[before..] {
        let who = call.header("x-industry-person");
        let nobody = FOR_NOBODY.contains(&&*call.path) || call.path.starts_with("/v1/public/");
        assert_eq!(who, (!nobody).then_some(&*me), "{}", call.path);
    }

    // Who may read it does meet it, so the pages would have shown it.
    let other = handle('b');
    for (path, answer) in answers(Some(HIDDEN)) {
        run.fake().record_for(&other, "GET", path, answer);
    }
    run.signs_in("person-2", &other);
    let theirs = run.sign_in(LANDING).await;
    for path in ["/", "/room", "/usage.json"] {
        let got = run.get(LANDING, path, Some(&theirs)).await;
        assert!(got.body.contains(HIDDEN), "{path}: {}", got.body);
    }

    // For a visitor industry has what anybody may read.
    for (path, answer) in answers(None) {
        run.fake().record("GET", path, answer);
    }
    let before = run.fake().requests().len();
    for (at, page) in said(&run, None).await {
        assert!(!page.contains(HIDDEN), "{at}: {page}");
    }
    for call in &run.fake().requests()[before..] {
        assert_eq!(call.header("x-industry-person"), None, "{}", call.path);
    }
    run.stop().await;
}

/// The value a page says it was drawn by.
fn drawn_by(page: &str) -> &str {
    let (_, rest) = page.split_once(" data-seen=\"").expect("a value");
    rest.split_once('"').expect("its end").0
}

/// The landing page has the one value of the answers it is made of. Where they
/// differ, or one of them waits, it says that something may be missing. The file
/// that its script polls has the value too.
#[tokio::test]
async fn the_landing_page_says_by_which_rights_it_was_drawn() {
    const ONE: &str = "whole 00000000000000aa";
    const OTHER: &str = "whole 00000000000000bb";
    const OPEN: &str = "waiting 00000000000000aa";
    let run = start().await;
    run.signs_in("person-1", &handle('a'));
    let cookie = run.sign_in(LANDING).await;
    let all = answers(None);
    let paths: Vec<&str> = all.iter().map(|(path, _)| *path).collect();
    let of_the_page = |path: &&str| !["/v1/live", "/v1/factories"].contains(path);
    let few = "What is missing comes by itself.";
    let mut asked = 0;
    for odd in paths.into_iter().filter(of_the_page) {
        for (value, drawn, waits) in [(ONE, ONE, false), (OTHER, "", true), (OPEN, "", true)] {
            for (path, answer) in answers(None) {
                let seen = if path == odd { value } else { ONE };
                run.fake().record("GET", path, answer.seen(seen));
            }
            let page = run.get(LANDING, "/", Some(&cookie)).await;
            assert_eq!(drawn_by(&page.body), drawn, "{odd} {value}");
            assert_eq!(page.body.contains(few), waits, "{odd} {value}");
            asked += 1;
        }
        // A read that brought nothing says nothing, but for the list of the
        // factories itself.
        run.fake()
            .record("GET", odd, Answer::problem(503, "x", "x").odd());
        let page = run.get(LANDING, "/", Some(&cookie)).await;
        assert_eq!(drawn_by(&page.body), ONE, "{odd}");
        assert_eq!(page.body.contains(few), odd == "/v1/known", "{odd}");
    }
    assert_eq!(asked, 18);
    for (path, answer) in answers(None) {
        run.fake().record("GET", path, answer.seen(OPEN));
    }
    let page = run.get(LANDING, "/", Some(&cookie)).await;
    assert_eq!(
        (drawn_by(&page.body), page.body.contains(few)),
        (OPEN, true)
    );
    let numbers = run.get(LANDING, "/usage.json", Some(&cookie)).await;
    let numbers: Value = serde_json::from_str(&numbers.body).expect("JSON");
    assert_eq!(numbers["seen"], OPEN);
    // How many lines did not read is a number of all factories' and names none:
    // nothing beside it says which line, of which file or of whom.
    assert_eq!(numbers["unreadable"], 2);
    let words: Vec<&String> = numbers.as_object().expect("an object").keys().collect();
    assert_eq!(
        words,
        [
            "at",
            "live_at",
            "behind_bytes",
            "unreadable",
            "age_seconds",
            "panel",
            "seen"
        ]
    );
    let panel = numbers["panel"].as_str().expect("a panel");
    let note = "<p class=\"usage-note\">2 lines did not read and are not counted.</p>";
    assert_eq!(panel.matches("did not read").count(), 1, "{panel}");
    assert!(panel.contains(note), "{panel}");
    run.stop().await;
}

/// The stream of all factories says by which rights its numbers are. When that
/// changes, what it held goes at once: the next second waits for numbers that
/// were read after it.
#[tokio::test]
async fn a_live_stream_drops_numbers_of_other_rights() {
    let run = start().await;
    run.signs_in("person-1", &handle('a'));
    let cookie = run.sign_in(LANDING).await;
    let late = Duration::from_millis(300);
    let usage = |seen: &str| {
        let (_, usage) = answers(None).swap_remove(1);
        run.fake()
            .record("GET", "/v1/usage", usage.seen(seen).after(late));
    };
    let event = |event: &str, data: &str| Frame::Event {
        id: None,
        event: Some(event.to_owned()),
        data: data.to_owned(),
    };
    let line = r#"{"at":"2026-11-01T10:00:01Z","live_at":null,"in_flight":[],"seconds":null}"#;
    let (one, other) = ("whole 00000000000000aa", "whole 00000000000000bb");
    for (seen, same) in [(one, true), (other, false)] {
        usage(one);
        let data = format!(r#"{{"seen":"{seen}"}}"#);
        let frames = [event("seen", &data), event("second", line)];
        let live = Answer::sse(&frames).left_open();
        run.fake().record("GET", "/v1/live", live);
        let reads = || run.fake().arrived("GET", "/v1/usage");
        let before = reads();
        let mut s = open_stream(run.port, "/live", Some(&cookie)).await;
        let mut got = String::new();
        let mut buffer = [0; 4096];
        let wanted = format!("event: seen\ndata: {data}\n\n");
        let after = |got: &str| got.split_once(&wanted).map(|(_, after)| after.to_owned());
        let enough = async {
            use tokio::io::AsyncReadExt;
            while !after(&got).is_some_and(|a| a.contains("\n\n")) {
                let n = s.read(&mut buffer).await.expect("it reads");
                assert!(n > 0, "it ended: {got}");
                got.push_str(&String::from_utf8_lossy(&buffer[..n]));
            }
        };
        tokio::time::timeout(Duration::from_secs(10), enough)
            .await
            .expect("the second after it");
        assert!(got.contains("event: second"), "{got}");
        let next = after(&got).expect("the word");
        assert_eq!(next.contains("event: second"), same, "{next}");
        assert_eq!(next.contains(": keep"), !same, "{next}");
        // They are read anew at once, and not with the next regular read.
        if !same {
            let asked = Instant::now();
            until("new numbers", || reads() == before + 2).await;
            assert!(asked.elapsed() < Duration::from_secs(2), "it waited");
        } else {
            assert_eq!(reads(), before + 1);
        }
    }
    run.stop().await;
}

/// A person who may read no factory is told so and has no panel of what
/// factories did. The chat's list says by its status whether one may still come.
#[tokio::test]
async fn who_may_read_none_is_told_so_once_it_is_known() {
    let run = start().await;
    run.signs_in("person-1", &handle('a'));
    let cookie = run.sign_in(LANDING).await;
    let chat = run.session_on(CHAT, &cookie).await;
    let none = json!({"factories": [], "repos": {}, "endpoints": []});
    for (path, body) in [
        ("/v1/known", none),
        ("/v1/status", json!({"api": 2, "at": 0, "pools": []})),
        ("/v1/activity", json!([])),
        ("/v1/factories", json!([])),
    ] {
        run.fake().record("GET", path, Answer::json(&body));
    }
    let page = run.get(LANDING, "/", Some(&cookie)).await.body;
    assert!(
        page.contains("No factory here that you may read."),
        "{page}"
    );
    for word in ["id=\"activity\"", "No pools.", "What is missing"] {
        assert!(!page.contains(word), "{word}: {page}");
    }
    for (seen, status) in [
        ("whole 00000000000000aa", 200),
        ("waiting 00000000000000aa", 202),
    ] {
        let list = Answer::json(&json!([])).seen(seen);
        run.fake().record("GET", "/v1/factories", list);
        let got = run.get(CHAT, "/api/factories", Some(&chat)).await;
        assert_eq!((got.status, &*got.body), (status, "[]"), "{seen}");
    }
    run.stop().await;
}

/// The landing page links the chat of a factory by what the person may read, and
/// not by what else a page has of the factory.
#[tokio::test]
async fn the_landing_page_links_no_chat_of_a_factory_that_may_not_be_named() {
    let run = start().await;
    run.signs_in("person-1", &handle('a'));
    let cookie = run.sign_in(LANDING).await;
    let status = |more| {
        answers(more)
            .into_iter()
            .find(|(at, _)| *at == "/v1/status")
    };
    for (more, links) in [(None, false), (Some(HIDDEN), true)] {
        for (path, answer) in answers(more) {
            run.fake().record("GET", path, answer);
        }
        let (path, both) = status(Some(HIDDEN)).expect("the status");
        run.fake().record("GET", path, both);
        let page = run.get(LANDING, "/", Some(&cookie)).await;
        assert_eq!(page.status, 200, "{}", page.body);
        assert!(page.body.contains("/#acme\""), "{}", page.body);
        assert_eq!(page.body.contains(&format!("/#{HIDDEN}\"")), links);
    }
    run.stop().await;
}
