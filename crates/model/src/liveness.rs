//! The workshop's parts as the liveness check found them.

use serde::{Deserialize, Serialize};

use crate::Seconds;

/// One part as `industry status` and the landing page show it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    pub name: String,
    /// Since when it has failed; none while it works.
    pub failing_since: Option<Seconds>,
    pub why: Option<String>,
}
