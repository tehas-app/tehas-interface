//! Which headers pass the door, each way.

use axum::http::header::{self, HeaderName, HeaderValue};
use axum::http::{HeaderMap, Method};
use ring::rand::{SecureRandom, SystemRandom};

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

/// Headers a browser holds to the whole site, or obeys past the answer they
/// are on. On this site they are the site's to send, never a plant's.
const OF_THE_SITE: [&str; 16] = [
    "alt-svc",
    "clear-site-data",
    "content-security-policy",
    "content-security-policy-report-only",
    "nel",
    "origin-agent-cluster",
    "permissions-policy",
    "referrer-policy",
    "refresh",
    "report-to",
    "reporting-endpoints",
    "service-worker-allowed",
    "set-cookie2",
    "strict-transport-security",
    "www-authenticate",
    "x-frame-options",
];

/// Families of the same, and the names the door and the plant speak by.
const OF_THE_SITE_HEADS: [&str; 3] = ["access-control-", "cross-origin-", "x-industry-"];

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

/// What a person is sent of a plant's headers, with the site's own, `site`,
/// on top. `bodiless` is an answer that says a length it does not send.
pub(crate) fn to_person(plant: &HeaderMap, site: &HeaderMap, bodiless: bool) -> HeaderMap {
    let mut out = HeaderMap::new();
    for (name, value) in plant {
        let word = name.as_str();
        let site_wide = OF_THE_SITE.contains(&word)
            || OF_THE_SITE_HEADS.iter().any(|head| word.starts_with(head));
        let recounted = *name == header::CONTENT_LENGTH && !bodiless;
        if *name == header::SET_COOKIE || site_wide || recounted || is_hop(plant, name) {
            continue;
        }
        out.append(name.clone(), value.clone());
    }
    let private = if says(plant, header::CACHE_CONTROL, "no-store") {
        "no-store"
    } else {
        "private, no-cache"
    };
    out.insert(header::CACHE_CONTROL, HeaderValue::from_static(private));
    crown(&mut out, site);
    out
}

/// The headers each of the door's answers has, then the site's own, which
/// win.
pub(crate) fn crown(headers: &mut HeaderMap, site: &HeaderMap) {
    const LOCKED: &str = "default-src 'none'; frame-ancestors 'none'";
    let nosniff = HeaderValue::from_static("nosniff");
    headers.insert(header::X_CONTENT_TYPE_OPTIONS, nosniff);
    let locked = HeaderValue::from_static(LOCKED);
    headers.insert(header::CONTENT_SECURITY_POLICY, locked);
    for name in site.keys() {
        headers.remove(name);
        for value in site.get_all(name) {
            headers.append(name.clone(), value.clone());
        }
    }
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

/// What an answer's type lets it be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Data,
    Events,
    /// No type at all, which only an answer with no body may have.
    Unsaid,
    Other,
}

pub(crate) fn kind(headers: &HeaderMap) -> Kind {
    let mut all = headers.get_all(header::CONTENT_TYPE).iter();
    let (first, None) = (all.next(), all.next()) else {
        return Kind::Other;
    };
    let Some(first) = first else {
        return Kind::Unsaid;
    };
    let essence = first.as_bytes().split(|b| *b == b';').next();
    let essence = essence.unwrap_or_default().trim_ascii();
    let is = |kind: &str| essence.eq_ignore_ascii_case(kind.as_bytes());
    if is("application/json") || is("application/problem+json") {
        Kind::Data
    } else if is("text/event-stream") && !headers.contains_key(header::CONTENT_ENCODING) {
        Kind::Events
    } else {
        Kind::Other
    }
}

/// Whether a request of `method` may change something.
pub(crate) fn changes(method: &Method) -> bool {
    *method != Method::GET && *method != Method::HEAD
}
