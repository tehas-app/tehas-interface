//! Endpoint 33, the relay: one call of a framed annex view, for the person
//! signed in (the design's 3.5). Industry holds the annex's key and the
//! person's session there, and sends the call on.
//!
//! What industry answers is one of two, and never to be mistaken for the other:
//!
//! - the annex's answer, a 200 that names the annex's own status in
//!   [`ANNEX_STATUS`], with its content type and its body, or its event stream;
//! - industry's own word in [`RELAY_HEADER`], or its problem `signed-out`. No
//!   answer of an annex can be read as one of these: an annex that says
//!   `signed-out` signs nobody out.
//!
//! A call goes out once, on a connection of its own: a write that was sent twice
//! would be done twice. An error is in words of this file alone and names no
//! path.

use std::fmt;
use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt, Full, LengthLimitError, Limited};
use hyper::body::Incoming;
use hyper::header::{ACCEPT, CONTENT_TYPE, HeaderMap, HeaderValue};
use hyper::{Method, Request, Response, StatusCode};
use tokio::time::{Instant, timeout_at};

use crate::call::{self, Call};
use crate::client::{Inside, X_REQUEST_ID, carried, is_name, person};
use crate::error::is_signed_out;
use crate::public::PublicBody;

/// The word of the relay's own on an answer. On a call of a page it says `call`.
pub const RELAY_HEADER: &str = "x-industry-relay";
/// The version a view is framed from, as its site serves it.
pub const FRAMED_HEADER: &str = "x-industry-framed";
/// The factory a view was opened for. A page says it on a call under `/relay/`
/// and nowhere else.
pub const FACTORY_HEADER: &str = "x-industry-factory";
/// The annex's own status, on an answer that is the annex's.
const ANNEX_STATUS: &str = "x-industry-annex-status";

/// The most bytes of a call's body.
pub const RELAY_CALL_MAX: usize = 16 << 20;
/// The most bytes of an annex's whole answer. A stream has no such limit.
const RELAY_ANSWER_MAX: usize = 1 << 20;
/// How long an annex has for its whole answer, or for the head of a stream.
pub const RELAY_LIMIT: Duration = Duration::from_secs(45);

const NAME: &str = "33 relay";
/// How much of a refusal is read to know `signed-out`.
const REFUSAL_MAX: usize = 16 << 10;

/// One call of a framed view. The path and the query go on as the view wrote
/// them; industry puts the path under the annex's API root, `/api/`.
pub struct Relay<'a> {
    pub annex: &'a str,
    pub path: &'a str,
    pub query: Option<&'a str>,
    /// The factory the view was opened for, when it was opened for one.
    pub factory: Option<&'a str>,
    /// The version the view is framed from, when the page names it.
    pub framed: Option<&'a str>,
    pub ask: Ask,
}

/// What a view asks for.
pub enum Ask {
    /// A `GET` for a whole answer.
    Read,
    /// A `GET` for an event stream.
    Stream,
    /// A write by its method, with its JSON when it has any.
    Write { method: Method, body: Option<Bytes> },
}

/// What came of a call.
#[derive(Debug)]
pub enum Relayed {
    /// The annex's whole answer: its status, its content type as it wrote it,
    /// and its body.
    Answer {
        status: StatusCode,
        kind: Option<HeaderValue>,
        body: Bytes,
    },
    /// The annex's event stream, as it comes.
    Stream(PublicBody),
    /// Industry's own word and the status it said it with.
    Said(Word, StatusCode),
}

/// The words a view's call can end with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Word {
    Refused,
    Down,
    Reload,
    Failed,
}

impl Word {
    pub fn as_str(self) -> &'static str {
        match self {
            Word::Refused => "refused",
            Word::Down => "down",
            Word::Reload => "reload",
            Word::Failed => "failed",
        }
    }

    fn read(value: &HeaderValue) -> Option<Word> {
        let words = [Word::Refused, Word::Down, Word::Reload, Word::Failed];
        words.into_iter().find(|w| value == w.as_str())
    }
}

/// Why a call has no answer to pass on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum RelayError {
    /// It was not sent: it holds what no call can carry, or names no person.
    NotSent,
    /// `ui.sock` took no connection, so nothing was sent.
    NotReached,
    /// The provider no longer takes the person's credential.
    SignedOut,
    /// [`RELAY_LIMIT`] passed. Whether a write was done is not known.
    TimedOut,
    /// Industry took the call and gave no answer that reads. Whether a write
    /// was done is not known.
    Lost,
    /// The annex's answer is over [`RELAY_ANSWER_MAX`].
    TooLarge,
    /// The annex answered a status that ends no call.
    Status,
}

impl fmt::Display for RelayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let why = match self {
            RelayError::NotSent => "not sent: it is none a request can carry",
            RelayError::NotReached => "ui.sock took no connection",
            RelayError::SignedOut => "the provider no longer takes this credential",
            RelayError::TimedOut => "the time limit passed",
            RelayError::Lost => "industry gave no answer that reads",
            RelayError::TooLarge => "the annex's answer is too long",
            RelayError::Status => "the annex's status ends no call",
        };
        write!(f, "{NAME}: {why}")
    }
}

