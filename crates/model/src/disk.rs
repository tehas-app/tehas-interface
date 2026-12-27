//! The disk guard's hold, as the snapshot carries it.

use serde::{Deserialize, Serialize};

/// The file system that holds the pool, as `df` read it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fs {
    /// Where that file system is mounted.
    pub mount: String,
    pub total: u64,
    pub free: u64,
}

/// Whether the disk guard holds every factory, as the loop read it this
/// turn, and why. It goes to `status.json`, where `industry status` and the
/// workshop show it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hold {
    /// Every factory gets a limit of 0. Running cycles go on.
    pub holding: bool,
    /// Why, in one line.
    pub why: String,
    /// The finding is older than industry's `disk::STALE_AFTER`: the guard may have stopped,
    /// so what it says is the disk as it last was, not as it is.
    pub stale: bool,
    /// The pool's file system as the finding read it, or None when it could
    /// not be read or there was no finding.
    #[serde(deserialize_with = "crate::present")]
    pub fs: Option<Fs>,
}

/// Bytes as a person reads them, in binary units.
pub fn human(b: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut n = b as f64;
    let mut unit = 0;
    while n >= 1024.0 && unit < UNITS.len() - 1 {
        n /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{b} B")
    } else {
        format!("{n:.1} {}", UNITS[unit])
    }
}
