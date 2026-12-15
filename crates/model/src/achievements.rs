//! What the factories finished, as the Achievements panel draws it: the cards
//! and heads industry works out from GitHub's closed issues and each
//! factory's history (its `crates/workshop-sync/src/achievements.rs`), and
//! when those were read. The rule and the reads stay in industry.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// A rate at or above this reads whole, and below it with one decimal: the
/// drawing (#377) owns the formats and this band, and the card's numbers are
/// what it formats. Recorded here so the panel and the cards break at the
/// same number.
pub const RATE_WHOLE: f64 = 10.0;

/// The mark beside a card's success.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mark {
    /// Every cycle went through: done on the first try.
    Gold,
    /// At least 2 in 3 went through.
    Silver,
    /// At least 1 in 3 went through.
    Bronze,
    /// Fewer, or no cycle at all: the percent shows alone.
    None,
}

impl Mark {
    /// The word beside the medal, so the mark does not rest on colour
    /// alone. `None` has none.
    pub fn word(self) -> Option<&'static str> {
        match self {
            Mark::Gold => Some("Gold"),
            Mark::Silver => Some("Silver"),
            Mark::Bronze => Some("Bronze"),
            Mark::None => None,
        }
    }
}

/// The tokens of one issue, from the gate's `by_issue`. Absent when they
/// are not recorded: a card then shows no tokens line, never a 0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tokens {
    pub input: u64,
    pub output: u64,
}

/// The head of one tab: what finished, in the window.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Head {
    /// `None` for the All tab.
    pub factory: Option<String>,
    /// The epics and tickets closed as completed in the window and credited
    /// to the factory: the same rule as the cards, so a head never credits an
    /// issue built on the side. With no history, every closed one.
    pub epics: usize,
    pub tickets: usize,
    /// The issues closed as completed in the window and left out for having
    /// no work time. `None` when the history did not answer, which cannot
    /// say, and is not a count of 0.
    pub uncredited: Option<usize>,
    /// The active hours of every ended run of the window. `None` when the
    /// factory has no history, which is not 0.
    pub hours: Option<f64>,
    /// The tokens of the 7 days, when any are recorded.
    pub tokens: Option<Tokens>,
    /// The share of the factory's cycles that went through, of every cycle
    /// of the window, not only the cards'. `None` with no history.
    pub success: Option<u8>,
    /// How many history lines the panel could not read: a `kind` that is
    /// neither a cycle nor a planning turn, or not a line of tehas history.
    /// `None` when the history did not answer at all, which is not a
    /// count of 0. The panel says it in words, so a telemetry rename reads as
    /// "the panel could not read these", not as a factory that did no work.
    pub unreadable: Option<usize>,
}

/// One card.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Card {
    pub factory: String,
    pub issue: u64,
    pub title: String,
    /// The first paragraph of the body, markdown stripped, cut at a word.
    /// Empty when the body holds no prose.
    pub description: String,
    /// When it was closed, in seconds since the epoch.
    pub closed_at: i64,
    pub epic: bool,
    /// For an epic, its parts, as `github::parts` reads them.
    pub parts: Vec<u64>,
    /// For an epic, how many of those parts are closed as completed.
    pub parts_done: usize,
    /// The active hours, `3.4` for three hours twenty-four minutes; `None`
    /// with no history for the factory, which the panel says in words. The
    /// unit is the drawing's, as `seconds` is the same span counted whole.
    pub hours: Option<f64>,
    /// The seconds behind `hours`, as the count of one card's runs: the
    /// number the panel divides by, and the one a reader may check.
    pub seconds: Option<i64>,
    /// Changed lines per active hour, `420.0`; `None` below
    /// `MIN_ACTIVE_SECONDS`, with no history, or with no changed lines.
    pub throughput: Option<f64>,
    /// The changed lines under the throughput; `None` when there are none,
    /// or when the read did not answer the fields.
    pub lines: Option<u64>,
    /// An epic's parts closed per active day, `2.1`; a ticket never has
    /// one, nor an epic whose parts are all open. A rate of 0 parts is no
    /// rate, as `lines` filters 0.
    pub parts_per_day: Option<f64>,
    /// The share of cycles that went through; `None` with no cycle at all.
    pub success: Option<u8>,
    pub mark: Mark,
    /// `None` when they are not recorded.
    pub tokens: Option<Tokens>,
}

/// The cards, in the order the panel draws them: epics, then tickets, each
/// newest close first.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Cards {
    pub epics: Vec<Card>,
    pub tickets: Vec<Card>,
    /// The All tab first, then one per factory, in the order given.
    pub heads: Vec<Head>,
}

/// What the page keeps of the reads behind the cards, of each factory.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    pub factories: BTreeMap<String, Factory>,
    /// The history reads are off because industry.toml has no `[archive]`:
    /// the gate's `factory history <p>` refuses without one, so the workshop
    /// never asks, and the panel says history is not set up rather than that
    /// a read failed.
    pub history_off: bool,
}

/// When each read of one factory was made, and why the last one failed and
/// when, once it has: the cards are then those of the last read that worked.
/// `None` for each is the state before the factory's first pass.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Factory {
    /// When the closed issues were read (seconds since the epoch).
    pub closed_at: Option<i64>,
    pub closed_failed: Option<(String, i64)>,
    pub history_at: Option<i64>,
    pub history_failed: Option<(String, i64)>,
}
