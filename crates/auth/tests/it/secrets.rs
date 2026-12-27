//! A signed-in person, and all else that holds a secret, prints `Secret(..)`
//! in its place.

use tehas_interface_auth::{Auth, Person, Secret, Sites};

/// Values that look like secrets, made up, each joined here so that no file
/// holds one whole.
fn samples() -> Vec<String> {
    vec![
        format!("gho_{}", "MadeUp0Tok3n".repeat(3)),
        format!("glpat-{}", "fakeGL4b".repeat(3)),
        format!("eyJ{}.eyJ{}", "hbGciOiJIUzI1NiJ9", "zdWIiOiJtYWRlLXVwIn0"),
        "a plain word".to_owned(),
    ]
}

#[test]
fn a_person_prints_no_handle() {
    for value in samples() {
        let p = Person::new("someone".into(), Secret::new(value.clone()), None);
        let shown = format!("{p:?}");
        assert!(!shown.contains(&value), "{shown}");
        assert!(shown.contains("Secret(..)"), "{shown}");
        assert!(shown.contains("someone"), "{shown}");
        assert_eq!(p.handle().expose(), value);
    }
}

#[test]
fn debug_prints_no_value() {
    for value in samples() {
        let secret = Secret::new(value.clone());
        assert_eq!(format!("{secret:?}"), "Secret(..)");
        assert_eq!(format!("{secret:#?}"), "Secret(..)");
        assert_eq!(secret.expose(), value);
    }
}

#[test]
fn two_secrets_are_equal_when_their_values_are() {
    let a = Secret::new("made-up-value");
    assert_eq!(a, Secret::new("made-up-value"));
    assert_ne!(a, Secret::new("made-up-valuf"));
    assert_ne!(a, Secret::new("made-up-value-longer"));
    assert_ne!(a, Secret::new(""));
    assert_eq!(Secret::new(""), Secret::new(""));
}

#[test]
fn the_sign_in_prints_no_session() {
    let rig = crate::Rig::new("http", "tehas");
    let cookie = rig.landing("jules");
    let id = cookie.split_once('=').unwrap().1;
    let shown = format!("{:?}", rig.sign_in);
    assert!(!shown.contains(id) && !shown.contains(crate::HANDLE));
    assert!(shown.contains("http://industry.tehas"), "{shown}");
    let auth = Auth::new(Sites {
        origin: "http://industry.tehas".into(),
    });
    assert!(!format!("{auth:?}").contains("sessions"));
}

#[test]
fn a_sign_in_under_way_prints_neither_its_state_nor_its_nonce() {
    let auth = Auth::new(Sites {
        origin: "http://industry.tehas".into(),
    });
    let start = auth.start("http://industry.tehas", "/", 1_000).unwrap();
    let shown = format!("{start:?} {start:#?}");
    assert!(!shown.contains(start.state.expose()), "{shown}");
    assert!(!shown.contains(&start.nonce), "{shown}");
    let asked = auth.ask("http://chat.tehas", "/", 1_000).unwrap();
    let state = asked.url.split("state=").nth(1).unwrap();
    let shown = format!("{asked:?} {asked:#?}");
    assert!(!shown.contains(state), "{shown}");
    assert!(!shown.contains(&asked.nonce), "{shown}");
}
