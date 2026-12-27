//! The table, and the one function that makes it. The rule is on the crate's
//! page.

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::prefix::{Shape, is_plain};
use crate::{Audience, DoorRule, Kind, Method, Methods, Part, Prefix, Registration};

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
    /// A door that breaks a rule of the door document.
    NotADoor { rule: DoorRule },
    /// A view's route that follows its repository on more than `GET`.
    FollowsNotGet,
    /// A core route is there.
    Core { prefix: Prefix },
    /// Another registration of a part is there, and it is dropped too. The
    /// part may be the same one.
    Part { part: Part, prefix: Prefix },
}

/// Two core routes with a method in common that may not stand together: they
/// have one shape, or the first is nested in the second, asks more of a
/// person, and can be missed for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreClash(pub Box<(Registration, Registration)>);

/// A mistake among the core's own routes, for which [`build`] makes no table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BadCore {
    /// Two of them may not stand together.
    Clash(CoreClash),
    /// This one follows its repository ([`Audience::FollowsRepository`]) and
    /// is not for `GET` alone, so that a press could come from nobody.
    FollowsNotGet(Box<Registration>),
}

/// The route that answers a request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found<'a> {
    pub route: &'a Registration,
    /// What each `{name}` of the route's prefix stands for, in order, as the
    /// path spells it.
    pub binds: Vec<(&'a str, &'a str)>,
}

/// A registration of the set, its prefix taken apart.
struct Entry<'a> {
    is: &'a Registration,
    shape: Shape<'a>,
}

/// The table of a set of registrations of one site, by the rule on the
/// crate's page. It refuses a set only for a mistake among the core's routes.
pub fn build(set: impl IntoIterator<Item = Registration>) -> Result<Table, BadCore> {
    // In a set the same registration twice is one, and the order is the
    // table's, not the input's.
    let set: BTreeSet<Registration> = set.into_iter().collect();
    let entries = set.iter().map(|is| Entry {
        is,
        shape: is.prefix.shape(),
    });
    let (core, parts): (Vec<_>, Vec<_>) = entries.partition(|e| e.is.kind == Kind::Core);
    if let Some(e) = core.iter().find(|e| follows_not_get(e.is)) {
        return Err(BadCore::FollowsNotGet(Box::new(e.is.clone())));
    }
    for (i, a) in core.iter().enumerate() {
        if let Some(b) = core[i + 1..].iter().find(|b| core_clash(a, b)) {
            let two = Box::new((a.is.clone(), b.is.clone()));
            return Err(BadCore::Clash(CoreClash(two)));
        }
    }

    let mut dropped = Vec::new();
    let mut drop = |e: &Entry, reason| {
        dropped.push(Dropped {
            registration: e.is.clone(),
            reason,
        });
    };
    let mut left = Vec::new();
    for e in parts {
        let there = || core.iter().find(|c| c.shape.touches(&e.shape));
        if let Some(reason) = not_at_home(e.is) {
            drop(&e, reason);
        } else if let Some(c) = there() {
            let prefix = c.is.prefix.clone();
            drop(&e, Reason::Core { prefix });
        } else {
            left.push(e);
        }
    }

    let mut routes: Vec<_> = core.iter().map(|e| e.is.clone()).collect();
    for e in &left {
        if let Some(other) = left.iter().find(|other| clash(e, other)) {
            let (part, prefix) = (other.is.part.clone(), other.is.prefix.clone());
            drop(e, Reason::Part { part, prefix });
        } else {
            routes.push(e.is.clone());
        }
    }
    routes.sort();
    dropped.sort_by(|a, b| a.registration.cmp(&b.registration));
    Ok(Table { routes, dropped })
}

/// Whether the core may not hold both of two routes, `a` the first in order.
fn core_clash(a: &Entry, b: &Entry) -> bool {
    let missed = || {
        a.is.audience.asks_more_than(b.is.audience)
            && a.shape.can_miss_into(&b.shape)
            && a.shape.overlaps(&b.shape)
    };
    a.is.methods.meet(&b.is.methods) && (a.shape == b.shape || missed())
}

/// Whether a route follows its repository, which may be open to anyone, and
/// is not for `GET` alone.
fn follows_not_get(r: &Registration) -> bool {
    let get = Methods::from_iter([Method::Get]);
    r.audience == Audience::FollowsRepository && r.methods != get
}

/// Why a part's registration is not where, or what, its kind may be.
fn not_at_home(r: &Registration) -> Option<Reason> {
    if r.kind != Kind::Door {
        return if r.prefix.near_doors() {
            Some(Reason::Outside)
        } else {
            follows_not_get(r).then_some(Reason::FollowsNotGet)
        };
    }
    if !r.prefix.at_door_of(&r.part) {
        return Some(Reason::Outside);
    }
    DoorRule::broken_by(r).map(|rule| Reason::NotADoor { rule })
}

/// Whether two parts' registrations, or two of one part, clash.
fn clash(a: &Entry, b: &Entry) -> bool {
    if a.is.part == b.is.part {
        !std::ptr::eq(a.is, b.is) && a.is.methods.meet(&b.is.methods) && a.shape.overlaps(&b.shape)
    } else {
        // At home, a door touches nothing of another part's.
        a.is.kind != Kind::Door && b.is.kind != Kind::Door && a.shape.touches(&b.shape)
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
            Reason::NotADoor { rule } => write!(f, "it {rule}"),
            Reason::FollowsNotGet => f.write_str(FOLLOWS_NOT_GET),
            Reason::Core { prefix } => write!(f, "the core has {prefix}"),
            Reason::Part { part, prefix } => {
                write!(f, "it clashes with {prefix} of {part}, left out too")
            }
        }
    }
}

/// What both refusals of such a route say.
const FOLLOWS_NOT_GET: &str = "it follows its repository, and is not for GET alone";

impl fmt::Display for BadCore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BadCore::Clash(clash) => clash.fmt(f),
            BadCore::FollowsNotGet(r) => {
                write!(
                    f,
                    "{} of {} is refused: {FOLLOWS_NOT_GET}",
                    r.prefix, r.part
                )
            }
        }
    }
}

impl std::error::Error for BadCore {}

impl fmt::Display for CoreClash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (a, b) = &*self.0;
        let why = if a.prefix.shape() == b.prefix.shape() {
            "answer the same requests"
        } else {
            "are nested, and the wider lets in more people"
        };
        write!(
            f,
            "two core routes {why}: {} of {} and {} of {}",
            a.prefix, a.part, b.prefix, b.part
        )
    }
}

impl std::error::Error for CoreClash {}
