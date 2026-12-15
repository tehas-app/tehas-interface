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

    /// All that is behind a part's door.
    pub(crate) fn whole_door(part: &Part) -> Prefix {
        Prefix(format!("/annex/{part}/"))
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
        let first = self.segments().next();
        first.is_some_and(|s| hole(s).is_some() || s.eq_ignore_ascii_case("annex"))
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

    /// The prefix taken apart.
    pub(crate) fn shape(&self) -> Shape<'_> {
        Shape {
            steps: self.segments().map(Step::of).collect(),
            tree: self.is_tree(),
        }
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

/// A prefix taken apart once, for the many it is compared with.
#[derive(PartialEq, Eq)]
pub(crate) struct Shape<'a> {
    steps: Vec<Step<'a>>,
    tree: bool,
}

/// One segment, or the end of them, in the table's order: a word is before a
/// `{name}`, and the end after both, so that the longer is before the one it
/// is in.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Step<'a> {
    Word(&'a str),
    Hole,
    End,
}

impl<'a> Step<'a> {
    fn of(segment: &'a str) -> Step<'a> {
        match hole(segment) {
            Some(_) => Step::Hole,
            None => Step::Word(segment),
        }
    }
}

impl Shape<'_> {
    /// Whether some path fits both.
    pub(crate) fn overlaps(&self, other: &Shape) -> bool {
        self.meets(other, |a, b| a == b, 1)
    }

    /// [`Shape::overlaps`], with no heed to the letters' case or to a `/` at
    /// the end: what two owners are held to.
    pub(crate) fn touches(&self, other: &Shape) -> bool {
        self.meets(other, str::eq_ignore_ascii_case, 0)
    }

    /// Whether the two meet, where `same` compares two words and a tree's
    /// paths are at least `below` segments longer than the tree.
    fn meets(&self, other: &Shape, same: fn(&str, &str) -> bool, below: usize) -> bool {
        let reach = |s: &Shape| {
            let len = s.steps.len();
            if s.tree {
                (len + below, usize::MAX)
            } else {
                (len, len)
            }
        };
        let ((a_from, a_to), (b_from, b_to)) = (reach(self), reach(other));
        a_from.max(b_from) <= a_to.min(b_to)
            && self.steps.iter().zip(&other.steps).all(|pair| match pair {
                (Step::Word(a), Step::Word(b)) => same(a, b),
                _ => true,
            })
    }

    /// Whether a `{name}` of this one stands where the other, which overlaps
    /// it, takes anything: a segment the name does not take then goes there.
    pub(crate) fn can_miss_into(&self, wider: &Shape) -> bool {
        let below = self.steps.get(wider.steps.len()..);
        wider.tree && below.is_some_and(|steps| steps.contains(&Step::Hole))
    }
}

impl Ord for Prefix {
    fn cmp(&self, other: &Prefix) -> Ordering {
        let mine = self.segments().map(Step::of).chain([Step::End]);
        mine.cmp(other.segments().map(Step::of).chain([Step::End]))
            .then_with(|| self.is_tree().cmp(&other.is_tree()))
            .then_with(|| self.0.cmp(&other.0))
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
/// and no `\`, `?` or `#`. Its escapes are whole and spell UTF-8, and hide
/// none of `/ . % \` or a control character. No segment is nothing but dots
/// before a `;`, plain or escaped: some servers cut the `;` off, and are left
/// with the dots, or with nothing. A server in front or behind may read such a
/// path as another, so no route answers one.
pub fn is_plain(path: &str) -> bool {
    let Some(rest) = path.strip_prefix('/') else {
        return false;
    };
    let inner = rest.strip_suffix('/').unwrap_or(rest);
    rest.is_empty() || inner.split('/').all(is_plain_segment)
}

fn is_plain_segment(segment: &str) -> bool {
    let mut decoded = Vec::with_capacity(segment.len());
    let mut bytes = segment.bytes();
    let digit = |b: Option<u8>| b.and_then(|b| char::from(b).to_digit(16));
    while let Some(b) = bytes.next() {
        let is = match b {
            b'%' => match (digit(bytes.next()), digit(bytes.next())) {
                (Some(high), Some(low)) => (high * 16 + low) as u8,
                _ => return false,
            },
            b if b.is_ascii_graphic() => b,
            _ => return false,
        };
        let hidden = b == b'%' && b"/.%".contains(&is);
        if hidden || is == b'\\' || (b != b'%' && b"?#".contains(&is)) {
            return false;
        }
        decoded.push(is);
    }
    let Ok(text) = String::from_utf8(decoded) else {
        return false;
    };
    let dots = |s: &str| s.bytes().all(|b| b == b'.');
    !matches!(text.as_str(), "" | "." | "..")
        && !text.chars().any(char::is_control)
        && !text.split_once(';').is_some_and(|(name, _)| dots(name))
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
