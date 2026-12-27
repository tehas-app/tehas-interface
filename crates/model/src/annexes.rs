//! What the internal API answers of the annexes on `ui.sock`, `GET
//! /v1/annexes` (the design's 2.4 endpoint 30): the names industry
//! registers, the origins they are at, whether their view site is served,
//! the release each is pinned at, the factories each is on for, what its own
//! view list puts in the menu, and the page it has for people. Industry fills it from the settings, from
//! the folder of the copies and from the lists it asks the annexes for; the
//! Interface reads it and asks nothing else. The `views` crate draws its `Registry` and `Vouched`
//! seams of these (U2a: name, url, served, view site, pin), and the
//! door's plants come of them with N7.

use serde::{Deserialize, Serialize};

/// Every registered annex, in the registry's order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Annexes {
    pub annexes: Vec<Annex>,
}

/// One annex as the settings and the folder of the copies know it. The
/// fields answer the seams' asks one for one: `Registry::url` reads
/// [`Annex::origin`], `Registry::view_site` [`Annex::view_origin`],
/// `Registry::served` holds the names with [`Annex::served`], and
/// `Vouched::pinned` reads [`Annex::pinned`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Annex {
    /// The annex's name, as its `[annex.<name>]` entry registers it.
    pub name: String,
    /// Where the annex itself is: its `[annex.<name>] url`, an http or
    /// https origin a browser could be sent to.
    pub origin: String,
    /// The origin of the annex's view site beside the landing site, as a
    /// browser writes it; None while there is no landing site, that is
    /// with no sign-in set up. Not knowing is not being unserved.
    #[serde(deserialize_with = "crate::present")]
    pub view_origin: Option<String>,
    /// Whether its view site is served: registered with a release and on
    /// for at least one factory when the workshop started. One that is
    /// off or removed is false.
    pub served: bool,
    /// The release tag the settings pin the annex at now; None when they
    /// pin none, which the view site says in words rather than drawing
    /// an empty version.
    #[serde(deserialize_with = "crate::present")]
    pub pinned: Option<String>,
    /// The factories the annex is on for, by name, in industry's order.
    /// Read when the workshop started, as [`Annex::served`] is, and not at
    /// each ask as the pin is. They are not told by `served`: that is about
    /// the view site alone, so an annex may have factories and serve no view
    /// (it runs no release of industry's), or serve its view and have none
    /// here. Industry 2.2 can say this of Obeya alone, and only while it has
    /// Obeya's key; of any other annex it says none. Always written: with
    /// the field left out the answer does not read.
    pub factories: Vec<String>,
    /// The views its own list puts in the menu of the pages, in the list's
    /// order: those of the annex's own site-relative pages, and none of an
    /// embedded plugin, which its copy tells. None while industry keeps no
    /// list of the annex. An industry older than the field leaves it out,
    /// and that reads as none.
    #[serde(default)]
    pub menu: Vec<MenuView>,
    /// The page the annex has for people, as a path of [`Annex::origin`] in
    /// which `{factory}` stands for a factory's name. None where it has no such
    /// page, and an industry older than the field leaves it out, which reads as
    /// none too.
    #[serde(default)]
    pub page: Option<String>,
}

/// One view of an annex's own list for the menu. The words and the address are
/// the annex's: who draws them holds them to its own limits.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MenuView {
    /// Names the view within its annex's list.
    pub id: String,
    /// What the menu calls it.
    pub title: String,
    /// Its place in the menu. Smaller comes first.
    pub order: u64,
    /// Where it leads, as the list has it: `{factory}` in it stands for a
    /// factory's name.
    pub path: String,
}
