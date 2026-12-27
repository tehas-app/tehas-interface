//! The picking, without a listener: the origins of a `hello` and the
//! `Host` of a request, matched name to name (the design's 1).

use super::hello;
use tehas_interface_model::hello::Hello;
use tehas_interface_program::sites::{self, Site};

/// The origins of `hello`, as the listener knows them.
fn origins() -> Vec<sites::Origin> {
    let hello: Hello = serde_json::from_value(hello("127.0.0.1:1")).expect("not a hello");
    sites::from_hello(&hello)
}

/// Every site of `hello` answers to its own name.
#[test]
fn each_origin_picks_its_site() {
    let origins = origins();
    assert_eq!(
        sites::pick(&origins, "industry.example"),
        Some(&Site::Landing)
    );
    assert_eq!(sites::pick(&origins, "chat.example"), Some(&Site::Chat));
    assert_eq!(
        sites::pick(&origins, "acme-host.example"),
        Some(&Site::Host {
            factory: "acme".to_string()
        })
    );
    assert_eq!(
        sites::pick(&origins, "acme.example"),
        Some(&Site::Factory {
            factory: "acme".to_string()
        })
    );
    assert_eq!(
        sites::pick(&origins, "green-view.example"),
        Some(&Site::AnnexView {
            annex: "green".to_string()
        })
    );
}

/// The match is on the name alone: any case, and a port is nobody's
/// business — browsers and Caddy write `Host` either way.
#[test]
fn the_name_is_read_lowercase_and_bare_of_its_port() {
    let origins = origins();
    assert_eq!(sites::pick(&origins, "Chat.Example"), Some(&Site::Chat));
    assert_eq!(
        sites::pick(&origins, "ACME-HOST.Example:8443"),
        Some(&Site::Host {
            factory: "acme".to_string()
        })
    );
    assert_eq!(
        sites::pick(&origins, "green-view.example:443"),
        Some(&Site::AnnexView {
            annex: "green".to_string()
        })
    );
}

/// A `Host` that is not one of the origins picks nothing, and so stays
/// nobody's site: not a longer name of a site, not no name at all.
#[test]
fn a_stranger_picks_nothing() {
    let origins = origins();
    for host in [
        "elsewhere.example",
        "industry.example.evil",
        "evil-industry.example",
        "acme-host.exampleX",
        "",
    ] {
        assert_eq!(sites::pick(&origins, host), None, "{host} is no site");
    }
}
