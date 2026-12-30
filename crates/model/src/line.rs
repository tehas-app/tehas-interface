//! The line's record of each factory of `[workshop]`, as the status carries
//! it: industry's `wire::Line` over `queue::line::Record`. The table drawn
//! from the records is the queue's logic and stays in industry, which hands
//! it to the page as [`crate::LineRows`].

use serde::{Deserialize, Serialize};

/// How many issues stand in each state the line is read by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counts {
    pub can_start: u32,
    /// Waits for a person's `tehas:ready`.
    pub needs_approval: u32,
    /// Waits for other issues, or held on a blocker nobody can name.
    pub waits: u32,
    /// In review with a stopped cycle.
    pub stuck: u32,
    /// A run, a planning turn or a plugin's phase is going on.
    pub running: u32,
    /// Held for someone: the millwright's reservation or industry's hold.
    #[serde(default)]
    pub held: u32,
    /// In review, with no stopped cycle.
    #[serde(default)]
    pub in_review: u32,
}

/// The slots of the factory.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Slots {
    /// Its size's concurrency.
    pub lanes: u32,
    /// What industry allows it now; none before industry's first decision
    /// reached the workshop.
    pub allowed: Option<u32>,
    /// The cycles its own status says are running.
    pub busy: u32,
    /// More or fewer may run than `busy`: the status was old, or did not say all.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub busy_unsure: bool,
}

/// What the queue read last said, by the time of the pass.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Queue {
    /// When GitHub was read, in seconds since the epoch.
    pub read_at: i64,
    pub slots: Slots,
    pub counts: Counts,
    /// How old the oldest issue that needs approval is, in seconds.
    pub oldest_approval: Option<i64>,
}

/// The millwright's shift in progress.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shift {
    pub started: i64,
    pub minutes: i64,
    /// The context as its first pass settled.
    pub start_context: Option<u64>,
    /// Its highest context so far.
    pub peak: u64,
    /// What ended the shift before it ("hours" or "context"), when this
    /// process saw one end.
    pub last_end: Option<String>,
}

/// The commands the millwright's merge guard held on one day: commands it
/// could not read as a merge and refused without running. A held read gave
/// the session no answer, so a day with many is a day the pass read little.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Holds {
    /// The day, in UTC, as `YYYY-MM-DD`.
    pub day: String,
    pub count: u32,
}

/// One factory's line as of one pass.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub factory: String,
    /// When the pass settled, in seconds since the epoch.
    pub at: i64,
    /// A record older than this, in seconds, is stale: the pass max age the
    /// liveness check holds the factory's passes to.
    pub fresh_for: i64,
    /// None when the queue was not read yet.
    pub queue: Option<Queue>,
    /// None when no shift is up.
    pub shift: Option<Shift>,
    /// The guard's holds on the pass's day; none when they were not counted.
    /// Records from before the count have none, and kept records are read
    /// again, so it stays optional.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holds: Option<Holds>,
}

/// One factory's latest record as the loop read it, or why it has none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub factory: String,
    pub record: Option<Record>,
    pub problem: Option<String>,
}
