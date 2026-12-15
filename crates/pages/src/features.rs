//! The Interface's features as typed names, and the registry of them, from
//! the specs `.tehas/features.toml` is written from (tehas-standard std5,
//! C11). What is between the `@jig` lines is written by `tehas-jig apply`,
//! from the jig `.tehas/jigs/feature-registry`; a test of this crate holds
//! it to the record. `assets/features.pure.js` is the same for the scripts.

use serde::{Deserialize, Serialize};

/// Every feature of the Interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Feature {
    // @jig:begin variants
    /// An annex's screens open through the Interface's forwarding door
    #[serde(rename = "ui-door")]
    UiDoor,
    /// The pages' scripts, styles, fonts and images are served by the Interface's server crate
    #[serde(rename = "ui-files")]
    UiFiles,
    /// The page routes industry serves are built from the Interface's registrations
    #[serde(rename = "ui-router")]
    UiRouter,
    /// Signing in and out is served by the Interface
    #[serde(rename = "ui-signin")]
    UiSignin,
    /// The lists of views and the annexes' view pages come from the Interface
    #[serde(rename = "ui-views")]
    UiViews,
    // @jig:end variants
}

impl Feature {
    /// Its name in the record, in settings and in the pages.
    pub fn name(self) -> &'static str {
        match self {
            // @jig:begin names
            Feature::UiDoor => "ui-door",
            Feature::UiFiles => "ui-files",
            Feature::UiRouter => "ui-router",
            Feature::UiSignin => "ui-signin",
            Feature::UiViews => "ui-views",
            // @jig:end names
        }
    }
}

/// Where a feature is in its life (C11 item 7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Building,
    Shipped,
    Retiring,
    Retired,
}

/// What the record says of a feature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Declared {
    pub feature: Feature,
    pub state: State,
    /// On unless a person turns it off.
    pub default: bool,
    /// Retiring: the release that removes its flag.
    pub removal: Option<&'static str>,
}

/// The registry, in the order of the names.
pub const REGISTRY: &[Declared] = &[
    // @jig:begin registry
    Declared {
        feature: Feature::UiDoor,
        state: State::Building,
        default: false,
        removal: None,
    },
    Declared {
        feature: Feature::UiFiles,
        state: State::Building,
        default: false,
        removal: None,
    },
    Declared {
        feature: Feature::UiRouter,
        state: State::Building,
        default: false,
        removal: None,
    },
    Declared {
        feature: Feature::UiSignin,
        state: State::Building,
        default: false,
        removal: None,
    },
    Declared {
        feature: Feature::UiViews,
        state: State::Building,
        default: false,
        removal: None,
    },
    // @jig:end registry
];
