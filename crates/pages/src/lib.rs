//! tehas-interface-pages: the pages of the workshop's sites, moved from
//! tehas-industry's workshop crate at v2.1.0-beta.2 (the plan's sections
//! 1.3 and 1.4): in [`pages`] the page structs and their askama templates
//! under `assets/`, in [`ticket_parts`] the ticket page's parts drawn from
//! its JSON, and in [`assets`] the pages' scripts and styles by names that
//! hold a hash of their bytes. The landing page's panels are in [`pages`],
//! [`alerts`], [`liveness_panel`] and [`record`] (P1), [`activity_panel`] and
//! [`achievements_panel`] (P2) and [`usage`] (P3), drawn from the models of
//! `interface_model` (from tehas-industry at df6bec32). The axum server and
//! its routes stay in industry; this crate only draws pages, from plain data
//! in and markup out (the plan's section 4.1). The features this repository
//! builds are in [`features`], and the flag values industry hands in for
//! them in [`flags`] (F2, the plan's section 12). The core page table, the
//! routes these pages are asked on, is in `routes`, behind the cargo feature
//! `unstable-routes` (R3, the plan's section 10).

pub mod achievements_panel;
pub mod activity_panel;
pub mod alerts;
// Generated whole by `cargo xtask web`, with a preload list for every
// script; the pages use only some of them.
pub mod assets;
pub mod features;
pub mod flags;
pub mod liveness_panel;
pub mod pages;
pub mod record;
#[cfg(feature = "unstable-routes")]
pub mod routes;
pub mod ticket_parts;
pub mod usage;

/// Where the pages' files lie on disk, for the tools that read them there
/// — industry's oracle first (the plan's section 4.3).
pub const ASSETS_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets");
