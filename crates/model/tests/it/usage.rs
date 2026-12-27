//! The token panel's models: the fixture the panel is tested with reads, and
//! what is read crosses a process boundary whole.

use serde_json::{Value, json};
use tehas_interface_model::usage::{Answer, LIVE_SECONDS, LiveLine, Usage, read_live};

fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../pages/tests/fixtures/usage.json")).unwrap()
}

#[test]
fn the_fixture_of_the_usage_answer_reads_and_crosses_whole() {
    let v = fixture();
    let a: Answer = serde_json::from_value(v.clone()).expect("the fixture reads");
    assert_eq!(a.by_issue["acme-web"][&31].input, 1200);
    assert_eq!(
        serde_json::to_value(&a).unwrap(),
        v,
        "no field is left behind"
    );

    let u: Usage = serde_json::from_value(v.clone()).expect("the answer reads");
    assert_eq!(u.at.to_rfc3339(), "2026-11-01T12:00:07+00:00");
    assert_eq!(serde_json::to_value(&u).unwrap(), v);
}

/// An answer whose times do not read is refused however it arrives.
#[test]
fn an_answer_with_a_bad_time_is_no_usage() {
    let mut v = fixture();
    v["hours"][0]["at"] = json!("2026-11-01");
    assert!(serde_json::from_value::<Answer>(v.clone()).is_ok());
    let e = serde_json::from_value::<Usage>(v).unwrap_err().to_string();
    assert!(e.contains("is not an hour"), "{e}");
}

/// The answer's version only adds fields, and an older reader passes them by.
#[test]
fn a_field_not_known_here_is_passed_by() {
    let mut v = fixture();
    v["later"] = json!(1);
    v["hours"][0]["later"] = json!(1);
    assert!(serde_json::from_value::<Usage>(v).is_ok());
}

#[test]
fn a_live_line_crosses_whole() {
    let v = json!({
        "at": "2026-11-01T12:00:07Z",
        "live_at": "2026-11-01T12:00:07Z",
        "in_flight": null,
        "seconds": {"end": "2026-11-01T12:00:06Z", "rows": [
            {"factory": "acme-web", "person": "-", "pool": "main", "model": "m",
             "tokens": vec![1; LIVE_SECONDS]}
        ]}
    });
    let l: LiveLine = read_live(&v.to_string()).expect("the line reads");
    assert_eq!(serde_json::to_value(&l).unwrap(), v);
}
