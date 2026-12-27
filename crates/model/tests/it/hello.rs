//! The start's document and its optional field.

use serde_json::{Value, json};
use tehas_interface_model::hello::{Hello, Proxied, Word};

const WORD: &str = "5ec2e75ec2e75ec2e7";

fn hello(proxy: Option<Value>) -> Result<Hello, serde_json::Error> {
    let mut document = json!({
        "industry": "x", "interface": "v1.0.0", "api": 1, "listen": "127.0.0.1:1",
        "origins": [], "factories": [], "milestones": [],
        "adapter": {"label": "Example Forge", "web_host": "forge.example.org"},
    });
    if let Some(proxy) = proxy {
        document["proxy"] = proxy;
    }
    serde_json::from_value(document)
}

/// Both kinds of address read, and are written as they came. Left out, there is
/// no proxy, and none is written.
#[test]
fn the_proxy_is_an_address_with_a_word_or_left_out() {
    for address in ["192.0.2.1", "2001:db8::1"] {
        let named = json!({"address": address, "word": WORD});
        let read = hello(Some(named.clone())).expect("a proxy");
        let proxy = read.proxy.proxy().expect("the proxy");
        assert_eq!(proxy.address.to_string(), address);
        assert_eq!(proxy.word.expose(), WORD);
        assert_eq!(
            serde_json::to_value(&read).expect("it writes")["proxy"],
            named
        );
    }
    let without = hello(None).expect("left out");
    assert_eq!(without.proxy, Proxied::Unnamed);
    let written = serde_json::to_value(&without).expect("it writes");
    assert!(written.get("proxy").is_none(), "{written}");
}

/// Half of it, or anything else, is no proxy and no error, so that people are
/// answered all the same. It is told apart from one that is left out.
#[test]
fn an_odd_proxy_reads_as_none() {
    for odd in [
        Value::Null,
        json!(WORD),
        json!([WORD]),
        json!({}),
        json!({"word": WORD}),
        json!({"address": "192.0.2.1"}),
        json!({"address": "192.0.2.1", "word": ""}),
        json!({"address": "192.0.2.1", "word": "no hex"}),
        json!({"address": "192.0.2.1", "word": [WORD]}),
        json!({"address": "192.0.2.1", "word": 5}),
        json!({"address": "192.0.2.1:80", "word": WORD}),
        json!({"address": "192.0.2.0/24", "word": WORD}),
        json!({"address": ["192.0.2.1"], "word": WORD}),
        json!({"address": WORD, "word": WORD}),
    ] {
        let read = hello(Some(odd.clone())).unwrap_or_else(|e| panic!("{odd}: {e}"));
        assert_eq!(read.proxy, Proxied::Odd, "{odd}");
        assert_eq!(read.proxy.proxy(), None, "{odd}");
        let written = serde_json::to_value(&read).expect("it writes");
        assert_eq!(written["proxy"], Value::Null, "{odd}");
        assert!(written.get("proxy").is_some(), "{odd}");
    }
}

/// The word is shown nowhere but where it is written on purpose.
#[test]
fn the_word_is_not_shown() {
    let named = json!({"address": "192.0.2.1", "word": WORD});
    let read = hello(Some(named)).expect("a proxy");
    let shown = format!("{read:?} {read:#?}");
    assert!(shown.contains("Word(..)"), "{shown}");
    assert!(!shown.contains(WORD), "{shown}");
}

#[test]
fn a_word_is_equal_to_itself_alone() {
    let word = |w| Word::new(w).expect("a word");
    assert_eq!(word("5ec2"), word("5ec2"));
    for other in ["5ec3", "6ec2", "5ec", "5ec22"] {
        assert_ne!(word("5ec2"), word(other), "{other}");
    }
}
