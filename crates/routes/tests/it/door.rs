//! The door document: the plan's own example, and what is refused.

use serde_json::{Value, json};
use tehas_interface_routes::{
    Audience, BODY_MAX, DoorDocument, Kind, Method, ROUTES_MAX, Refused, build,
};

use crate::part;

/// The example of the plan's section 10.3.
const SAMPLE: &str = r#"{"door": 1, "part": "obeya", "routes": [{"prefix": "/f/{factory}/", "methods": ["GET", "POST"], "for": "repository-readers", "stream": false}]}"#;

fn sample() -> Value {
    serde_json::from_str(SAMPLE).unwrap()
}

fn read(v: &Value) -> Result<DoorDocument, Refused> {
    DoorDocument::read(&part("obeya"), v.to_string().as_bytes())
}

/// What reading the sample says with its one route's `field` set to `to`.
fn with(field: &str, to: Value) -> Result<DoorDocument, Refused> {
    let mut v = sample();
    v["routes"][0][field] = to;
    read(&v)
}

#[test]
fn the_sample_reads_and_registers_behind_the_door() {
    let doc = read(&sample()).expect("a document");
    assert_eq!(serde_json::to_value(&doc).unwrap(), sample());
    let registrations = doc.registrations();
    let [r] = registrations.as_slice() else {
        panic!("one route");
    };
    assert_eq!(r.prefix.as_str(), "/annex/obeya/f/{factory}/");
    assert_eq!(
        (r.kind, r.audience),
        (Kind::Door, Audience::RepositoryReaders)
    );
    let table = build(doc.registrations()).unwrap();
    let found = table.find("POST", "/annex/obeya/f/acme/queue").unwrap();
    assert_eq!(found.binds, [("factory", "acme")]);
    assert!(table.find("DELETE", "/annex/obeya/f/acme/queue").is_none());
    let back = serde_json::to_string(r).unwrap();
    assert_eq!(
        serde_json::from_str::<tehas_interface_routes::Registration>(&back).unwrap(),
        *r
    );
}

#[test]
fn a_document_that_is_not_the_shape_is_refused_whole() {
    let malformed = |got: Result<DoorDocument, Refused>, what: &str| {
        assert!(matches!(got, Err(Refused::Malformed(_))), "{what}: {got:?}");
    };
    for (field, to) in [
        ("extra", json!(1)),
        ("kind", json!("core")),
        ("prefix", json!("/")),
        ("prefix", json!("/f/../{factory}/")),
        ("prefix", json!("/f//{factory}/")),
        ("prefix", json!("f/{factory}/")),
        ("prefix", json!(format!("/{{factory}}/{}", "a".repeat(190)))),
        ("prefix", json!("/f/{name}/")),
        ("methods", json!([])),
        ("methods", json!(["get"])),
        ("methods", json!(["OPTIONS"])),
        ("methods", json!("any")),
        ("methods", json!(["GET", "GET"])),
        ("methods", json!([{"GET": null}])),
        ("for", json!({"signed-in": null})),
        ("for", json!(["signed-in"])),
        ("for", json!("public")),
        ("for", json!("follows-repository")),
        ("for", json!("everyone")),
        ("for", Value::Null),
        ("stream", json!("no")),
    ] {
        malformed(with(field, to.clone()), &format!("{field} {to}"));
    }
    for field in ["prefix", "methods", "for", "stream"] {
        let mut v = sample();
        v["routes"][0].as_object_mut().unwrap().remove(field);
        malformed(read(&v), field);
    }
    let mut v = sample();
    v["extra"] = json!(1);
    malformed(read(&v), "extra");
    let mut v = sample();
    v["part"] = json!("../x");
    malformed(read(&v), "part");
    let mut v = sample();
    v["routes"][0] = json!(["/f/", ["GET"], "signed-in", false]);
    malformed(read(&v), "a route by position");
    let twice = SAMPLE.replace(r#""part""#, r#""part": "x", "part""#);
    for body in [
        twice.as_str(),
        "",
        "[1]",
        "{",
        r#"{"door": "1"}"#,
        r#"{"door": 1.0}"#,
    ] {
        malformed(DoorDocument::read(&part("obeya"), body.as_bytes()), body);
    }
}

#[test]
fn a_document_is_bounded() {
    let mut v = sample();
    let one = v["routes"][0].clone();
    v["routes"] = json!(vec![one.clone(); ROUTES_MAX]);
    assert!(read(&v).is_ok());
    v["routes"] = json!(vec![one; ROUTES_MAX + 1]);
    assert!(matches!(read(&v), Err(Refused::Malformed(_))));
    // The longest prefix still reads back once the door is in front of it.
    let name = "a".repeat(63);
    let mut v = sample();
    v["part"] = json!(name);
    v["routes"][0]["prefix"] = json!(format!("/{{factory}}/{}", "a".repeat(175)));
    let doc = DoorDocument::read(&part(&name), v.to_string().as_bytes()).expect("the longest");
    let json = serde_json::to_string(&doc.registrations()).unwrap();
    assert!(serde_json::from_str::<Vec<tehas_interface_routes::Registration>>(&json).is_ok());

    let body = format!("{SAMPLE}{}", " ".repeat(BODY_MAX));
    let got = DoorDocument::read(&part("obeya"), body.as_bytes());
    assert_eq!(got, Err(Refused::TooLarge));
}

#[test]
fn another_version_or_another_part_says_so() {
    for later in [json!({"door": 2, "gates": []}), json!({"door": 0})] {
        let version = later["door"].as_u64().unwrap();
        assert_eq!(read(&later), Err(Refused::Version(version)));
    }
    let got = DoorDocument::read(&part("other"), SAMPLE.as_bytes());
    assert_eq!(got, Err(Refused::OtherPart(part("obeya"))));
    let got = with("methods", json!(["GET", "DELETE"])).unwrap();
    assert!(got.routes[0].methods.contains(&Method::Delete));
}

#[test]
fn a_refusal_is_safe_to_print() {
    let Err(Refused::Malformed(why)) = with("\u{1b}[2J\u{202e}\n", json!(1)) else {
        panic!("an unknown field read");
    };
    assert!(
        why.bytes().all(|b| b == b' ' || b.is_ascii_graphic()),
        "{why:?}"
    );
    let Err(Refused::Malformed(why)) = with(&"x".repeat(5000), json!(1)) else {
        panic!("an unknown field read");
    };
    assert_eq!(why.len(), 200);
}
