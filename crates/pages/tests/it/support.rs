//! The helpers the pages' test files share: the runner of the Node tests
//! and the runner of the `*.test.html` pages in a headless browser. Both
//! are the lines of industry's `testing` crate at v2.1.0-beta.2, byte for
//! byte, local here because no Interface crate or test depends on an
//! industry crate (the plan's section 4.1) — the same way A3's
//! `crates/xtask/tests/it/support.rs` carries that crate's `TestDir` and
//! `write_exe`. The files stay separate so each reads as that crate's one
//! file: `crates/testing/src/node.rs` and `crates/testing/src/browser.rs`.
//! `support/line.rs` is what industry computes for the line panel.

#[path = "support/bound.rs"]
pub mod bound;
#[path = "support/browser.rs"]
pub mod browser;
#[path = "support/line.rs"]
pub mod line;
#[path = "support/named_files.rs"]
pub mod named_files;
#[path = "support/node.rs"]
pub mod node;
#[path = "support/own_browser.rs"]
pub mod own_browser;

/// The adapter the tests hand the pages, as industry hands in its shipped
/// entry's ([`tehas_interface_pages::pages::set_adapter`]): the label a
/// person reads, and the host whose item pages the ticket's links go to.
/// The tests' rows and their expected texts are GitHub's, so these are too.
pub const ADAPTER_LABEL: &str = "GitHub";
pub const ADAPTER_HOST: &str = "github.com";

/// Hands the pages [`ADAPTER_LABEL`] and [`ADAPTER_HOST`]. The pages keep
/// the first adapter handed in, so every test that hands one in hands in
/// these, and a test that draws a label or a ticket link calls this first.
pub fn adapter() {
    tehas_interface_pages::pages::set_adapter(ADAPTER_LABEL, ADAPTER_HOST);
}
