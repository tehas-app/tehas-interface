//! xtask's integration tests, one binary: each file here is a module.
//! A test file of its own would link a program of its own, with every
//! dependency in it again.
//!
//! The tests of the steps whose files stay in industry are left out, each
//! named in the pull request that copies this crate: the a2ui record tests
//! (their schemas and records are industry's, the plan's section 1.1), the
//! `quick` and `config-check` tests, and the vendoring tests of the
//! commit-pull form and the TLS-floor agreement of industry's release
//! workflows, which this repository does not run.

mod renamed;
mod retired;
mod support;
mod texts;
mod types;
mod vendored;
mod web;
