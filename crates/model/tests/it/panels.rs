//! The models industry fills from its own state cross a process boundary
//! whole, and a field a later industry adds is read past.

use std::collections::BTreeMap;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::json;
use tehas_interface_model::TicketLinks;
use tehas_interface_model::achievements::{self, Card, Cards, Head, Mark, Tokens};
use tehas_interface_model::activity::{self, Act};

fn crosses<T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug>(value: &T) {
    let mut sent = serde_json::to_value(value).unwrap();
    sent["added_later"] = json!(1);
    assert_eq!(&serde_json::from_value::<T>(sent).unwrap(), value);
}

#[test]
fn the_activity_crosses() {
    crosses(&activity::Kept {
        acts: Some(vec![Act {
            seq: 1,
            at: 2,
            factory: "web".to_owned(),
            issue: 3,
            verb: "label".to_owned(),
            detail: "queued it".to_owned(),
        }]),
        failed: Some("locked".to_owned()),
    });
}

#[test]
fn the_achievements_cross() {
    let tokens = Some(Tokens {
        input: 1200,
        output: 300,
    });
    crosses(&Cards {
        epics: Vec::new(),
        tickets: vec![Card {
            factory: "web".to_owned(),
            issue: 3,
            title: "Cart totals".to_owned(),
            description: String::new(),
            closed_at: 4,
            epic: false,
            parts: Vec::new(),
            parts_done: 0,
            hours: Some(3.4),
            seconds: Some(12_240),
            throughput: None,
            lines: Some(160),
            parts_per_day: None,
            success: Some(67),
            mark: Mark::Silver,
            tokens,
        }],
        heads: vec![Head {
            factory: None,
            epics: 0,
            tickets: 1,
            uncredited: Some(0),
            hours: Some(3.4),
            tokens,
            success: Some(67),
            unreadable: None,
        }],
    });
    crosses(&achievements::Kept {
        factories: BTreeMap::from([(
            "web".to_owned(),
            achievements::Factory {
                closed_at: Some(5),
                closed_failed: Some(("GitHub answered 502".to_owned(), 6)),
                history_at: None,
                history_failed: None,
            },
        )]),
        history_off: true,
    });
}

#[test]
fn the_ticket_links_cross() {
    crosses(&TicketLinks {
        landing: Some("https://industry.example.org".to_owned()),
        repos: BTreeMap::from([("web".to_owned(), "acme/web".to_owned())]),
    });
}
