//! How old an answer of industry's is and whether the read behind it failed
//! since: what the calls of the token use (3) and of millwright's activity (6)
//! say beside their numbers, both in the same way (the design's 2.4).
//!
//! Industry reads both on its own clock and keeps the last good one. A call
//! answers from what is kept:
//!
//! - with a good read, 200, its body, and the seconds since in `Age`;
//! - with none yet, a 503 problem of the type [`NOT_READ_YET`];
//! - and in both, a header with a [`Failure`] where the last try gave nothing.
//!   Its name is with the socket's others, in tehas-interface-inside.
//!
//! So a 503 without that header was not asked for yet, and one with it was
//! asked for and gave no answer. An industry that does not say any of this
//! is read as one that says no more than it did before.

use serde::{Deserialize, Serialize};

/// The last part of the problem type of a call whose read never went well.
pub const NOT_READ_YET: &str = "not-read-yet";

/// Why a read gave nothing. The error's own text is never sent: it can hold a
/// path, or a line of the records.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "&'static str")]
pub enum FailureKind {
    /// Nothing came, or not in time: the gate is down or refuses.
    NoAnswer,
    /// Something came that does not read.
    Unreadable,
    /// Somebody else holds it.
    Locked,
    /// Anything else, and any word that this version does not know.
    #[default]
    Other,
}

impl From<FailureKind> for &'static str {
    fn from(kind: FailureKind) -> &'static str {
        match kind {
            FailureKind::NoAnswer => "no-answer",
            FailureKind::Unreadable => "unreadable",
            FailureKind::Locked => "locked",
            FailureKind::Other => "other",
        }
    }
}

impl From<String> for FailureKind {
    fn from(word: String) -> FailureKind {
        match word.as_str() {
            "no-answer" => FailureKind::NoAnswer,
            "unreadable" => FailureKind::Unreadable,
            "locked" => FailureKind::Locked,
            _ => FailureKind::Other,
        }
    }
}

/// The last try of a read, when it failed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Failure {
    pub kind: FailureKind,
    /// When, in seconds since the epoch.
    pub at: Option<i64>,
}

impl Failure {
    /// The value of the header that says it, JSON.
    pub fn header(&self) -> String {
        serde_json::json!(self).to_string()
    }

    /// What a value of that header says. One that does not read still says
    /// that the read failed.
    pub fn read(value: &[u8]) -> Failure {
        serde_json::from_slice(value).unwrap_or_default()
    }
}

/// What industry has of a read it repeats.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading<T> {
    /// The last read that went well, None before the first.
    pub last: Option<T>,
    /// How many seconds ago that was. None when the answer does not say.
    pub age: Option<u64>,
    /// The last try, when it failed.
    pub failed: Option<Failure>,
}
