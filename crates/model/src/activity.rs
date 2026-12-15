//! Millwright's activity as the landing page draws it: what it did to each
//! factory's tickets, as industry read it from millwright's memory (its
//! `crates/workshop-sync/src/activity.rs`). The read stays in industry.

use serde::{Deserialize, Serialize};

/// How many actions each view shows: the whole industry's and each
/// factory's.
pub const LATEST: u32 = 20;

/// Verbs that log no change to a ticket: a pass's own notes and its
/// checks that found nothing to do. The panel leaves them out, so it reads
/// as what millwright did, not what it looked at.
pub const NOT_ACTIONS: [&str; 7] = ["note", "check", "checked", "ok", "pass", "idle", "nothing"];

/// One action millwright logged.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Act {
    /// Its row in the memory, which orders actions logged in one second.
    pub seq: i64,
    /// When, in seconds since the epoch.
    pub at: i64,
    pub factory: String,
    /// 0 when the action was on the factory, not on one ticket.
    pub issue: u64,
    pub verb: String,
    /// Why and what, in millwright's words.
    pub detail: String,
}

/// Whether `a` changed something, and so belongs on the panel.
pub fn is_action(a: &Act) -> bool {
    !NOT_ACTIONS.contains(&a.verb.to_lowercase().as_str())
}

/// The newest `LATEST` of `acts`, of `factory` alone when given, newest
/// first.
pub fn latest<'a>(acts: &'a [Act], factory: Option<&str>) -> Vec<&'a Act> {
    let mut picked: Vec<&Act> = acts
        .iter()
        .filter(|a| is_action(a) && factory.is_none_or(|f| a.factory == f))
        .collect();
    picked.sort_by_key(|a| std::cmp::Reverse((a.at, a.seq)));
    picked.truncate(LATEST as usize);
    picked
}

/// What the page has of the memory.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    /// The last read that worked; None before the first.
    pub acts: Option<Vec<Act>>,
    /// Why the last read failed, when it did. The last good one stays.
    pub failed: Option<String>,
}
