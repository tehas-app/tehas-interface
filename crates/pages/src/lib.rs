//! tehas-interface-pages: the pages of the workshop's sites, moved from
//! tehas-industry's workshop crate at v2.1.0-beta.2 (the plan's sections
//! 1.3 and 1.4): in [`pages`] the page structs and their askama templates
//! under `assets/`, in [`ticket_parts`] the ticket page's parts drawn from
//! its JSON, and in [`assets`] the pages' scripts and styles by names that
//! hold a hash of their bytes. The axum server and its routes stay in
//! industry; this crate only draws pages, from plain data in and markup
//! out (the plan's section 4.1).

// Generated whole by `cargo xtask web`, with a preload list for every
// script; the pages use only some of them.
pub mod assets;
pub mod pages;
pub mod ticket_parts;

/// Where the pages' files lie on disk, for the tools that read them there
/// — industry's oracle first (the plan's section 4.3).
pub const ASSETS_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets");
