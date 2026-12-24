//! The start's document and its optional field.

use serde_json::{Value, json};
use tehas_interface_model::hello::Hello;

fn hello(proxies: Option<Value>) -> Result<Hello, serde_json::Error> {
    let mut document = json!({
        "industry": "x", "interface": "v1.0.0", "api": 1, "listen": "127.0.0.1:1",
        "origins": [], "factories": [], "milestones": [],
        "adapter": {"label": "Example Forge", "web_host": "forge.example.org"},
    });
    if let Some(proxies) = proxies {
        document["proxies"] = proxies;
    }
    serde_json::from_value(document)
}

/// Both kinds of address read, and are written as they came. Left out, there
/// are none.
#[test]
fn the_proxies_are_addresses_or_left_out() {
    let named = json!(["192.0.2.1", "2001:db8::1"]);
    let read = hello(Some(named.clone())).expect("two addresses");
    assert_eq!(read.proxies.len(), 2);
    let written = serde_json::to_value(&read).expect("it writes");
    assert_eq!(written["proxies"], named);
    assert!(hello(None).expect("left out").proxies.is_empty());
}

/// A name, a port or a whole network is no address, and null is no list.
#[test]
fn what_is_no_address_does_not_read() {
    assert!(hello(Some(Value::Null)).is_err(), "null");
    for odd in ["proxy.example", "192.0.2.1:80", "192.0.2.0/24", ""] {
        assert!(hello(Some(json!([odd]))).is_err(), "{odd:?}");
    }
}
