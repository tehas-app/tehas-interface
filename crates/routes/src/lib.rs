//! tehas-interface-routes: the route registrations and the one ordered route
//! table made of them (the plan's section 10, R1). Pure: no server, no I/O,
//! no clock.
//!
//! **Unstable.** Every item is behind the cargo feature `unstable-routes`,
//! off by default, and may change in any release until the industry feature
//! that uses it ships (the plan's M5).
//!
//! # Registrations
//!
//! The core registers its own pages, and a part its door ([`DoorDocument`])
//! or its view files. A table is for **one site**: `/` is one page on the
//! landing site and another on the chat's, and each annex has a view site of
//! its own, so whoever serves a site builds that site's table.
//!
//! A [`Prefix`] is one of three things:
//!
//! - `/` is the root page, and nothing under it;
//! - one that ends in `/`, as `/f/{factory}/`, is every path that begins so,
//!   itself included;
//! - any other, as `/factory/{name}`, is that path alone, with no `/` after.
//!
//! `{name}` stands for one whole segment that is not empty and holds no `%`:
//! an escape is another spelling of a name, so it names nothing. A prefix that is
//! not plain (`..`, `//`, a `%`, a control character) does not parse, so no
//! registration holds one.
//!
//! # The clash rule
//!
//! [`build`] asks these in order, and the order of its input changes nothing.
//! The same registration given twice is one registration.
//!
//! 1. **A part stays at home.** A door is under `/annex/<its part>/` and keeps
//!    the door document's rules ([`DoorRule`]), and a view is nowhere under
//!    `/annex/`. Any other is dropped.
//! 2. **The core wins.** A part's registration that touches a core route is
//!    dropped, and the core route stays whole.
//! 3. **Two parts that touch are both dropped.**
//! 4. **One part's own overlap drops both** when some request, method and
//!    path, would fit both: nothing says which of the two audiences holds.
//!
//! Rules 3 and 4 are judged together, on the one set that rules 1 and 2 left.
//! So a registration those two dropped takes nobody with it, but one that
//! falls to rule 3 or 4 still counts against the others: of `/x/` and `/x/a`
//! of one part and `/x/b/` of another, all three are dropped.
//!
//! Between owners, two prefixes **touch** when some path fits both, whatever
//! the methods: a path has one owner, and a `POST` beside the core's `GET`
//! is refused. So one that contains another touches it, whichever is the
//! wider, and a `{name}` touches every word in its place. The letters' case
//! and a `/` at the end make no difference here: `/a`, `/A` and `/a/` touch.
//!
//! **The core's own routes may nest**, as industry's do (`/auth/take` in
//! `/auth/`). The narrower is first in the table and answers; a method it
//! does not name goes to the wider. Narrower is read from the left: a word
//! before a `{name}`, and either before the end. Two core routes of one shape
//! with a method in common have no such order, and no core route may be lost,
//! so [`build`] refuses the whole set: that is a mistake in our own code, and
//! no part can cause it.
//!
//! A nested route can be missed for its wider one: under `/files/`, the route
//! `/files/{name}` does not answer `/files/a%20b`, and the wider does. That
//! must not let in more people, so [`build`] refuses the set too where the
//! nested route asks more of a person than the wider, they share a method,
//! and a `{name}` of the nested stands where the wider takes anything.
//!
//! So at most one route of a table fits a request, but where core routes
//! nest, and there the first. [`Table::find`] answers by exactly that.

#![cfg(feature = "unstable-routes")]

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};

mod door;
mod prefix;
mod table;

pub use door::{BODY_MAX, DOOR, DoorDocument, DoorRoute, DoorRule, ROUTES_MAX, Refused};
pub use prefix::{BadPrefix, PREFIX_MAX, Prefix, is_plain};
pub use table::{BadCore, CoreClash, Dropped, Found, Reason, Table, build};

/// One route as its owner registers it. The order of the fields is the order
/// of the table: by prefix first.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Registration {
    /// The paths on the site, from its root: a door's begins
    /// `/annex/<part>/`.
    pub prefix: Prefix,
    /// Who registers it.
    pub part: Part,
    /// What it is. Whoever builds the set says this, never the part: what a
    /// plant serves reads only as [`Kind::Door`].
    pub kind: Kind,
    pub methods: Methods,
    pub audience: Audience,
    /// Whether the answer is a stream, passed on with no time limit.
    pub stream: bool,
}

/// What a registration is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// The Interface's or industry's own route.
    Core,
    /// A plant's route behind the forwarding door.
    Door,
    /// The files of an annex's view.
    AnnexView,
}

