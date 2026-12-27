//! The pages' test pages in a headless browser: chat.js at a wide
//! window, ticket.js at a phone's width and at a wide one, as the pages ask.

use crate::support::browser::run_page;

#[test]
fn the_chat_page_passes_in_a_browser() {
    run_page("crates/pages/assets/chat.test.html", 1280, 800);
}

#[test]
fn the_chat_s_presses_pass_at_a_phones_width() {
    let Some(v) = run_page("crates/pages/assets/chat.test.html?presses", 390, 844) else {
        return;
    };
    assert!(v.report.ends_with("at 390px"), "{}", v.report);
}

#[test]
fn the_ticket_page_passes_at_a_phones_width() {
    let Some(v) = run_page("crates/pages/assets/ticket.test.html", 390, 844) else {
        return;
    };
    assert!(v.report.ends_with("at 390px"), "{}", v.report);
}

#[test]
fn the_ticket_page_passes_at_a_wide_window() {
    let Some(v) = run_page("crates/pages/assets/ticket.test.html", 1280, 800) else {
        return;
    };
    assert!(v.report.ends_with("at 1280px"), "{}", v.report);
}

#[test]
fn the_landing_page_passes_at_a_phones_width() {
    let Some(v) = run_page("crates/pages/assets/landing.test.html", 390, 844) else {
        return;
    };
    assert!(v.report.ends_with("at 390px"), "{}", v.report);
}

#[test]
fn the_landing_page_passes_at_a_wide_window() {
    let Some(v) = run_page("crates/pages/assets/landing.test.html", 1280, 800) else {
        return;
    };
    assert!(v.report.ends_with("at 1280px"), "{}", v.report);
}

#[test]
fn what_a_factory_holds_passes_at_a_phones_width() {
    let Some(v) = run_page("crates/pages/assets/factory-holds.test.html", 390, 844) else {
        return;
    };
    assert!(v.report.ends_with("at 390px"), "{}", v.report);
}

#[test]
fn what_a_factory_holds_passes_at_a_wide_window() {
    let Some(v) = run_page("crates/pages/assets/factory-holds.test.html", 1280, 800) else {
        return;
    };
    assert!(v.report.ends_with("at 1280px"), "{}", v.report);
}

#[test]
fn the_words_of_a_press_s_answer_are_text_in_a_browser() {
    run_page("crates/pages/assets/answers.test.html", 1280, 800);
}

#[test]
fn a_plugins_html_is_cleaned_and_shown_at_a_wide_window() {
    run_page("crates/pages/assets/plugin-html.test.html", 1280, 800);
}

#[test]
fn a_plugins_html_is_cleaned_and_shown_at_a_phones_width() {
    run_page("crates/pages/assets/plugin-html.test.html", 390, 844);
}