impl std::error::Error for RelayError {}

impl Inside {
    /// Endpoint 33, `ANY relay/{annex}/{path}`: `relay` for the person of
    /// `call`.
    pub async fn relay(&self, relay: Relay<'_>, call: &Call) -> Result<Relayed, RelayError> {
        let stream = matches!(relay.ask, Ask::Stream);
        let request = request(relay, call).ok_or(RelayError::NotSent)?;
        let by = Instant::now() + RELAY_LIMIT;
        let answer = timeout_at(by, self.once.request(request)).await;
        let answer = answer.map_err(|_| RelayError::TimedOut)?.map_err(|e| {
            if e.is_connect() {
                RelayError::NotReached
            } else {
                RelayError::Lost
            }
        })?;
        let whole = read(answer, stream);
        timeout_at(by, whole)
            .await
            .map_err(|_| RelayError::TimedOut)?
    }
}

/// The request of `relay`, or None when it is none to send.
fn request(relay: Relay<'_>, call: &Call) -> Option<Request<Full<Bytes>>> {
    let who = call.person.as_ref()?;
    if !is_name(relay.annex) || relay.path.contains(['?', '#']) {
        return None;
    }
    let (annex, path) = (relay.annex, relay.path);
    let query = relay.query.map(|q| format!("?{q}")).unwrap_or_default();
    let uri = format!("http://ui.sock/v1/relay/{annex}/{path}{query}");
    let accept = match relay.ask {
        Ask::Stream => "text/event-stream",
        _ => "application/json",
    };
    let (method, body) = match relay.ask {
        Ask::Read | Ask::Stream => (Method::GET, None),
        Ask::Write { method, body } => (method, body),
    };
    let mut request = Request::builder()
        .method(method)
        .uri(uri)
        .header(X_REQUEST_ID, call::request_id(call))
        .header(ACCEPT, accept);
    if body.is_some() {
        request = request.header(CONTENT_TYPE, "application/json");
    }
    let named = [
        (FACTORY_HEADER, relay.factory),
        (FRAMED_HEADER, relay.framed),
    ];
    for (name, value) in named {
        if let Some(value) = value {
            request = request.header(name, value);
        }
    }
    let mut request = request.body(Full::new(body.unwrap_or_default())).ok()?;
    let who = carried(NAME, [person(who)]).ok()?;
    request.headers_mut().extend(who);
    Some(request)
}

/// What industry's answer says, read whole but for a stream that was asked for.
async fn read(answer: Response<Incoming>, stream: bool) -> Result<Relayed, RelayError> {
    let (head, body) = answer.into_parts();
    let kind = head.headers.get(CONTENT_TYPE).cloned();
    let word = one(&head.headers, RELAY_HEADER)?;
    let annexs = one(&head.headers, ANNEX_STATUS)?;
    match (word, annexs) {
        (Some(word), None) => {
            let word = Word::read(word).ok_or(RelayError::Lost)?;
            Ok(Relayed::Said(word, head.status))
        }
        (None, Some(status)) if head.status == StatusCode::OK => {
            let status = status_of(status).ok_or(RelayError::Status)?;
            let events = kind.as_ref().and_then(|k| k.to_str().ok());
            let events = events.is_some_and(|k| k.starts_with("text/event-stream"));
            if stream && status == StatusCode::OK && events {
                return Ok(Relayed::Stream(PublicBody::new(body)));
            }
            let body = whole(body, RELAY_ANSWER_MAX).await?;
            Ok(Relayed::Answer { status, kind, body })
        }
        (None, None) if head.status == StatusCode::UNAUTHORIZED => {
            let body = whole(body, REFUSAL_MAX).await;
            let body = body.map_err(|_| RelayError::Lost)?;
            if is_signed_out(head.status, kind.as_ref(), &body) {
                return Err(RelayError::SignedOut);
            }
            Err(RelayError::Lost)
        }
        _ => Err(RelayError::Lost),
    }
}

/// The one value of `name`, or None. Two are no answer of industry's.
fn one<'h>(headers: &'h HeaderMap, name: &str) -> Result<Option<&'h HeaderValue>, RelayError> {
    let mut all = headers.get_all(name).iter();
    match (all.next(), all.next()) {
        (value, None) => Ok(value),
        _ => Err(RelayError::Lost),
    }
}

/// A status that ends a call: three digits, from 200 to 599. A 1xx is none, as
/// an answer comes after it.
fn status_of(value: &HeaderValue) -> Option<StatusCode> {
    let status = StatusCode::from_bytes(value.as_bytes()).ok()?;
    (200..600).contains(&status.as_u16()).then_some(status)
}

async fn whole(body: Incoming, max: usize) -> Result<Bytes, RelayError> {
    match Limited::new(body, max).collect().await {
        Ok(body) => Ok(body.to_bytes()),
        Err(e) if e.is::<LengthLimitError>() => Err(RelayError::TooLarge),
        Err(_) => Err(RelayError::Lost),
    }
}
