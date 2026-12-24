//! The annexes document of the internal API (the design's 2.4 endpoint
//! 30): what the settings and the folder of the copies answer of each
//! annex, and the rule that a field left out is not a field not known.

use tehas_interface_model::annexes::{Annex, Annexes, MenuView};

fn annex() -> Annex {
    Annex {
        name: "obeya".to_owned(),
        origin: "https://obeya.example.org".to_owned(),
        view_origin: Some("https://obeya-view.example.org".to_owned()),
        served: true,
        pinned: Some("v1.4.2".to_owned()),
        factories: vec!["acme-web".to_owned(), "acme-api".to_owned()],
        menu: vec![MenuView {
            id: "memos".to_owned(),
            title: "Memos".to_owned(),
            order: 350,
            path: "/memo/{factory}".to_owned(),
        }],
        page: Some("/f/{factory}/".to_owned()),
    }
}

#[test]
fn the_annexes_round_trip_through_their_json() {
    let wanted = Annexes {
        annexes: vec![
            annex(),
            Annex {
                name: "grizzly".to_owned(),
                origin: "http://127.0.0.1:8321".to_owned(),
                view_origin: None,
                served: false,
                pinned: None,
                factories: Vec::new(),
                menu: Vec::new(),
                page: None,
            },
        ],
    };
    let text = serde_json::to_string(&wanted).expect("it writes");
    let got: Annexes = serde_json::from_str(&text).expect("it reads back");
    assert_eq!(got, wanted);
}

#[test]
fn an_annex_that_leaves_its_pin_out_is_not_one() {
    // present() is the rule: an Option field is written, null where the
    // writer does not know it, so a field left out cannot read as one not
    // known. A writer that drops `pinned` has a bug, not an annex at no pin.
    let no_pin = r#"{"name":"obeya","origin":"https://obeya.example.org",
        "view_origin":null,"served":true,"factories":[]}"#;
    let got: Result<Annex, _> = serde_json::from_str(no_pin);
    assert!(
        got.is_err(),
        "a dropped pinned field must not read: {got:?}"
    );
    // The way it is written when industry knows of no pin, and the way the
    // writer means it: None, and the document reads.
    let pinned_null = r#"{"name":"obeya","origin":"https://obeya.example.org",
        "view_origin":null,"served":true,"pinned":null,"factories":[]}"#;
    let got: Annex = serde_json::from_str(pinned_null).expect("null reads");
    assert_eq!(got.pinned, None);
}

#[test]
fn an_annex_that_leaves_its_view_origin_out_is_not_one() {
    // The same law for the other written Option (present() is on both):
    // a writer that drops view_origin has a bug, not an annex at no
    // separate view.
    let no_view = r#"{"name":"obeya","origin":"https://obeya.example.org",
        "served":true,"pinned":null,"factories":[]}"#;
    let got: Result<Annex, _> = serde_json::from_str(no_view);
    assert!(
        got.is_err(),
        "a dropped view_origin field must not read: {got:?}"
    );
    let view_null = r#"{"name":"obeya","origin":"https://obeya.example.org",
        "view_origin":null,"served":true,"pinned":null,"factories":[]}"#;
    let got: Annex = serde_json::from_str(view_null).expect("null reads");
    assert_eq!(got.view_origin, None);
}

/// A writer that forgets the factories has a bug: none is written as an
/// empty list, and nothing written is not "none known".
#[test]
fn an_annex_that_leaves_its_factories_out_is_not_one() {
    let of = |factories: &str| {
        let text = format!(
            r#"{{"annexes":[{{"name":"obeya","origin":"https://obeya.example.org",
            "view_origin":null,"served":true,"pinned":null{factories}}}]}}"#
        );
        serde_json::from_str::<Annexes>(&text)
    };
    for bad in ["", r#","factories":null"#] {
        let got = of(bad);
        assert!(got.is_err(), "{bad:?} must not read: {got:?}");
    }
    let got = of(r#","factories":[]"#).expect("none reads");
    assert_eq!(got.annexes[0].factories, Vec::<String>::new());
}

/// A field a writer may leave out: an industry older than it says nothing of
/// the menu, and its annexes read as they did.
#[test]
fn an_annex_that_leaves_its_menu_out_puts_nothing_in_it() {
    let of = |menu: &str| {
        let text = format!(
            r#"{{"name":"obeya","origin":"https://obeya.example.org",
            "view_origin":null,"served":true,"pinned":null,"factories":[]{menu}}}"#
        );
        serde_json::from_str::<Annex>(&text)
    };
    assert_eq!(of("").expect("it reads").menu, []);
    assert_eq!(of(r#","menu":[]"#).expect("it reads").menu, []);
    assert!(of(r#","menu":null"#).is_err());
}

/// The page is the other: left out or null, the annex has none.
#[test]
fn an_annex_that_leaves_its_page_out_has_none() {
    let of = |page: &str| {
        let text = format!(
            r#"{{"name":"obeya","origin":"https://obeya.example.org",
            "view_origin":null,"served":true,"pinned":null,"factories":[]{page}}}"#
        );
        serde_json::from_str::<Annex>(&text).expect("it reads").page
    };
    assert_eq!(of(""), None);
    assert_eq!(of(r#","page":null"#), None);
    assert_eq!(
        of(r#","page":"/f/{factory}/""#).as_deref(),
        Some("/f/{factory}/")
    );
}
