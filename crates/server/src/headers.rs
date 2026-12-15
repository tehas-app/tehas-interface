//! Which headers pass the door, each way.

use axum::http::header::{self, HeaderName, HeaderValue};
use axum::http::{HeaderMap, Method};
use ring::rand::{SecureRandom, SystemRandom};

use crate::Refusal;
use crate::key::hex;

pub(crate) const ANNEX: HeaderName = HeaderName::from_static("x-industry-annex");
pub(crate) const PERSON: HeaderName = HeaderName::from_static("x-industry-person");
pub(crate) const DOOR: HeaderName = HeaderName::from_static("x-industry-door");
pub(crate) const APIS: HeaderName = HeaderName::from_static("x-industry-apis");
pub(crate) const PROTO: HeaderName = HeaderName::from_static("x-forwarded-proto");
pub(crate) const HOST: HeaderName = HeaderName::from_static("x-forwarded-host");
pub(crate) const REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");

/// All a plant is sent of what the browser says. The body's length goes too,
/// counted by the client that sends it.
const OF_THE_BROWSER: [HeaderName; 4] = [
    header::ACCEPT,
    header::CONTENT_TYPE,
    header::IF_NONE_MATCH,
    HeaderName::from_static("last-event-id"),
];

/// Headers of one connection, not of the message, as industry lists them.
const HOP: [&str; 9] = [
    "connection",
    "keep-alive",
    "proxy-authenticate",
    "proxy-authorization",
    "proxy-connection",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
];

/// All a person is sent of what the plant says, beside the type, the length
/// of a body that is not sent and `cache-control`, which the door writes.
const OF_THE_PLANT: [HeaderName; 5] = [
    header::CONTENT_LANGUAGE,
    header::ETAG,
    header::LAST_MODIFIED,
    header::RETRY_AFTER,
    header::VARY,
];

/// The type of a stream.
pub(crate) const EVENTS: &str = "text/event-stream";

/// The types that pass, as the door writes them.
const TYPES: [&str; 3] = ["application/json", "application/problem+json", EVENTS];

/// What the browser's headers give a plant's request: the short list, and
/// the request's id, made here when the browser sent no plain one.
pub(crate) fn to_plant(browser: &HeaderMap) -> Option<HeaderMap> {
    let mut out = HeaderMap::new();
    for name in OF_THE_BROWSER.iter().filter(|n| !is_hop(browser, n)) {
        for value in browser.get_all(name) {
            out.append(name.clone(), value.clone());
        }
    }
    let id = match plain_id(browser) {
        Some(id) => id.clone(),
        None => made_id()?,
    };
    out.insert(REQUEST_ID, id);
    Some(out)
}

/// The request's id, when it has one that is short and plain.
fn plain_id(headers: &HeaderMap) -> Option<&HeaderValue> {
    let mut all = headers.get_all(REQUEST_ID).iter();
    let (id, None) = (all.next()?, all.next()) else {
        return None;
    };
    let plain = |b: &u8| b.is_ascii_alphanumeric() || b"._-".contains(b);
    ((1..=64).contains(&id.len()) && id.as_bytes().iter().all(plain)).then_some(id)
}

fn made_id() -> Option<HeaderValue> {
    let mut bytes = [0; 16];
    SystemRandom::new().fill(&mut bytes).ok()?;
    HeaderValue::from_str(&hex(&bytes)).ok()
}

/// What a person is sent with a plant's answer of the type `kind`: the short
/// list, under the site's own headers, `site`, and what the door writes
/// itself on top. `length` is whether it says the plant's length: only of a
/// body that a `GET` would bring and this answer does not.
pub(crate) fn to_person(
    plant: &HeaderMap,
    site: &HeaderMap,
    kind: Option<&'static str>,
    length: bool,
) -> HeaderMap {
    let mut out = of_the_site(site);
    for name in OF_THE_PLANT {
        if out.contains_key(&name) || is_hop(plant, &name) {
            continue;
        }
        for value in plant.get_all(&name) {
            out.append(name.clone(), value.clone());
        }
    }
    if let Some(length) = declared(plant).filter(|_| length) {
        out.insert(header::CONTENT_LENGTH, length.into());
    }
    match kind {
        Some(kind) => out.insert(header::CONTENT_TYPE, HeaderValue::from_static(kind)),
        None => out.remove(header::CONTENT_TYPE),
    };
    // Made for one person, so no cache that others read may keep it.
    let private = if says(plant, header::CACHE_CONTROL, "no-store") {
        "no-store"
    } else {
        "private, no-cache"
    };
    out.insert(header::CACHE_CONTROL, HeaderValue::from_static(private));
    out
}