/// Who may ask a route: the view list's words, `public`, and
/// `follows-repository`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", try_from = "String")]
pub enum Audience {
    /// Anyone, signed in or not. A door document may not say it.
    Public,
    /// Everyone signed in.
    SignedIn,
    /// Those who may read the repository of the path's `{factory}`.
    RepositoryReaders,
    /// Whoever the repository of the path's factory lets read: anyone, signed
    /// in or not, while it is public, and its readers alone while it is
    /// private or while nobody can say which it is. For `GET` alone, since
    /// whoever presses is a person: [`build`] takes it for no other method.
    /// A door document may not say it.
    FollowsRepository,
    /// The instance's admins.
    Admins,
}

impl Audience {
    /// Whether some person `other` lets in is not let in here. An admin may
    /// be no reader of a repository, and a reader no admin.
    fn asks_more_than(self, other: Audience) -> bool {
        match self {
            Audience::Public => false,
            Audience::SignedIn => {
                matches!(other, Audience::Public | Audience::FollowsRepository)
            }
            // A public repository lets every reader in, and more.
            Audience::FollowsRepository => !matches!(
                other,
                Audience::FollowsRepository | Audience::RepositoryReaders
            ),
            Audience::RepositoryReaders | Audience::Admins => other != self,
        }
    }
}

/// From a word alone: serde would read an enum from a map as well.
impl TryFrom<String> for Audience {
    type Error = &'static str;
    fn try_from(word: String) -> Result<Audience, &'static str> {
        match word.as_str() {
            "public" => Ok(Audience::Public),
            "signed-in" => Ok(Audience::SignedIn),
            "repository-readers" => Ok(Audience::RepositoryReaders),
            "follows-repository" => Ok(Audience::FollowsRepository),
            "admins" => Ok(Audience::Admins),
            _ => Err("not an audience"),
        }
    }
}

/// A method a registration can name, written as HTTP does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE", try_from = "String")]
pub enum Method {
    Get,
    Head,
    Post,
    Put,
    Patch,
    Delete,
}

impl Method {
    const ALL: [Method; 6] = [
        Method::Get,
        Method::Head,
        Method::Post,
        Method::Put,
        Method::Patch,
        Method::Delete,
    ];

    /// The method as a request spells it.
    pub fn name(self) -> &'static str {
        match self {
            Method::Get => "GET",
            Method::Head => "HEAD",
            Method::Post => "POST",
            Method::Put => "PUT",
            Method::Patch => "PATCH",
            Method::Delete => "DELETE",
        }
    }
}

/// From a word alone, as [`Audience`].
impl TryFrom<String> for Method {
    type Error = &'static str;
    fn try_from(word: String) -> Result<Method, &'static str> {
        let named = Method::ALL.into_iter().find(|m| m.name() == word);
        named.ok_or("not a method a route can name")
    }
}

/// The methods a route answers. `GET` does not bring `HEAD` with it: a route
/// that answers both names both.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Methods {
    /// Every method, one with no [`Method`] too.
    Any,
    /// These alone. With none the route answers nothing and still holds its
    /// paths.
    Only(BTreeSet<Method>),
}

impl Methods {
    /// Whether a request's `method` is among them, in its exact spelling.
    pub fn admits(&self, method: &str) -> bool {
        match self {
            Methods::Any => true,
            Methods::Only(these) => these.iter().any(|m| m.name() == method),
        }
    }

    /// Whether some method is in both.
    fn meet(&self, other: &Methods) -> bool {
        match (self, other) {
            (Methods::Any, Methods::Any) => true,
            (Methods::Any, Methods::Only(m)) | (Methods::Only(m), Methods::Any) => !m.is_empty(),
            (Methods::Only(a), Methods::Only(b)) => !a.is_disjoint(b),
        }
    }
}

impl FromIterator<Method> for Methods {
    fn from_iter<I: IntoIterator<Item = Method>>(these: I) -> Methods {
        Methods::Only(these.into_iter().collect())
    }
}

/// The name of a part: an annex's, or the core's own. It can be a DNS label,
/// as an annex's view site is named for it: lower case letters, digits and
/// `-` inside, 63 at most.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Part(String);

/// Text that is no part's name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadPart;

impl Part {
    /// The longest name, in bytes.
    const MAX: usize = 63;

    /// `name` as a part's name.
    pub fn parse(name: &str) -> Result<Part, BadPart> {
        let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
        let good = (1..=Part::MAX).contains(&name.len())
            && name.bytes().all(plain)
            && !name.starts_with('-')
            && !name.ends_with('-');
        good.then(|| Part(name.to_owned())).ok_or(BadPart)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Part {
    type Error = BadPart;
    fn try_from(name: String) -> Result<Part, BadPart> {
        Part::parse(&name)
    }
}

impl From<Part> for String {
    fn from(part: Part) -> String {
        part.0
    }
}

impl fmt::Display for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Display for BadPart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a part's name is 1 to 63 of a-z, 0-9 and -, with no - at either end")
    }
}

impl std::error::Error for BadPart {}
