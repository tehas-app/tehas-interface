//! What industry says of a read it repeats, on the wire.

use serde_json::json;
use tehas_interface_model::reading::{Failure, FailureKind};
use tehas_interface_model::usage::{Answer, LiveLine, Sent, Usage, sent_line};

#[test]
fn a_failure_crosses_and_every_part_of_it_may_be_missing() {
    use FailureKind::{Locked, NoAnswer, Other, Unreadable};
    for (kind, word) in [
        (NoAnswer, "no-answer"),
        (Unreadable, "unreadable"),
        (Locked, "locked"),
        (Other, "other"),
    ] {
        let failure = Failure { kind, at: Some(7) };
        let said = failure.header();
        let v: serde_json::Value = serde_json::from_str(&said).unwrap();
        assert_eq!(v, json!({"kind": word, "at": 7}));
        assert_eq!(Failure::read(said.as_bytes()), failure);
    }
    let of = |kind, at| Failure { kind, at };
    for (said, want) in [
        (r#"{"kind":"on-strike","at":7}"#, of(Other, Some(7))),
        (r#"{"at":7,"more":1}"#, of(Other, Some(7))),
        (r#"{"kind":"locked"}"#, of(Locked, None)),
        ("{}", of(Other, None)),
        ("no", of(Other, None)),
    ] {
        assert_eq!(Failure::read(said.as_bytes()), want, "{said}");
    }
}

/// The body with the line in it is still the answer to a reader that knows
/// nothing of the line, and a line that does not read takes nothing with it.
#[test]
fn the_line_beside_the_answer_disturbs_nobody() {
    let fixture = include_str!("../../../pages/tests/fixtures/usage.json");
    let answer: Answer = serde_json::from_str(fixture).unwrap();
    let line = |tokens: usize| -> LiveLine {
        let row = json!({"factory": "f", "person": "-", "pool": "main", "model": "m",
            "tokens": vec![1; tokens]});
        let seconds = json!({"end": "2026-11-01T12:00:06Z", "rows": [row]});
        let line = json!({"at": "2026-11-01T12:00:07Z", "live_at": null,
            "in_flight": null, "seconds": seconds});
        serde_json::from_value(line).unwrap()
    };
    for (live_line, want) in [
        (None, None),
        (Some(line(300)), Some(line(300))),
        (Some(line(299)), None),
    ] {
        let sent = Sent {
            answer: &answer,
            live_line: live_line.as_ref(),
        };
        let body = serde_json::to_vec(&sent).unwrap();
        let older: Usage = serde_json::from_slice(&body).unwrap();
        assert_eq!(older.answer(), &answer);
        assert_eq!(sent_line(&body), want);
    }
    assert_eq!(sent_line(br#"{"live_line": 3}"#), None);
}