/// The headers each of the door's answers has: the door's defaults, and the
/// site's own, which win.
pub(crate) fn of_the_site(site: &HeaderMap) -> HeaderMap {
    const LOCKED: &str = "default-src 'none'; frame-ancestors 'none'";
    let mut out = HeaderMap::new();
    let nosniff = HeaderValue::from_static("nosniff");
    out.insert(header::X_CONTENT_TYPE_OPTIONS, nosniff);
    let locked = HeaderValue::from_static(LOCKED);
    out.insert(header::CONTENT_SECURITY_POLICY, locked);
    out.extend(site.clone());
    out
}

/// Whether `name` is of the connection alone, by the list or because the
/// message's `connection` names it.
fn is_hop(headers: &HeaderMap, name: &HeaderName) -> bool {
    HOP.contains(&name.as_str()) || says(headers, header::CONNECTION, name.as_str())
}

/// Whether `name`, a list with commas, holds `word`.
fn says(headers: &HeaderMap, name: HeaderName, word: &str) -> bool {
    let values = headers.get_all(name).into_iter();
    let mut words = values.flat_map(|v| v.as_bytes().split(|b| *b == b','));
    words.any(|w| w.trim_ascii().eq_ignore_ascii_case(word.as_bytes()))
}

/// Whether an answer says once how long it is. One that says it twice, or in
/// two ways, may be two answers to whoever reads it another way.
pub(crate) fn one_length(headers: &HeaderMap) -> bool {
    let said = |name| headers.get_all(name).iter().count();
    said(header::CONTENT_LENGTH) + said(header::TRANSFER_ENCODING) <= 1
}

/// The length a message says it has.
pub(crate) fn declared(headers: &HeaderMap) -> Option<u64> {
    let length = headers.get(header::CONTENT_LENGTH)?;
    length.to_str().ok()?.parse().ok()
}

/// Which of the three types an answer has, as the door writes it, and None
/// when it names none. The plant's own text is never passed on, and is
/// refused unless it is one type in its plain form: a browser also cuts the
/// value at commas and takes the last type it finds. An encoded answer was
/// not asked for, and is refused too.
pub(crate) fn kind(headers: &HeaderMap) -> Result<Option<&'static str>, Refusal> {
    let mut all = headers.get_all(header::CONTENT_TYPE).iter();
    let (first, None) = (all.next(), all.next()) else {
        return Err(Refusal::NotData);
    };
    if headers.contains_key(header::CONTENT_ENCODING) {
        return Err(Refusal::NotData);
    }
    let Some(first) = first else {
        return Ok(None);
    };
    let text = first.to_str().map_err(|_| Refusal::NotData)?;
    let mut parts = text.split(';').map(str::trim);
    let essence = parts.next().unwrap_or_default();
    let known = TYPES.into_iter().find(|t| t.eq_ignore_ascii_case(essence));
    let known = known.filter(|_| parts.all(is_parameter));
    known.map(Some).ok_or(Refusal::NotData)
}

/// Whether `text` is `name=value`, the value bare or in quotes. Neither holds
/// a comma, a quote or a space.
fn is_parameter(text: &str) -> bool {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b);
    let word = |t: &str| !t.is_empty() && t.bytes().all(plain);
    let Some((name, value)) = text.split_once('=') else {
        return false;
    };
    let quoted = value.strip_prefix('"').and_then(|v| v.strip_suffix('"'));
    word(name) && word(quoted.unwrap_or(value))
}

/// Whether a request of `method` may change something.
pub(crate) fn changes(method: &Method) -> bool {
    *method != Method::GET && *method != Method::HEAD
}
