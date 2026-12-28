//! The flag values the pages take. No program reads a `[flags]` table yet,
//! and none hands a value in: no feature is unfinished. The first one with a
//! flag brings the reading, which settles what is on from
//! [`crate::features::REGISTRY`] and what a person set, and hands the answer
//! in here. The scripts read the same answer from the shell's root element,
//! with `assets/flags.pure.js`.

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::features::{Declared, Feature, REGISTRY};

/// Which features are on. A feature not named is off, so the default is
/// every feature off. Written as the list of the names that are on; a name
/// that is no feature does not read.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Flags(BTreeSet<Feature>);

impl Flags {
    /// Whether `feature` is on: what a seam asks.
    pub fn on(&self, feature: Feature) -> bool {
        self.0.contains(&feature)
    }
}

/// The flags with these features on, and every other off.
impl FromIterator<Feature> for Flags {
    fn from_iter<I: IntoIterator<Item = Feature>>(on: I) -> Flags {
        Flags(on.into_iter().collect())
    }
}

/// Each feature that has a flag, with `on` or `off`, as `data-flags` carries
/// them: `the-feature=off,other-feature=on,...`; nothing, while no feature is
/// unfinished.
impl fmt::Display for Flags {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let flagged = REGISTRY.iter().filter(|d| d.state.has_flag());
        for (i, Declared { name, .. }) in flagged.enumerate() {
            let comma = if i == 0 { "" } else { "," };
            let on = self.0.iter().any(|feature| feature.name() == *name);
            let is = if on { "on" } else { "off" };
            write!(f, "{comma}{name}={is}")?;
        }
        Ok(())
    }
}

/// What the shell is handed for the pages' scripts. The shell writes it
/// on its root element ([`crate::pages::Shell::handing`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandIn {
    /// `data-flags`.
    pub flags: Flags,
    /// `data-apis`: the APIs industry serves and the version of each, as its
    /// `x-industry-apis` header has them, `obeya=2.0,view-list=2.0`.
    pub apis: String,
}
