//! tehas-interface-model: the plain page models, the data a page is drawn
//! from (the plan's section 2, P1). Industry fills them and the pages read
//! them. Each is `Serialize` and `Deserialize`, so it can cross a process
//! boundary later, and none names an industry type.
//!
//! [`status`] and its parts ([`alerts`], [`disk`], [`line`], [`liveness`])
//! are read from industry's public status document; the structs here are what
//! the landing page needs beside it. [`usage`] is read from the gate's
//! `usage --json` and `live --json` (P3).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

pub mod alerts;
pub mod disk;
pub mod line;
pub mod liveness;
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

/// Where Obeya is, `[annex.obeya] url`, and the factories it is on for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObeyaLinks {
    pub origin: String,
    pub factories: BTreeSet<String>,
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
