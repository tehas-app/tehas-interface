//! The paths of a registration, and the paths of a request.

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::Part;

/// The longest prefix, in bytes.
pub const PREFIX_MAX: usize = 256;

/// The paths a registration asks for, in one of the three forms the crate's
/// page names. A segment is a word of `A-Z a-z 0-9 . _ ~ -`, not `.` or
/// `..`, or a `{name}` of `a-z 0-9 _` from a letter, each name once.
///
/// Its order is the table's: of two that fit one path, the narrower is first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Prefix(String);

/// Why text is no [`Prefix`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadPrefix(&'static str);

impl Prefix {
    pub fn parse(text: &str) -> Result<Prefix, BadPrefix> {
        if text.len() > PREFIX_MAX {
            return Err(BadPrefix("a prefix is 256 bytes at most"));
        }
        let Some(rest) = text.strip_prefix('/') else {
            return Err(BadPrefix("a prefix begins with /"));
        };
        let inner = rest.strip_suffix('/').unwrap_or(rest);
        let mut names = BTreeSet::new();
        // The root page alone has no segment.
        for segment in inner.split('/').filter(|_| !rest.is_empty()) {
            match hole(segment) {
                Some(name) if !is_hole_name(name) => {
                    return Err(BadPrefix("a {name} is a-z, 0-9 and _ from a letter"));
                }
                Some(name) if !names.insert(name) => {
                    return Err(BadPrefix("a prefix holds each {name} once"));
                }
                None if !is_word(segment) => {
                    return Err(BadPrefix(
                        "a segment is a word of A-Z, a-z, 0-9 and . _ ~ -, or one {name}",
                    ));
                }
                _ => {}
            }
        }
        Ok(Prefix(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether the prefix holds `{name}`.
    pub fn names(&self, name: &str) -> bool {
        self.segments().any(|s| hole(s) == Some(name))
    }

    /// A part's own prefix at its place behind the door.
    pub(crate) fn behind_door(&self, part: &Part) -> Prefix {
        Prefix(format!("/annex/{part}{}", self.0))
    }

    /// Whether the prefix is below `/annex/<part>/`.
    pub(crate) fn at_door_of(&self, part: &Part) -> bool {
        let below = self.0.strip_prefix("/annex/");
        below
            .and_then(|rest| rest.strip_prefix(part.as_str()))
            .is_some_and(|rest| rest.starts_with('/'))
    }

    /// Whether the prefix touches `/annex/`, where the doors are.
    pub(crate) fn near_doors(&self) -> bool {
        self.touches(&Prefix("/annex/".to_owned()))
    }

    /// Its segments. Only the two ends of its text can be empty, and they are
    /// none.
    fn segments(&self) -> impl Iterator<Item = &str> {
        self.0.split('/').filter(|s| !s.is_empty())
    }

    /// Whether it is every path that begins with it.
    fn is_tree(&self) -> bool {
        self.0.len() > 1 && self.0.ends_with('/')
    }

    /// Whether some path fits both.
    pub(crate) fn overlaps(&self, other: &Prefix) -> bool {
        self.meets(other, |a, b| a == b, 1)
    }

    /// [`Prefix::overlaps`], with no heed to the letters' case or to a `/` at
    /// the end: what two owners are held to.
    pub(crate) fn touches(&self, other: &Prefix) -> bool {
        self.meets(other, str::eq_ignore_ascii_case, 0)
    }

    /// Whether the two meet, where `same` compares two words and a tree's
    /// paths are at least `below` segments longer than the tree.
    fn meets(&self, other: &Prefix, same: fn(&str, &str) -> bool, below: usize) -> bool {
        let reach = |p: &Prefix| {
            let len = p.segments().count();
            if p.is_tree() {
                (len + below, usize::MAX)
            } else {
                (len, len)
            }
        };
        let ((a_from, a_to), (b_from, b_to)) = (reach(self), reach(other));
        a_from.max(b_from) <= a_to.min(b_to)
            && self
                .segments()
                .zip(other.segments())
                .all(|(a, b)| hole(a).is_some() || hole(b).is_some() || same(a, b))
    }

    /// Whether the two are the same but for the names in their braces.
    pub(crate) fn same_shape(&self, other: &Prefix) -> bool {
        self.shape() == other.shape()
    }

    /// What orders prefixes: each segment, a word before a `{name}`, and the
    /// end after both, so that the longer is before the one it is in.
    fn shape(&self) -> (Vec<Step<'_>>, bool) {
        let steps = self.segments().map(|s| match hole(s) {
            Some(_) => Step::Hole,
            None => Step::Word(s),
        });
        (steps.chain([Step::End]).collect(), self.is_tree())
    }

    /// What each `{name}` stands for in `path`, if the path fits. The path is
    /// plain ([`is_plain`]).
    pub(crate) fn binds<'a>(&'a self, path: &'a str) -> Option<Vec<(&'a str, &'a str)>> {
        // As the prefix, the root has no segment; a `/` at the end of another
        // path is an empty one.
        let mut asked = path.split('/').skip(1).filter(|_| path != "/");
        let mut binds = Vec::new();
        for segment in self.segments() {
            let got = asked.next()?;
            match hole(segment) {
                // An escape is another spelling of a name, so it names nothing.
                Some(name) if !got.is_empty() && !got.contains('%') => binds.push((name, got)),
                None if segment == got => {}
                _ => return None,
            }
        }
        (asked.next().is_some() == self.is_tree()).then_some(binds)
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Step<'a> {
    Word(&'a str),
    Hole,
    End,
}

impl Ord for Prefix {
    fn cmp(&self, other: &Prefix) -> Ordering {
        (self.shape(), &self.0).cmp(&(other.shape(), &other.0))
    }
}

impl PartialOrd for Prefix {
    fn partial_cmp(&self, other: &Prefix) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// The name in a segment that is `{name}`.
fn hole(segment: &str) -> Option<&str> {
    segment.strip_prefix('{')?.strip_suffix('}')
}

fn is_hole_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn is_word(segment: &str) -> bool {
    !matches!(segment, "" | "." | "..")
        && segment
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._~-".contains(&b))
}

/// Whether a request's raw path is one a table reads: from `/`, with no
/// empty segment but a last one, no `.` or `..`, nothing but printable ASCII
/// and no `\`, `?` or `#`. An escape in it is whole, and hides none of
/// `/ . % \` or a control character. A server in front may clean such a path
/// and take it for another, so no route answers one.
pub fn is_plain(path: &str) -> bool {
    let Some(rest) = path.strip_prefix('/') else {
        return false;
    };
    let inner = rest.strip_suffix('/').unwrap_or(rest);
    rest.is_empty() || inner.split('/').all(is_plain_segment)
}

fn is_plain_segment(segment: &str) -> bool {
    if matches!(segment, "" | "." | "..") {
        return false;
    }
    let mut bytes = segment.bytes();
    let digit = |b: Option<u8>| b.and_then(|b| char::from(b).to_digit(16));
    while let Some(b) = bytes.next() {
        let good = match b {
            b'%' => match (digit(bytes.next()), digit(bytes.next())) {
                (Some(high), Some(low)) => {
                    let hidden = high * 16 + low;
                    hidden >= 0x20
                        && hidden != 0x7f
                        && !['/', '.', '%', '\\'].map(u32::from).contains(&hidden)
                }
                _ => false,
            },
            b'\\' | b'?' | b'#' => false,
            _ => b.is_ascii_graphic(),
        };
        if !good {
            return false;
        }
    }
    true
}

impl TryFrom<String> for Prefix {
    type Error = BadPrefix;
    fn try_from(text: String) -> Result<Prefix, BadPrefix> {
        Prefix::parse(&text)
    }
}

impl From<Prefix> for String {
    fn from(prefix: Prefix) -> String {
        prefix.0
    }
}

impl fmt::Display for Prefix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Display for BadPrefix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for BadPrefix {}
