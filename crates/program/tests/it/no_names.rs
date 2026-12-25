//! What somebody who is not signed in is told by the program, over an industry
//! that gives everything to whoever asks: no name of a person, no sentence that
//! somebody wrote and no text of an error. Every address of the table is asked,
//! so a new one is too. Who is signed in and may read the factory finds each
//! word, so that each is one that could be told.

use std::collections::BTreeSet;

use serde_json::{Value, json};
use tehas_interface_fake_industry::Answer;

use super::through_industry::{CHAT, HOST, LANDING, Run, handle};
use super::whose::{answers, said, start};

/// What every planted word begins with.
const WORD: &str = "who-";

fn words(text: &str) -> BTreeSet<String> {
    let part = |c: &char| c.is_ascii_alphanumeric() || *c == '-';
    let starts = text.match_indices(WORD);
    starts
        .map(|(at, _)| text[at..].chars().take_while(part).collect())
        .collect()
}

/// Industry, with a word wherever a page may draw a person or a sentence.
fn fill(run: &Run, milestones: &Value) {
    for (path, answer) in answers(None) {
        run.fake().record("GET", path, answer);
    }
    let status = json!({
        "api": 2, "at": 1,
        "pools": [{"name": "main", "ceiling": 4, "max_wait": 60, "factories": [{
            "name": "acme", "priority": "high", "tag": "v1.0.0", "installed": "v1.0.0",
            "running": 1, "cycles": 2, "plan": true, "why": "fair share", "held": 0,
            "stuck": true, "stuck_for": 9, "blockers": ["who-blocker"],
            "problem": "who-problem",
            "alerts": [{"kind": "paused", "since": 1, "text": "who-pause",
                "link": "https://forge.example.org/who-link"}],
        }]}],
        "liveness": [{"name": "gateway", "failing_since": 1, "why": "who-liveness"}],
        "annexes": [{"name": "green", "factories": ["acme"], "release": null,
            "reachable": false, "view_list_at": null, "fault": "who-fault"}],
    });
    let row = |person: &str, at: &str| {
        json!({"factory": "acme", "person": person, "issue": null, "pool": "main", "model": "m",
            "at": at, "requests": 1, "unknown": 0, "input": 20, "output": 5, "cached": 0})
    };
    let usage = json!({
        "at": "2026-11-01T12:00:00Z", "live_at": null, "behind_bytes": 0, "in_flight": [],
        "last_5m": [], "unreadable": 0, "first_error": null,
        "hours": [row("who-hours-1", "2026-11-01T11"), row("who-hours-2", "2026-11-01T11")],
        "days": [row("who-days", "2026-11-01")],
    });
    let acts = json!([{"seq": 1, "at": 1, "factory": "acme", "issue": 7, "verb": "who-verb",
        "detail": "who-detail"}]);
    for (path, body) in [
        ("/v1/status", &status),
        ("/v1/usage", &usage),
        ("/v1/activity", &acts),
        ("/v1/f/acme/milestones", milestones),
    ] {
        run.fake().record("GET", path, Answer::json(body));
    }
}

fn found(all: &[(String, String)]) -> BTreeSet<String> {
    all.iter().flat_map(|(_, text)| words(text)).collect()
}

#[tokio::test]
async fn nobody_is_told_of_a_person() {
    let run = start().await;
    run.signs_in("person-1", &handle('a'));
    let landing = run.sign_in(LANDING).await;
    let cookies = [
        landing.clone(),
        run.session_on(CHAT, &landing).await,
        run.session_on(HOST, &landing).await,
    ];
    let pressed = json!({"view": {"repo": "example/acme", "pending": {"version": "0.9.0",
        "pull": 12, "pressed_by": "who-pressed"}}});
    let failed = json!({"error": "/srv/who-path did not open"});
    let always = [
        "blocker", "days", "detail", "fault", "hours-1", "hours-2", "link", "liveness", "pause",
        "problem", "verb",
    ];
    for (milestones, of_them, nobodys) in [
        (&pressed, "pressed", "\"pressed_by\":\"\""),
        (&failed, "path", "There are no milestones to show now."),
    ] {
        fill(&run, milestones);
        let planted = always.iter().chain([&of_them]);
        let planted: BTreeSet<String> = planted.map(|w| format!("{WORD}{w}")).collect();
        let theirs = said(&run, Some(&cookies)).await;
        assert_eq!(found(&theirs), planted, "a word nobody could be told");

        let all = said(&run, None).await;
        for (at, page) in &all {
            assert_eq!(words(page), BTreeSet::new(), "{at}: {page}");
        }
        // Nobody has the pages, and they say what they can.
        let page = |path: &str| {
            let at = format!("{LANDING}/factory/acme{path}");
            &all.iter().find(|(a, _)| *a == at).expect("a page").1
        };
        for path in ["", "/usage.json"] {
            let sum = "of which local work: 50 tokens";
            assert!(page(path).contains(sum), "{path}: {}", page(path));
        }
        assert!(page("/milestones.json").contains(nobodys));
    }
    run.stop().await;
}
