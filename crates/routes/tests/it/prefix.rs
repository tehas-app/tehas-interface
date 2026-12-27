//! What a prefix and a plain path are, over what a hostile one looks like.

use tehas_interface_routes::{PREFIX_MAX, Part, Prefix, is_plain};

#[test]
fn a_prefix_that_is_not_plain_does_not_parse() {
    let long = format!("/{}", "a".repeat(PREFIX_MAX));
    for bad in [
        "",
        "f",
        "f/",
        "//",
        "//f/",
        "/f//",
        "/f//g",
        "/..",
        "/../f/",
        "/f/../g",
        "/f/./g",
        "/.",
        "/f/..",
        "/%66/",
        "/f%2fg/",
        "/%2e%2e/",
        "/f g/",
        "/f\n/",
        "/f\0/",
        "/f\u{7f}",
        "/\u{e9}/",
        "/f\u{202e}/",
        "/f\\g/",
        "/f?a",
        "/f#a",
        "/f;a",
        " /f",
        "/f ",
        "/*",
        "/{",
        "/{}",
        "/{}/",
        "/{*rest}",
        "/{A}",
        "/{1a}",
        "/{a-b}",
        "/x{a}",
        "/{a}x",
        "/{a}{b}",
        "/{{a}}",
        "/{a}/{a}",
        &long,
    ] {
        assert!(Prefix::parse(bad).is_err(), "{bad:?} parsed");
        let json = serde_json::to_string(bad).unwrap();
        assert!(
            serde_json::from_str::<Prefix>(&json).is_err(),
            "{bad:?} read"
        );
    }
    for good in [
        "/",
        "/f/",
        "/f",
        "/f/{factory}/",
        "/_kit/_v/{v}/",
        "/IBM-400.woff2",
        "/...",
    ] {
        assert_eq!(Prefix::parse(good).expect(good).as_str(), good);
    }
}

#[test]
fn a_part_is_a_dns_label() {
    for bad in [
        "",
        "-a",
        "a-",
        "A",
        "a/b",
        "..",
        "{a}",
        "a b",
        "a\n",
        "\u{e9}",
        &"a".repeat(64),
    ] {
        assert!(Part::parse(bad).is_err(), "{bad:?} parsed");
    }
    assert!(Part::parse(&"a".repeat(63)).is_ok());
}

#[test]
fn a_path_that_hides_something_is_not_plain() {
    for bad in [
        "",
        "f",
        "//",
        "/f//g",
        "/f//",
        "/./f",
        "/f/..",
        "/%2e%2E/f",
        "/f%2Fg",
        "/f%5cg",
        "/f%25",
        "/f%00",
        "/f%0a",
        "/f%7F",
        "/f%",
        "/f%2",
        "/f%zz",
        "/f%+1",
        "/f g",
        "/f\t",
        "/f\\g",
        "/f?q",
        "/f#q",
        "/\u{e9}",
        "*",
        "/f/..;/x",
        "/f/.;a=b",
        "/..;",
        "/...;/x",
        "/;/x",
        "/f/..%3b/x",
        "/f/..%3B",
        "/%2e%2e;/x",
        "/f/%c0%ae",
        "/%c0%ae%c0%ae/x",
        "/f/%C3",
        "/f/%C3/%A9",
        "/f/%ff",
        "/f/%C2%85",
    ] {
        assert!(!is_plain(bad), "{bad:?} is plain");
    }
    for good in [
        "/",
        "/f",
        "/f/",
        "/f/a%20b",
        "/f/%C3%A9",
        "/@a/b;c=d,e",
        "/a..;b",
        "/a%3Bb",
        "/f/%E2%82%AC",
    ] {
        assert!(is_plain(good), "{good:?} is not plain");
    }
}
