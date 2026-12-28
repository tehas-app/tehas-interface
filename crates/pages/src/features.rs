//! Interface's features as typed names, and the registry of them, from
//! the specs `.tehas/features.toml` is written from (tehas-standard std5,
//! C11). What is between the `@jig` lines is written by `tehas-jig apply`,
//! from the jig `.tehas/jigs/feature-registry`; a test of this crate holds
//! it to the record. `assets/features.pure.js` is the same for the scripts.

use serde::{Deserialize, Serialize};

/// Every unfinished feature of Interface: only these have a flag.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Feature {
    // @jig:begin variants
    // ui-program is shipped: it has no flag, so no name here.
    // @jig:end variants
}

impl Feature {
    /// Its name in the record, in settings and in the pages.
    pub fn name(self) -> &'static str {
        match self {
            // @jig:begin names
            // ui-program is shipped: it has no flag, so no name here.
            // @jig:end names
        }
    }
}

/// Where a feature is in its life (C11 item 7). An unfinished one is off and
/// has a flag; the others are on and have none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Building,
    Experimental,
    Shipped,
    Retiring,
}

impl State {
    /// Whether a feature in this state has a flag.
    pub fn has_flag(self) -> bool {
        matches!(self, State::Building | State::Experimental)
    }
}

/// What the record says of a feature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Declared {
    pub name: &'static str,
    pub state: State,
    /// Retiring: the major it goes in.
    pub removal: Option<&'static str>,
}

/// The registry: every feature, with a flag or without, in the order of the
/// names.
pub const REGISTRY: &[Declared] = &[
    // @jig:begin registry
    Declared {
        name: "ui-program",
        state: State::Shipped,
        removal: None,
    },
    // @jig:end registry
];
