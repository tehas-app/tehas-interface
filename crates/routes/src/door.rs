//! The door document: what a plant serves at `GET /door` to say which of its
//! routes the people's site forwards to it (the plan's section 10.3).

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::prefix::PREFIX_MAX;
use crate::{Audience, Kind, Method, Methods, Part, Prefix, Registration};

/// The document's version. A reader takes only this one.
pub const DOOR: u64 = 1;

/// The most of a document that is read, in bytes, as of a view list.
pub const BODY_MAX: usize = 64 * 1024;

/// The most routes a document holds.
pub const ROUTES_MAX: usize = 64;

/// The longest prefix a document holds, so that it fits [`PREFIX_MAX`] with
/// the door's own part in front.
const DOOR_PREFIX_MAX: usize = PREFIX_MAX - "/annex/".len() - Part::MAX;

/// A plant's door document. It is closed, and taken whole or refused whole.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Wire")]
pub struct DoorDocument {
    /// [`DOOR`].
    pub door: u64,
    /// The annex whose plant wrote it.
    pub part: Part,
    pub routes: Vec<DoorRoute>,
}

/// One route of a plant.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DoorRoute {
    /// The paths on the plant; on the people's site `/annex/<part>` is in
    /// front of them. Not `/`: a plant names what it opens.
    pub prefix: Prefix,
    /// One at least.
    pub methods: BTreeSet<Method>,
    /// Never [`Audience::Public`]. [`Audience::RepositoryReaders`] needs a
    /// `{factory}` in the prefix.
    #[serde(rename = "for")]
    pub audience: Audience,
    pub stream: bool,
}

/// The document as it arrives, before what serde cannot check.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Wire {
    door: u64,
    part: Part,
    routes: Vec<DoorRoute>,
}

impl TryFrom<Wire> for DoorDocument {
    type Error = String;
    fn try_from(wire: Wire) -> Result<DoorDocument, String> {
        let Wire { door, part, routes } = wire;
        if door != DOOR {
            return Err(Refused::Version(door).to_string());
        }
        if routes.len() > ROUTES_MAX {
            return Err(format!("more than {ROUTES_MAX} routes"));
        }
        for (i, route) in routes.iter().enumerate() {
            let wrong = if route.prefix.as_str() == "/" {
                "names no path of its own"
            } else if route.prefix.as_str().len() > DOOR_PREFIX_MAX {
                "has a prefix that is too long"
            } else if route.methods.is_empty() {
                "names no method"
            } else if route.audience == Audience::Public {
                "is open to anyone"
            } else if route.audience == Audience::RepositoryReaders
                && !route.prefix.names("factory")
            {
                "is for a repository's readers and has no {factory}"
            } else {
                continue;
            };
            return Err(format!("route {i} {wrong}"));
        }
        Ok(DoorDocument { door, part, routes })
    }
}

/// Why a document is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// More than [`BODY_MAX`] bytes.
    TooLarge,
    /// A document of another version.
    Version(u64),
    /// Not a door document. The text is safe to print: one line, no more
    /// than 200 characters, all printable ASCII.
    Malformed(String),
    /// The document names another part than the one that serves it.
    OtherPart(Part),
}

impl DoorDocument {
    /// Read the document the plant of `part` served. The version is compared
    /// first, so a later document says its version, whatever its shape.
    pub fn read(part: &Part, body: &[u8]) -> Result<DoorDocument, Refused> {
        if body.len() > BODY_MAX {
            return Err(Refused::TooLarge);
        }
        let malformed = |e: serde_json::Error| Refused::Malformed(printable(&e.to_string()));
        let value: Value = serde_json::from_slice(body).map_err(malformed)?;
        let version = value.get("door").and_then(Value::as_u64);
        match version {
            Some(DOOR) => {}
            Some(other) => return Err(Refused::Version(other)),
            None => return Err(Refused::Malformed("no door version".to_owned())),
        }
        // Serde would read an array as a route by position.
        let routes = value.get("routes").and_then(Value::as_array);
        if routes.is_some_and(|r| !r.iter().all(Value::is_object)) {
            return Err(Refused::Malformed("a route is not an object".to_owned()));
        }
        // From the bytes again: the value has lost a field given twice, which
        // this refuses.
        let document: DoorDocument = serde_json::from_slice(body).map_err(malformed)?;
        if document.part != *part {
            return Err(Refused::OtherPart(document.part));
        }
        Ok(document)
    }

    /// The document's routes as registrations, each behind the part's door.
    pub fn registrations(&self) -> Vec<Registration> {
        let register = |route: &DoorRoute| Registration {
            prefix: route.prefix.behind_door(&self.part),
            part: self.part.clone(),
            kind: Kind::Door,
            methods: Methods::Only(route.methods.clone()),
            audience: route.audience,
            stream: route.stream,
        };
        self.routes.iter().map(register).collect()
    }
}

/// `text`, which may quote the plant's, safe to print on a line.
fn printable(text: &str) -> String {
    let plain = |c: char| c == ' ' || c.is_ascii_graphic();
    text.chars()
        .take(200)
        .map(|c| if plain(c) { c } else { '?' })
        .collect()
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refused::TooLarge => write!(f, "door: more than {BODY_MAX} bytes"),
            Refused::Version(v) => write!(f, "door {v}, where this reader knows {DOOR}"),
            Refused::Malformed(why) => write!(f, "door: {why}"),
            Refused::OtherPart(part) => write!(f, "door: it names the part {part}"),
        }
    }
}

impl std::error::Error for Refused {}
