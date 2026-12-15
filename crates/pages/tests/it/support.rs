//! The helpers the pages' test files share: the runner of the Node tests
//! and the runner of the `*.test.html` pages in a headless browser. Both
//! are the lines of industry's `testing` crate at v2.1.0-beta.2, byte for
//! byte, local here because no Interface crate or test depends on an
//! industry crate (the plan's section 4.1) — the same way A3's
//! `crates/xtask/tests/it/support.rs` carries that crate's `TestDir` and
//! `write_exe`. The files stay separate so each reads as that crate's one
//! file: `crates/testing/src/node.rs` and `crates/testing/src/browser.rs`.
//! `support/line.rs` is what industry computes for the line panel, and
//! `support/achievements.rs` what it computes for the Achievements panel.

#[path = "support/achievements.rs"]
pub mod achievements;
#[path = "support/browser.rs"]
pub mod browser;
#[path = "support/line.rs"]
pub mod line;
#[path = "support/node.rs"]
pub mod node;
