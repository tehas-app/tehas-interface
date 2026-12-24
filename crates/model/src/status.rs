//! `industry status --json` as the pages read it: the parts of industry's
//! public status document (`api/status.sample.json`) that a page draws,
//! copied field for field from industry's `wire` crate. Industry fills a
//! [`View`] with a serde round trip of its own value. A field no page draws
//! is read past, never refused, so the document may grow.

use serde::{Deserialize, Deserializer, Serialize};

use crate::{Seconds, line, liveness};

/// The version of the status document a [`View`] reads, in `api`.
pub const API: u32 = 2;

/// The status document, under `api` [`API`]. A reader refuses another
/// version rather than guess at it. The lists read as empty when left out,
/// so a status from a loop older than one of them still reads.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct View {
    #[serde(deserialize_with = "api")]
    pub api: u32,
    /// The turn's clock.
    pub at: Seconds,
    pub pools: Vec<Pool>,
    /// The workshop's parts as the liveness check found them; empty without
    /// `[workshop]`.
    #[serde(default)]
    pub liveness: Vec<liveness::Part>,
    /// The optional parts the settings switch on. Empty from a loop that
    /// did not name them, which says nothing, not that everything is off.
    #[serde(default)]
    pub features: Vec<String>,
    /// Each factory of `[workshop]` with the line's record its last pass
    /// left.
    #[serde(default)]
    pub lines: Vec<line::Line>,
    /// Whether the disk guard holds every factory; null from a loop without
    /// `--state`.
    #[serde(default)]
    pub disk: Option<Disk>,
    /// That the disk guard holds every factory, also where [`View::disk`], which
    /// has the host and the reason, is left out.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hold: bool,
    /// Each registered annex (#2272, epic #2155 item 9): the factories it
    /// is on for, its release, whether it answered and when its view list
    /// last read, as the command puts the settings beside the view lists
    /// when it prints the view. The loop does not keep them. Empty when
    /// the settings register no annex or none were read.
    #[serde(default)]
    pub annexes: Vec<Annex>,
}

/// One registered annex as `industry status` lists it (#2272): its
/// name, the factories it is on for, the release industry runs of it,
/// whether it answered the workshop's last ask for its view list, and when
/// that list last read. Every field is written, null where it is not known.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Annex {
    /// The annex's name, as its `[annex.<name>]` entry registers it.
    pub name: String,
    /// The factories it is on for, by name: each factory's own `[workshop]
    /// annexes`, else industry's.
    pub factories: Vec<String>,
    /// The tag of the release industry runs of it; None when industry
    /// runs none (the plant runs elsewhere).
    #[serde(deserialize_with = "crate::present")]
    pub release: Option<String>,
    /// Whether it answered the poll's last ask, as
    /// industry reads its view list entry; None when that
    /// cannot be told.
    #[serde(deserialize_with = "crate::present")]
    pub reachable: Option<bool>,
    /// The second its view list last read, seconds since the epoch; None
    /// while none has. Its age is the reader's, against its own clock.
    #[serde(deserialize_with = "crate::present")]
    pub view_list_at: Option<Seconds>,
    /// The kind of the poll's last failed ask of it, while it lasts, as
    /// its view list entry says.
    #[serde(deserialize_with = "crate::present")]
    pub fault: Option<String>,
}

/// `api` as a reader takes it: [`API`], or an error that names the version.
fn api<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    let v = u32::deserialize(d)?;
    if v == API {
        Ok(v)
    } else {
        Err(serde::de::Error::custom(format!(
            "status api {v}, where this reader knows {API}"
        )))
    }
}

/// The disk guard's hold in the snapshot, with the host it is on. Every
/// field is written, null where it is not known, so a reader can tell a
/// field not known from a snapshot that lacks it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Disk {
    /// The host's name as the loop read it, or None when it could not.
    #[serde(deserialize_with = "crate::present")]
    pub host: Option<String>,
    #[serde(flatten)]
    pub hold: crate::disk::Hold,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pool {
    pub name: String,
    pub ceiling: u32,
    pub max_wait: Seconds,
    /// The cycles that run in the whole pool, also those of factories that are
    /// not in `factories`. None where `factories` has them all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running: Option<u64>,
    pub factories: Vec<Factory>,
}

impl Pool {
    /// The cycles that run in it.
    pub fn runs(&self) -> u64 {
        let all = || self.factories.iter().map(|f| u64::from(f.running)).sum();
        self.running.unwrap_or_else(all)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Factory {
    pub name: String,
    pub priority: String,
    /// The tag its `factory.toml` held when the loop read the settings.
    pub tag: String,
    /// What the factory last reported it runs, from `tehas api --json`.
    /// None when it never answered, reports no tag, or reported something
    /// industry will not keep. The answer is only as fresh as the loop's
    /// five-minute question about what the factory runs.
    pub installed: Option<String>,
    pub running: u32,
    /// The allowance; none before the factory's first decision.
    pub cycles: Option<u32>,
    pub plan: Option<bool>,
    pub why: Option<String>,
    /// Seconds held for priority.
    pub held: Seconds,
    /// Reported stuck: room, issues in line and every slot it could use,
    /// and no start for longer than the pool's `stuck_after`. Not held:
    /// nothing industry decides keeps it from starting.
    #[serde(default)]
    pub stuck: bool,
    /// Seconds with room and issues in line and no start.
    #[serde(default)]
    pub stuck_for: Seconds,
    /// What each issue in line waits on, as the factory says it. Empty
    /// while its tehas does not say: a stuck factory is still reported.
    #[serde(default)]
    pub blockers: Vec<String>,
    /// The last problem logged, while it lasts.
    pub problem: Option<String>,
    /// The alerts that hold, newest first (tehas-industry#470).
    #[serde(default)]
    pub alerts: Vec<crate::alerts::Alert>,
}
