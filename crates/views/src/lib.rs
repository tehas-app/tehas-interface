//! tehas-interface-views: the view lists the annexes publish, and the views
//! of their embedded plugins (the plan's section 8.4, E3; U2a), copied from
//! tehas-industry's workshop.
//!
//! **Unstable.** Every item is behind the cargo feature `unstable-routes`,
//! off by default, and may change in any release until the industry feature
//! that uses it ships (the plan's M5).
//!
//! - [`view_list`] reads one part's list, and [`wire::view_list`] is the
//!   typed shape of it and of what the poll keeps.
//! - [`view_lists`] asks each registered annex for its list, keeps and ages
//!   the answers, and reads the views of the embedded plugins that a page's
//!   bar may frame.
//! - [`annex_view`] answers for an annex's view site, `<annex>-view`, which
//!   serves the embedded plugin files.
//!
//! The crate reads no setting, no file and no environment variable. Industry
//! hands in, behind two traits, which annexes there are and where
//! ([`Registry`]) and the copies it vouched for ([`Vouched`]); and as
//! arguments the HTTP client the lists are asked with, the clock, the
//! origins that may frame a view, and how the poll's file is written
//! ([`view_lists::WriteAtomic`]). It says what it leaves out, and each
//! fault once, on stderr in the words of industry's journal, as the copied
//! code does.
//!
//! What the caller holds, as in industry:
//!
//! - a list's `title` and `source.path` are a plant's own words. They are
//!   free of characters that hide, and nothing more is checked of them: who
//!   draws them escapes them, and links a path only when it stays on the
//!   site;
//! - what [`view_lists::Kept::fresh`] and [`view_lists::Kept::plugin_views`]
//!   give is drawn for a person signed in only, and never on the sign-in's
//!   own page. Nothing here asks who is reading;
//! - a plugin's view is framed with a `sandbox` of `allow-scripts` alone, so
//!   that its origin is opaque: no `allow-same-origin`, no forms, no pop-ups
//!   and no navigation of the page around it;
//! - a view whose [`view_lists::PluginView::page`] is set is linked to its
//!   own page, `/v/<annex>/<view>`, and never framed in the bar;
//! - a page that frames a [`view_lists::PluginView`] names
//!   [`annex_view::scope`] of it in its `frame-src`, and no more than that;
//! - the origins given to [`annex_view::site`] are origins and nothing more.
//!   They go into the `frame-ancestors` of the answer's policy as they are,
//!   unchecked, and with one that no header can hold the file is answered
//!   with no policy at all.

#![cfg(feature = "unstable-routes")]

mod seams;
mod settings;
#[cfg(test)]
mod testing;
pub mod view_list;
mod web;
pub mod wire {
    //! The shapes `industry status --json` shares with the poll.
    pub mod view_list;
}

pub use seams::{Registry, Vouched};
pub use web::{annex_view, ask, view_lists};

/// A field that must be there, null where its writer did not know it: serde
/// reads a missing `Option` as none, which would make a field left out read
/// as one not known.
fn present<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de>,
{
    serde::Deserialize::deserialize(d)
}
