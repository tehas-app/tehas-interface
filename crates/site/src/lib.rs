//! What the Interface's pages share, moved from tehas-industry's `site`
//! crate at v2.1.0-beta.2 (the plan's section 1.2): in [`html`] the one
//! HTML escape and the askama escaper, in [`markdown`] the one Markdown
//! renderer, in [`theme`] the factory's theme, fonts and favicon read from
//! `vendor/tehas/host/fun`, and in [`numbers`] the plain number words of
//! the pages. The reply helpers, bearer parsing, gzip and the modules
//! reader stay in industry: they are serving, not pages.

pub mod html;
pub mod markdown;
pub mod numbers;
pub mod theme;

pub use html::{Html, escape};
