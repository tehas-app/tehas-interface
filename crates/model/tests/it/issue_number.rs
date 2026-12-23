//! Which part of an address is the number of a ticket.

use tehas_interface_model::{ISSUE_MAX, issue_number};

#[test]
fn a_number_is_digits_from_one_to_the_largest() {
    assert_eq!(issue_number("1"), Some(1));
    assert_eq!(issue_number("42"), Some(42));
    assert_eq!(issue_number(&ISSUE_MAX.to_string()), Some(ISSUE_MAX));
    assert_eq!(ISSUE_MAX, 999_999_999);
}

#[test]
fn nothing_else_is_a_number() {
    let past = (ISSUE_MAX + 1).to_string();
    let huge = "9".repeat(40);
    let odd = [
        "", "0", "042", "+1", "-1", " 1", "1 ", "1.0", "1e3", "0x1", "abc", "#1", "\u{661}",
    ];
    for text in odd.into_iter().chain([past.as_str(), huge.as_str()]) {
        assert_eq!(issue_number(text), None, "{text:?}");
    }
}
