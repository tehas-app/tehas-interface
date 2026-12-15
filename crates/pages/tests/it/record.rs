//! The line's panel, from the workshop's `tests/it/record.rs`: the landing
//! page shows a stale record as stale. The tests of the record's writing stay
//! in industry with that code.

use std::path::Path;

use interface_model::status::View;
use serde_json::{Value, json};
use tehas_interface_pages::record;

use crate::support::line;

const FACTORY: &str = "tehas";
/// 2026-11-04T18:00:00Z.
const NOW: i64 = 1_793_815_200;

/// The panel of `status` at `now`, over the rows industry computes from it.
fn panel(status: Option<&View>, now: i64) -> String {
    record::panel(status.map(|s| line::line_rows(s, now)).as_ref())
}

fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/line")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn snapshot(v: Value) -> View {
    serde_json::from_value(v).expect("a status")
}

fn status_with(record: &Value) -> View {
    snapshot(json!({
        "api": 2,
        "at": NOW,
        "pools": [],
        "lines": [
            { "factory": FACTORY, "record": record, "problem": null },
            { "factory": "lab", "record": null, "problem": "no line record read: cat: no such file" },
        ],
    }))
}

#[test]
fn the_landing_page_shows_each_record_and_a_stale_one_as_stale() {
    let record = fixture("record.json");
    let fresh = panel(Some(&status_with(&record)), NOW + 60);
    assert!(fresh.contains("<h2>Line</h2>"), "{fresh}");
    assert!(fresh.contains("<th>tehas</th><th>lab</th>"), "{fresh}");
    assert!(fresh.contains("<td>60 s ago</td>"), "{fresh}");
    assert!(fresh.contains("<td>16 days</td>"), "{fresh}");
    assert!(fresh.contains("no record: no line record read"), "{fresh}");
    assert!(!fresh.contains("stale</span>"), "{fresh}");

    let stale = panel(Some(&status_with(&record)), NOW + 1801);
    assert!(
        stale.contains("<span class=\"problem\">30 min ago, stale</span>"),
        "{stale}"
    );
    assert!(stale.contains("1 stale, 1 missing"), "{stale}");
}

#[test]
fn a_status_without_records_draws_no_panel() {
    assert_eq!(panel(None, NOW), "");
    assert_eq!(
        panel(
            Some(&snapshot(json!({ "api": 2, "at": NOW, "pools": [] }))),
            NOW
        ),
        ""
    );
}

/// The head is the text industry's page writes, its apostrophe plain, and no
/// markup comes through it or a row's label.
#[test]
fn the_head_is_written_as_it_was_and_holds_no_markup() {
    let mut status = status_with(&fixture("record.json"));
    status.lines.truncate(1);
    let mut rows = line::line_rows(&status, NOW);
    let html = record::panel(Some(&rows));
    assert!(
        html.contains("<span>as of each factory's last pass</span>"),
        "{html}"
    );
    rows.head = "<i>".to_owned();
    rows.rows[0].0 = "<b>".to_owned();
    let html = record::panel(Some(&rows));
    assert!(html.contains("<span>&lt;i&gt;</span>"), "{html}");
    assert!(html.contains("<th>&lt;b&gt;</th>"), "{html}");
}
