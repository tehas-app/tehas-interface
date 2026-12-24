//! The tests that open the program's pages in a browser take the one that
//! `INDUSTRY_TEST_BROWSER` names, and pass without one. This says so for them all.

use std::io::Write as _;

#[test]
fn the_tests_in_a_browser_have_one() {
    if std::env::var_os("INDUSTRY_TEST_BROWSER").is_some_and(|b| !b.is_empty()) {
        return;
    }
    // Past the harness, which keeps the words of a test that passes.
    let line = "SKIPPED the program's tests in a browser: none is named, so they did not run \
                and the gate is not whole. Name one in INDUSTRY_TEST_BROWSER.\n";
    let _ = std::io::stderr().write_all(line.as_bytes());
    if let Some(summary) = std::env::var_os("GITHUB_STEP_SUMMARY").filter(|v| !v.is_empty()) {
        let file = std::fs::OpenOptions::new().append(true).open(summary);
        let _ = file.and_then(|mut f| f.write_all(line.as_bytes()));
    }
}
