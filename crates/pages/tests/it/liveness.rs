//! The landing page's liveness panel, from the workshop's
//! `tests/it/liveness.rs`. The tests of the beat the session writes and of
//! the chat's lines stay in industry with that code.

use interface_model::Known;
use interface_model::status::View;
use serde_json::json;
use tehas_interface_pages::liveness_panel::panel;
use tehas_interface_pages::pages;

const T: i64 = 1_763_000_000;

fn status() -> View {
    serde_json::from_value(json!({
        "api": 2,
        "at": T,
        "pools": [],
        "liveness": [
            {"name": "workshop", "factory": null, "failing_since": null, "why": null},
            {"name": "acme-web millwright", "factory": "acme-web",
             "failing_since": T - 600, "why": "no pass finished for 40 min, more than <30 min>"}
        ],
        "alerts": [
            {"at": T - 900, "part": "relay", "factory": null, "failing": true,
             "text": "relay: failing: industry-workshop-relay.service is not active"},
            {"at": T - 600, "part": "acme-web millwright", "factory": "acme-web", "failing": true,
             "text": "acme-web millwright: failing: no pass finished for 40 min"},
            {"at": T - 300, "part": "relay", "factory": null, "failing": false,
             "text": "relay: working again after 10 min"},
            {"at": T - 300, "part": "acme-shop chat", "factory": "acme-shop", "failing": false,
             "text": "acme-shop chat: working again after 1 min"}
        ]
    }))
    .expect("a status")
}

#[test]
fn the_panel_shows_each_part_and_how_long_it_has_failed() {
    let html = panel(Some(&status()), T);
    assert!(html.contains("id=\"liveness\""), "{html}");
    assert!(html.contains("<h2>Liveness</h2>"), "{html}");
    assert!(html.contains("1 of 2 failing"), "{html}");
    assert!(
        html.contains("<tr><td>workshop</td><td>working</td></tr>"),
        "{html}"
    );
    assert!(
        html.contains("failing for 10 min: no pass finished for 40 min, more than &lt;30 min&gt;"),
        "escaped: {html}"
    );
}

#[test]
fn no_parts_is_no_panel() {
    assert_eq!(panel(None, T), "");
    let empty: View = serde_json::from_value(json!({"api": 2, "at": T, "pools": []})).unwrap();
    assert_eq!(panel(Some(&empty), T), "");
}

/// The health panel lists each annex after the parts (#2272): the
/// factories it is on for, its release, whether it answered and the age
/// of its view list, as the text status says them, its words escaped. One that did not answer counts as
/// failing; one whose answer cannot be told does not.
#[test]
fn the_panel_lists_each_annex() {
    let mut v = serde_json::to_value(status()).unwrap();
    v["annexes"] = json!([
        {"name": "obeya", "factories": ["acme-web", "acme-api"], "release": "v1.1.0",
         "reachable": true, "view_list_at": T - 600, "fault": null, "plugins": [], "plugins_fault": null},
        {"name": "yard", "factories": [], "release": null,
         "reachable": false, "view_list_at": null, "fault": "<timeout>", "plugins": [], "plugins_fault": null},
        {"name": "dock", "factories": ["acme-api"], "release": null,
         "reachable": null, "view_list_at": null, "fault": null, "plugins": [], "plugins_fault": null}
    ]);
    let s: View = serde_json::from_value(v).unwrap();
    let html = panel(Some(&s), T);
    assert!(html.contains("2 of 5 failing"), "{html}");
    for row in [
        "<tr><td>annex obeya</td><td>on for acme-web, acme-api; release v1.1.0; \
         reachable; view list 10 min old</td></tr>",
        "<tr><td>annex yard</td><td>on for no factory; no release run here; \
         <span class=\"problem\">not reachable: &lt;timeout&gt;</span>; no view list read</td></tr>",
        "<tr><td>annex dock</td><td>on for acme-api; no release run here; \
         reachable not known; no view list read</td></tr>",
    ] {
        assert!(html.contains(row), "{row} not in {html}");
    }
    // Annexes alone still make the panel.
    let alone: View = serde_json::from_value(json!({"api": 2, "at": T, "pools": [],
        "annexes": [{"name": "obeya", "factories": [], "release": null,
                     "reachable": true, "view_list_at": T, "fault": null, "plugins": [], "plugins_fault": null}]}))
    .unwrap();
    assert!(
        panel(Some(&alone), T).contains("every part working"),
        "{}",
        panel(Some(&alone), T)
    );
}

#[test]
fn the_landing_page_carries_the_panel() {
    let opts = pages::Landing {
        line: None,
        obeya: None,
        now: T,
        domain: None,
        usage: String::new(),
        activity: String::new(),
        achievements: String::new(),
        login: None,
        shell: None,
    };
    let known = Known::default();
    let html = pages::landing(Some(&status()), &known, &[], &opts);
    assert!(html.contains("<h2>Liveness</h2>"), "{html}");
    assert!(html.contains("href=\"#liveness\""), "a tab for it: {html}");
}
