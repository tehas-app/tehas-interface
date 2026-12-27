//! What industry says of a read it repeats, on the wire.

use serde_json::json;
use tehas_interface_model::reading::{Failure, FailureKind};
use tehas_interface_model::usage::{Answer, Book, LiveLine, Sent, Usage, sent_colours, sent_line};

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

/// The body with the line and the colours in it is still the answer to a reader
/// that knows nothing of them, and a line that does not read takes nothing with it.
#[test]
fn what_stands_beside_the_answer_disturbs_nobody() {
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
    let mut colours = Book::default();
    colours[1] = Some("large".to_owned());
    colours[4] = Some("m".to_owned());
    for (live_line, want) in [
        (None, None),
        (Some(line(300)), Some(line(300))),
        (Some(line(299)), None),
    ] {
        let sent = Sent {
            answer: &answer,
            live_line: live_line.as_ref(),
            colours: &colours,
        };
        let body = serde_json::to_vec(&sent).unwrap();
        let older: Usage = serde_json::from_slice(&body).unwrap();
        assert_eq!(older.answer(), &answer);
        assert_eq!(sent_line(&body), want);
        assert_eq!(sent_colours(&body), Some(colours.clone()));
        let said: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(said["colours"], json!({"large": 2, "m": 5}));
    }
    assert_eq!(sent_line(br#"{"live_line": 3}"#), None);
}

/// A table that is none leaves the colours to the reader. A number that is no
/// colour of the page's takes only its own model out, and so does one that is
/// taken: never more than six, and never two models in one colour.
#[test]
fn the_colours_beside_the_answer_are_six_at_the_most() {
    let read = |colours: serde_json::Value| {
        sent_colours(
            json!({"at": "now", "colours": colours})
                .to_string()
                .as_bytes(),
        )
    };
    assert_eq!(sent_colours(br#"{"at": "now"}"#), None);
    for none in [json!(null), json!(3), json!(["a"]), json!({"a": "1"})] {
        assert_eq!(read(none.clone()), None, "{none}");
    }
    let book = |held: [&str; 6]| held.map(|m| (!m.is_empty()).then(|| m.to_owned()));
    for (said, want) in [
        (json!({}), book([""; 6])),
        (
            json!({"a": 7, "b": 0, "c": 1}),
            book(["c", "", "", "", "", ""]),
        ),
        (
            json!({"a": 1, "b": 2, "c": 3, "d": 4, "e": 5, "f": 6, "g": 7, "h": 0}),
            book(["a", "b", "c", "d", "e", "f"]),
        ),
        (
            json!({"a": 3, "b": 3, "c": u64::MAX, "d": 6}),
            book(["", "", "a", "", "", "d"]),
        ),
    ] {
        assert_eq!(read(said.clone()), Some(want), "{said}");
    }
}
