//! The table, and the one function that makes it. The rule is on the crate's
//! page.

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::prefix::is_plain;
use crate::{Kind, Part, Prefix, Registration};

/// The routes of one site in order, and what was left out of them. Only
/// [`build`] makes one, so every table keeps the rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    routes: Vec<Registration>,
    dropped: Vec<Dropped>,
}

/// A registration that is not in the table, and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dropped {
    pub registration: Registration,
    pub reason: Reason,
}

/// Why a registration was dropped. Where more than one other stands in its
/// way, the first in the table's order is named.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reason {
    /// A door that is not under `/annex/<its part>/`, or a view that could
    /// answer under `/annex/`.
    Outside,
    /// A core route is there.
    Core { prefix: Prefix },
    /// Another registration of a part is there, and it is dropped too. The
    /// part may be the same one.
    Part { part: Part, prefix: Prefix },
}

/// Two core routes of one shape with a method in common.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreClash(pub Box<(Registration, Registration)>);

/// The route that answers a request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found<'a> {
    pub route: &'a Registration,
    /// What each `{name}` of the route's prefix stands for, in order, as the
    /// path spells it.
    pub binds: Vec<(&'a str, &'a str)>,
}

/// The table of a set of registrations of one site, by the rule on the
/// crate's page. It refuses a set only for a mistake among the core's routes.
pub fn build(set: impl IntoIterator<Item = Registration>) -> Result<Table, CoreClash> {
    // In a set the same registration twice is one, and the order is the
    // table's, not the input's.
    let set: BTreeSet<Registration> = set.into_iter().collect();
    let (core, parts): (Vec<_>, Vec<_>) = set.into_iter().partition(|r| r.kind == Kind::Core);
    for (i, a) in core.iter().enumerate() {
        let twin = |b: &&Registration| a.prefix.same_shape(&b.prefix) && a.methods.meet(&b.methods);
        if let Some(b) = core[i + 1..].iter().find(twin) {
            return Err(CoreClash(Box::new((a.clone(), b.clone()))));
        }
    }

    let mut dropped = Vec::new();
    let mut left = Vec::new();
    for r in parts {
        let reason = if at_home(&r) {
            let there = core.iter().find(|c| c.prefix.touches(&r.prefix));
            there.map(|c| Reason::Core {
                prefix: c.prefix.clone(),
            })
        } else {
            Some(Reason::Outside)
        };
        match reason {
            Some(reason) => dropped.push(Dropped {
                registration: r,
                reason,
            }),
            None => left.push(r),
        }
    }

    let mut routes = core;
    for r in &left {
        match left.iter().find(|other| clash(r, other)) {
            Some(other) => dropped.push(Dropped {
                registration: r.clone(),
                reason: Reason::Part {
                    part: other.part.clone(),
                    prefix: other.prefix.clone(),
                },
            }),
            None => routes.push(r.clone()),
        }
    }
    routes.sort();
    dropped.sort_by(|a, b| a.registration.cmp(&b.registration));
    Ok(Table { routes, dropped })
}

/// Whether a part's registration is where its kind may be.
fn at_home(r: &Registration) -> bool {
    if r.kind == Kind::Door {
        r.prefix.at_door_of(&r.part)
    } else {
        !r.prefix.near_doors()
    }
}

/// Whether two parts' registrations, or two of one part, clash.
fn clash(a: &Registration, b: &Registration) -> bool {
    if a.part == b.part {
        a != b && a.methods.meet(&b.methods) && a.prefix.overlaps(&b.prefix)
    } else {
        a.prefix.touches(&b.prefix)
    }
}

impl Table {
    /// The routes, in the order they are asked.
    pub fn routes(&self) -> &[Registration] {
        &self.routes
    }

    /// Every registration that is not among the routes.
    pub fn dropped(&self) -> &[Dropped] {
        &self.dropped
    }

    /// The route that answers `method` and the raw `path`, with no query:
    /// the first that fits. None for a path that is not plain ([`is_plain`]).
    pub fn find<'a>(&'a self, method: &str, path: &'a str) -> Option<Found<'a>> {
        if !is_plain(path) {
            return None;
        }
        self.routes
            .iter()
            .filter(|route| route.methods.admits(method))
            .find_map(|route| {
                let binds = route.prefix.binds(path)?;
                Some(Found { route, binds })
            })
    }
}

impl fmt::Display for Dropped {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Registration { part, prefix, .. } = &self.registration;
        write!(f, "{part}: {prefix} is left out: ")?;
        match &self.reason {
            Reason::Outside => f.write_str("it is not a place of its own"),
            Reason::Core { prefix } => write!(f, "the core has {prefix}"),
            Reason::Part { part, prefix } => {
                write!(f, "it clashes with {prefix} of {part}, left out too")
            }
        }
    }
}

impl fmt::Display for CoreClash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (a, b) = &*self.0;
        write!(
            f,
            "two core routes answer the same requests: {} of {} and {} of {}",
            a.prefix, a.part, b.prefix, b.part
        )
    }
}

impl std::error::Error for CoreClash {}
