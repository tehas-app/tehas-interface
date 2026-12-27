//! The status document as the pages read it: the copy of industry's
//! `api/status.sample.json`, which the sync refreshes, reads.

use serde_json::{Value, json};
use tehas_interface_model::alerts::Kind;
use tehas_interface_model::status::View;

fn sample() -> Value {
    serde_json::from_str(include_str!("../../../../api/status.sample.json")).unwrap()
}

#[test]
fn the_sample_of_the_status_reads() {
    let s: View = serde_json::from_value(sample()).expect("the sample reads");
    assert_eq!(s.at, 1_793_280_000);
    let f = &s.pools[0].factories;
    assert_eq!((f[0].name.as_str(), f[0].cycles), ("acme-web", Some(2)));
    assert_eq!(f[0].alerts[0].kind, Kind::HeldByOne);
    assert!(f[1].stuck);
    assert_eq!(f[1].blockers, ["#7 waits on #6"]);
    assert_eq!(s.liveness[1].failing_since, Some(1_793_279_400));
    assert_eq!(s.features, ["gateway", "millwright", "workshop"]);
    assert_eq!(s.lines[0].record.as_ref().unwrap().fresh_for, 1800);
    assert_eq!(
        s.lines[1].problem.as_deref(),
        Some("no line record read yet")
    );
    let d = s.disk.as_ref().expect("the disk");
    assert_eq!(d.host.as_deref(), Some("host-a"));
    assert_eq!(d.hold.fs.as_ref().unwrap().mount, "/srv");
    assert_eq!(s.annexes[0].release.as_deref(), Some("v1.1.0"));
    // What the pages keep of it crosses a process boundary whole.
    let again: View = serde_json::from_value(serde_json::to_value(&s).unwrap()).unwrap();
    assert_eq!(again, s);
}

/// A reader refuses another version of the document, as industry's own does.
#[test]
fn another_api_is_refused() {
    let mut v = sample();
    v["api"] = json!(3);
    assert!(serde_json::from_value::<View>(v).is_err());
}
