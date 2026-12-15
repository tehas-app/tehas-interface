//! The page's reader of what a report says waits, run in Node. Industry reads
//! the same lines in Rust (`workshop_sessions::parse_waits`) and holds that
//! reader to its own fixture; the page's reader is checked here, beside it.

use std::path::Path;

/// The cases of `ask_page.js` through the page's own reader, in the page's own
/// file. Run as a test so the two readers cannot drift apart unnoticed: the
/// shape a report is written in is not owned by either side alone.
#[test]
fn the_page_reader_makes_the_fixture_says_too() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let page = dir.join("ask_page.js");
    // Node is how the page is checked ([`crate::support::node`]): an untested page
    // is not a tested one.
    let Some(out) = crate::support::node::run(&dir, &[page.as_os_str()], "the page reader's tests")
    else {
        return;
    };
    assert!(
        out.status.success(),
        "the page's reader disagrees with the fixture:\n{}",
        String::from_utf8_lossy(&out.stdout)
    );
}
