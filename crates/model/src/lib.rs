//! tehas-interface-model: the plain page models, the data a page is drawn
//! from (the plan's section 2, P1). Industry fills them and the pages read
//! them. Each is `Serialize` and `Deserialize`, so it can cross a process
//! boundary later, and none names an industry type.
//!
//! [`status`] and its parts ([`alerts`], [`disk`], [`line`], [`liveness`])
//! are read from industry's public status document. [`activity`] is its own
//! state, which it converts. [`usage`] is read
//! from the gate's `usage --json` and `live --json` (P3). [`hello`] is what
//! industry answers on `ui.sock` (N1, the design's 2.4) and [`annexes`]
//! what it answers there of its annexes (N2a), [`reading`] how old an answer
//! there is and what failed since, [`seen`] by which rights it was made, and
//! [`people`] what the two say to sign a person in and out. The structs here are
//! what the pages need beside them.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

pub mod activity;
pub mod alerts;
pub mod annexes;
pub mod disk;
pub mod hello;
pub mod line;
pub mod liveness;
pub mod people;
pub mod reading;
pub mod seen;
pub mod status;
pub mod usage;

/// Seconds since the epoch, or a span of them, as `decision::Seconds` is.
pub type Seconds = i64;

/// What the settings say of the factories, for the pages: which names are
/// factories, the repository of each factory with a chat, for its GitHub
/// links. A factory's tag is not here: it comes from
/// `industry status --json`, which the loop refreshes every 30 seconds and
/// which holds what factory.toml says.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Known {
    pub factories: BTreeSet<String>,
    pub repos: BTreeMap<String, String>,
    /// The gateway's pools as a person on the tailnet calls them.
    pub endpoints: Vec<Endpoint>,
}

/// One pool as a person points a tool at it: the base URL on the tailnet
/// and the models there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Endpoint {
    pub pool: String,
    pub url: String,
    pub models: Vec<String>,
}

/// The page an annex has for people, and the factories it is linked for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnnexPage {
    /// The annex's name, as its `[annex.<name>]` entry registers it.
    pub name: String,
    /// The whole address, or a path of the pages' own site, in which `{factory}`
    /// stands for a factory's name.
    pub url: String,
    pub factories: BTreeSet<String>,
}

/// Where the pages link a factory's ticket. With the landing site's origin,
/// the ticket's page in the shell, `<landing origin>/f/<factory>/t/<n>`
/// (#2098, spec `docs/specs/2026-12-01-ui-layer.md`), which links on to
/// GitHub; not the factory site's `/host/ticket/<n>`, which only redirects
/// there. Without one, as when no sign-in is set up, no link: a ticket's
/// address on its own site is the ports' link (#1950). Only a factory with
/// a repository in `repos` is in `[workshop]` and so has ticket pages; any
/// other has no link.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TicketLinks {
    /// The landing site's origin, as `auth::Sites::site(false)` gives it.
    pub landing: Option<String>,
    /// Each factory's `owner/name`.
    pub repos: BTreeMap<String, String>,
}

impl TicketLinks {
    /// The address of `factory`'s ticket `issue`, if it has one.
    pub fn href(&self, factory: &str, issue: u64) -> Option<String> {
        let base = self.base(factory)?;
        Some(format!("{base}{issue}"))
    }

    /// The address of `factory`'s tickets, which a ticket's number ends, if
    /// it has one.
    pub fn base(&self, factory: &str) -> Option<String> {
        self.repos.get(factory)?;
        let landing = self.landing.as_deref()?.trim_end_matches('/');
        is_name(factory).then(|| format!("{landing}{}", shell_ticket_path(factory, "")))
    }
}

/// The largest number of a ticket that a page is drawn for.
pub const ISSUE_MAX: u64 = 999_999_999;

/// The number of a ticket as an address names it: digits with no zero in front,
/// from 1 to [`ISSUE_MAX`].
pub fn issue_number(s: &str) -> Option<u64> {
    let digits = !s.starts_with('0') && s.bytes().all(|b| b.is_ascii_digit());
    let number = digits.then(|| s.parse().ok()).flatten();
    number.filter(|n| *n <= ISSUE_MAX)
}

/// A factory's ticket page inside the shell (#2098, spec 5's table): the
/// factory's name, then the issue's number.
const P_SHELL_TICKET: &str = "/f/{name}/t/{n}";

/// The shell's address of ticket `n` of factory `f` on the landing site
/// (#2098, spec 5's table), written from its shape, `P_SHELL_TICKET`,
/// the one owner of the spelling. An empty `n` is the address without
/// its number, which the queue's links end with.
fn shell_ticket_path(f: &str, n: &str) -> String {
    P_SHELL_TICKET.replace("{name}", f).replace("{n}", n)
}

/// Whether `s` can be a factory's name: a DNS label, since the name is its
/// dashboard's (`<factory>.<domain>`). A path of the internal API takes no other as
/// a segment, and a press on one is not there.
pub fn is_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 63
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !s.starts_with('-')
        && !s.ends_with('-')
}

/// The line's table as the landing page draws it, computed by industry from
/// the status's `lines` at the moment the page is drawn: the rows and what
/// is stale are its queue's logic (`queue::line::rows` and `stale`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineRows {
    /// The panel's head: how many records are stale or missing.
    pub head: String,
    /// The factories, one column each. Empty when the status carries no
    /// records, and the page then draws no panel.
    pub columns: Vec<String>,
    /// Each row's label and its cells, one per column: the text, and
    /// whether it is a problem.
    pub rows: Vec<(String, Vec<(String, bool)>)>,
}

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
