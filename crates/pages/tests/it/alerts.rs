//! Industry's alerts on the landing page (tehas-industry#470), from the
//! workshop's `tests/it/alerts.rs`: the banner, present for a factory with
//! alerts and absent for one with none. The tests of the chat's line stay in
//! industry with that code.

use interface_model::Known;
use interface_model::alerts::Kind;
use interface_model::status::View;
use serde_json::{Value, json};
use tehas_interface_pages::{alerts, pages};

const NOW: i64 = 1_793_280_000;

fn status(web: Value, api: Value) -> View {
    snapshot(json!({
        "api": 2,
        "at": NOW,
        "pools": [{"name": "main", "ceiling": 4, "max_wait": 86400, "factories": [
            {"name": "acme-web", "priority": "high", "tag": "v0.10.2", "running": 0,
             "held": 0, "alerts": web},
            {"name": "acme-api", "priority": "low", "tag": "v0.10.2", "running": 0,
             "held": 0, "alerts": api}
        ]}]
    }))
}

fn snapshot(v: Value) -> View {
    serde_json::from_value(v).expect("a status")
}

fn paused() -> Value {
    json!({"kind": "paused", "since": NOW - 7200,
           "text": "Takes no new work: draining. To end it: industry factory undrain acme-web.",
           "link": "https://acme-web.example.org/"})
}

fn held() -> Value {
    json!({"kind": "held-by-one", "since": NOW - 600,
           "text": "#9's cycle alone fills the slice <b>",
           "link": "https://github.com/acme/web/issues/9"})
}

fn landing(s: &View) -> String {
    pages::landing(
        Some(s),
        &Known::default(),
        &[],
        &pages::Landing {
            line: None,
            obeya: None,
            login: None,
            now: NOW,
            domain: Some("example.org".to_owned()),
            usage: String::new(),
            activity: String::new(),
            achievements: String::new(),
            shell: None,
        },
    )
}

#[test]
fn a_factory_with_alerts_has_a_banner_newest_first() {
    let html = landing(&status(json!([paused(), held()]), json!([])));
    assert_eq!(html.matches("class=\"panel alerts\"").count(), 1, "{html}");
    assert!(html.contains("<h2>acme-web needs a look</h2>"));
    assert!(!html.contains("acme-api needs a look"));
    let newest = html.find("Held by one ticket").unwrap();
    let older = html.find("<b class=\"alert-kind\">Paused</b>").unwrap();
    assert!(newest < older, "newest first");
    assert!(html.contains("href=\"https://github.com/acme/web/issues/9\""));
    assert!(html.contains("href=\"https://acme-web.example.org/\""));
    assert!(html.contains("fills the slice &lt;b&gt;"), "escaped");
    assert!(html.contains("2 h ago"));
}

#[test]
fn no_alerts_no_banner() {
    for s in [
        status(json!([]), json!([])),
        // A loop before alerts says nothing of them.
        snapshot(
            json!({"api": 2, "at": NOW, "pools": [{"name": "main", "ceiling": 4, "max_wait": 3600,
            "factories": [{"name": "acme-web", "priority": "high", "tag": "v0.10.2",
                           "running": 0, "held": 0}]}]}),
        ),
    ] {
        let html = landing(&s);
        assert!(!html.contains("class=\"panel alerts\""), "{html}");
    }
    assert_eq!(alerts::banners(None, NOW), "");
}

#[test]
fn a_link_that_is_not_https_is_not_drawn() {
    let mut a = held();
    a["link"] = json!("javascript:alert(1)");
    let html = alerts::banners(Some(&status(json!([a]), json!([]))), NOW);
    assert!(!html.contains("javascript:"), "{html}");
    assert!(html.contains("Held by one ticket"));
}

/// The words industry's chat lines are written with too, so the banner and the
/// chat name an alert alike.
#[test]
fn each_kind_has_its_words() {
    for (kind, words) in [
        (Kind::Paused, "Paused"),
        (Kind::Frozen, "Frozen"),
        (Kind::HeldByOne, "Held by one ticket"),
        (Kind::Liveness, "liveness"),
    ] {
        assert_eq!(alerts::kind_word(kind), words);
    }
}
