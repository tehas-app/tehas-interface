//! The relay of a framed annex view (tehas-app/tehas-interface#141):
//! `/relay/<annex>/<path>` on the landing site. A view makes no call of its
//! own. The page around its frame makes it here, with the person's cookie and
//! `x-industry-relay: call` (`shell-relay.wire.js` of the pages crate). The
//! program checks the call and hands it to industry, call 33, which holds the
//! annex's key and the person's session there.
//!
//! The checks, in their order, with the word and the status of each refusal, are
//! in the design's 3.5. What the program says itself it says in
//! `x-industry-relay`, as the word the view's call ends with: `refused`, `down`,
//! `reload` or `failed`. Every other answer is the annex's: its status, its body
//! and one of three content types, or its event stream. No other header of an
//! annex goes on.
//!
//! A page names the factory its view was opened for, and the call is refused
//! where `/v/<annex>/<view>?factory=` would not open. The factory is what the
//! page says, and the program does not hold the path to it: what a path, a query
//! or a body names is the annex's to check. The view and the session are asked for once
//! more before a call with a body goes on. An open stream is watched as the live
//! streams are ([`watched`]).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use axum::body::{Body, HttpBody};
use axum::extract::Request;
use axum::http::header::{
    ACCEPT, CACHE_CONTROL, CONTENT_LENGTH, CONTENT_SECURITY_POLICY, CONTENT_TYPE, HeaderMap,
    HeaderValue, ORIGIN, X_CONTENT_TYPE_OPTIONS,
};
use axum::http::{Method, StatusCode};
use axum::response::Response;
use bytes::Bytes;
use tokio::sync::mpsc;
use tokio::time::Instant;

use tehas_interface_auth::places::{Full, Place, Who};
use tehas_interface_auth::{Reads, Session, Site as People, same_origin};
use tehas_interface_inside::{
    Ask, FACTORY_HEADER, FRAMED_HEADER, PRESS_BODY_MAX, PublicBody, RELAY_CALL_MAX, RELAY_HEADER,
    Relay, RelayError, Relayed, Word,
};

use tehas_interface_inside::Error as InsideError;

use crate::arriving::{self, Unread, closing};
use crate::door::StreamPlace;
use crate::leaving::{self, Until};
use crate::looks::{self, Asker};
use crate::reader::{self, NoIs};
use crate::serve::State;
use crate::sessions::{self, call_for};
use crate::web::{self, Sse, watched};

/// The header a write names its method in: the page sends every write as a
/// `POST`.
const METHOD_HEADER: &str = "x-industry-method";
/// What the page's relay says in [`RELAY_HEADER`] on every call.
const CALL: &str = "call";
/// The relay's own headers, each of which a call names at most once.
const ONCE: [&str; 4] = [RELAY_HEADER, METHOD_HEADER, FRAMED_HEADER, FACTORY_HEADER];
/// The writes a page may name.
const WRITES: [&str; 4] = ["POST", "PUT", "PATCH", "DELETE"];
/// The longest path with its query.
const PATH_MAX: usize = 2048;
/// Nothing in an answer loads, runs or is drawn as a page of the landing site.
const ANSWER_POLICY: &str = "default-src 'none'; sandbox";

const NOTHING_HERE: &str = "There is nothing here by that name.";
const SIGN_IN: &str = "sign in first";
/// The page's own sentence for a write that was refused.
const REFUSED: &str = "The press was refused, so nothing was posted.";
const NO_PATH: &str = "not a path the relay sends";

/// Whether `path` is under the relay.
pub(crate) fn is_route(path: &str) -> bool {
    path.starts_with("/relay/")
}

/// The relay's own answer: its word for the view, and a problem of `status`
/// that says `why`.
pub(crate) fn said(word: Word, status: StatusCode, why: &str) -> Response {
    let kind = match status.as_u16() {
        401 => "sign-in",
        403 => "forbidden",
        404 => "not-found",
        409 => "conflict",
        429 => "too-many",
        413 => "too-large",
        502 => "bad-gateway",
        503 => "unavailable",
        504 => "internal",
        _ => "bad-request",
    };
    let mut answer = web::refused(status, kind, why);
    let word = HeaderValue::from_static(word.as_str());
    answer.headers_mut().insert(RELAY_HEADER, word);
    private(answer)
}

fn refused(status: StatusCode, why: &str) -> Response {
    said(Word::Refused, status, why)
}

/// The refusal of a path that is not a plain one.
pub(crate) fn refused_path() -> Response {
    refused(StatusCode::BAD_REQUEST, "the path is not a plain one")
}

/// `answer` as no cache keeps, no browser reads as another type, and none runs
/// as a page.
fn private(mut answer: Response) -> Response {
    let headers = answer.headers_mut();
    for (name, value) in [
        (CACHE_CONTROL, "no-store"),
        (X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (CONTENT_SECURITY_POLICY, ANSWER_POLICY),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    answer
}

/// Whether a call is the page's own on the site `landing`. A page of another
/// site cannot send [`RELAY_HEADER`] without a preflight, which nobody grants. A
/// browser on plain http sends neither `Sec-Fetch-Site` nor `Origin` with a
/// read, so these are held to the site only where they are there.
fn own_call(headers: &HeaderMap, landing: &str) -> bool {
    let is = |name: &str, word: &str| {
        let value = headers.get(name).map(HeaderValue::as_bytes);
        value.map(|v| v.eq_ignore_ascii_case(word.as_bytes()))
    };
    let origin = headers.get(ORIGIN).map(|v| v.to_str().ok());
    headers.get(RELAY_HEADER).is_some_and(|v| v == CALL)
        && is("sec-fetch-mode", "navigate") != Some(true)
        && is("sec-fetch-site", "same-origin") != Some(false)
        && origin.is_none_or(|o| same_origin(o, landing))
}

/// Whether the relay may send `path`, what follows `/relay/<annex>/`, with
/// `query`. Decoded once, the path has no dot or dot dot segment (with a `;`
/// parameter too), no empty segment inside it and no backslash, colon, percent
/// or control character, and the query has no control character.
fn is_sent(path: &str, query: Option<&str>) -> bool {
    if path.len() + query.map_or(0, |q| q.len() + 1) > PATH_MAX
        || !path.starts_with(|c: char| c.is_ascii_alphanumeric())
    {
        return false;
    }
    let (Some(decoded), Some(asked)) = (decode_once(path), decode_once(query.unwrap_or(""))) else {
        return false;
    };
    let segments: Vec<&str> = decoded.split('/').collect();
    let last = segments.len() - 1;
    let plain = |(i, segment): (usize, &&str)| {
        let name = segment.split(';').next().unwrap_or("");
        name != "." && name != ".." && (!segment.is_empty() || i == last)
    };
    !decoded.contains(['\\', ':', '%'])
        && !decoded.contains(char::is_control)
        && !asked.contains(char::is_control)
        && segments.iter().enumerate().all(plain)
}

/// `s` with each `%XX` decoded once, or None where that is not UTF-8 or a `%`
/// has no two hex digits after it.
pub(crate) fn decode_once(s: &str) -> Option<String> {
    let mut out = Vec::with_capacity(s.len());
    let mut rest = s.as_bytes();
    while let [first, more @ ..] = rest {
        rest = more;
        if *first != b'%' {
            out.push(*first);
            continue;
        }
        let [high, low, more @ ..] = rest else {
            return None;
        };
        let digit = |b: &u8| char::from(*b).to_digit(16);
        out.push(u8::try_from(digit(high)? * 16 + digit(low)?).ok()?);
        rest = more;
    }
    String::from_utf8(out).ok()
}

/// Whether `v` is a version a view can be framed from, as its site serves it.
fn is_version(v: &str) -> bool {
    (1..=64).contains(&v.len())
        && v.starts_with(|c: char| c.is_ascii_alphanumeric())
        && v.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".+-".contains(&b))
}

/// The content type an annex's answer goes on with, in the program's own
/// spelling, or None for a type that does not.
fn passed_type(kind: Option<&HeaderValue>) -> Option<&'static str> {
    let kind = kind?.to_str().ok()?;
    if kind.contains(',') {
        return None;
    }
    match kind.split(';').next()?.trim().to_ascii_lowercase().as_str() {
        "application/json" => Some("application/json"),
        "application/problem+json" => Some("application/problem+json"),
        "text/plain" => Some("text/plain; charset=utf-8"),
        _ => None,
    }
}

/// `/relay/<annex>/<path>` on the landing site.
pub(crate) async fn answer(state: &Arc<State>, request: Request) -> Response {
    if !matches!(*request.method(), Method::GET | Method::POST) {
        return web::not_found_of(request.uri().path());
    }
    let (parts, body) = request.into_parts();
    let headers = &parts.headers;
    let events = headers.get(ACCEPT);
    let events = events.is_some_and(|v| v == "text/event-stream");
    let writes = parts.method == Method::POST;
    let (Some(seats), Some(landing)) = (&state.seats, &state.landing) else {
        return refused(StatusCode::NOT_FOUND, NOTHING_HERE);
    };
    if !own_call(headers, landing) {
        return refused(StatusCode::FORBIDDEN, "call from the site itself");
    }
    if ONCE.iter().any(|h| headers.get_all(*h).iter().count() > 1) {
        return refused(StatusCode::BAD_REQUEST, "a relay header named twice");
    }
    let Some(session) = seats.session(&People::Industry, headers) else {
        return refused(StatusCode::UNAUTHORIZED, SIGN_IN);
    };
    // Before industry is asked anything, and before the body is read.
    let person = &session.person;
    let place = if !writes && events {
        match state.door.stream(Some(person), &Who::Unnamed) {
            Ok(place) => Held::Stream(place),
            Err(full) => return no_stream(full),
        }
    } else {
        let large = writes && !body.is_end_stream() && !is_small(headers);
        match state.door.call(person, writes, large) {
            Ok(places) => Held::Call(places),
            Err(full) => return no_call(full, writes),
        }
    };
    let path = parts.uri.path();
    let rest = path.strip_prefix("/relay/").unwrap_or_default();
    let (annex, rest) = rest.split_once('/').unwrap_or((rest, ""));
    // A name that does not read is one nobody knows.
    let factory = headers.get(FACTORY_HEADER);
    let factory = factory.map(|v| v.to_str().unwrap_or(""));
    if let Some(shut) = opens(state, &session, annex, factory, None).await.shut() {
        return shut;
    }
    let named = headers.get(METHOD_HEADER).and_then(|v| v.to_str().ok());
    let write = match named.filter(|m| WRITES.contains(m)).map(str::parse) {
        _ if !writes => None,
        Some(Ok(method)) => Some(method),
        _ => return refused(StatusCode::BAD_REQUEST, "not a method the relay sends"),
    };
    let query = parts.uri.query();
    if !is_sent(rest, query) {
        return refused(StatusCode::BAD_REQUEST, NO_PATH);
    }
    let framed = headers.get(FRAMED_HEADER);
    let framed = framed.map(|v| v.to_str().unwrap_or(""));
    if !framed.is_none_or(is_version) {
        return refused(StatusCode::BAD_REQUEST, "not a version the relay sends");
    }
    let brings = writes && !body.is_end_stream();
    let ask = match write {
        Some(method) => match json_of(headers, body).await {
            Ok(body) => Ask::Write { method, body },
            Err(refusal) => return *refusal,
        },
        None if events => Ask::Stream,
        None => Ask::Read,
    };
    // The right is asked once more before the call goes on.
    if brings && let Some(shut) = opens(state, &session, annex, factory, None).await.shut() {
        return shut;
    }
    if !seats.alive(&session) {
        return refused(StatusCode::UNAUTHORIZED, SIGN_IN);
    }
    let relay = Relay {
        annex,
        path: rest,
        query,
        factory,
        framed,
        ask,
    };
    let relayed = state.inside.relay(relay, &call_for(&session.person)).await;
    if matches!(relayed, Err(RelayError::SignedOut)) {
        seats.end_login(&session.person);
        return refused(StatusCode::UNAUTHORIZED, SIGN_IN);
    }
    // A read is handed over to a live session alone. A write's answer says what
    // was done.
    if !writes && !seats.alive(&session) {
        return refused(StatusCode::UNAUTHORIZED, SIGN_IN);
    }
    // The kind of the failure alone: no annex, no person and no path.
    let failure = relayed.as_ref().err().map(RelayError::to_string);
    state.relay_said.say(failure, (state.now)());
    match (relayed, place) {
        (Ok(Relayed::Stream(body)), Held::Stream(place)) => {
            let view = (annex.to_owned(), factory.map(str::to_owned));
            stream(state, session, view, body, place)
        }
        (relayed, Held::Stream(_)) => whole(relayed, writes),
        // The next call may have the places once this answer has left.
        (relayed, Held::Call(places)) => {
            let answer = whole(relayed, writes);
            places.into_iter().fold(answer, |answer, place| {
                leaving::held(answer, Until::new(place, &parts.extensions))
            })
        }
    }
}

/// The places a call has.
enum Held {
    Stream(StreamPlace),
    Call(Vec<Place>),
}

/// What the view hears of a call that brought no stream.
fn whole(relayed: Result<Relayed, RelayError>, writes: bool) -> Response {
    match relayed {
        Ok(Relayed::Answer { status, kind, body }) => annexs(status, kind.as_ref(), body, writes),
        Ok(Relayed::Said(word, status)) => industrys(word, status, writes),
        // The client reads a stream only where one was asked for.
        Ok(Relayed::Stream(_)) => failed(RelayError::Lost, writes),
        Err(error) => failed(error, writes),
    }
}

/// Whether the body is named as a small one, which costs next to nothing to hold.
fn is_small(headers: &HeaderMap) -> bool {
    let long = headers.get(CONTENT_LENGTH).and_then(|v| v.to_str().ok());
    let long = long.and_then(|v| v.parse::<usize>().ok());
    long.is_some_and(|long| long <= PRESS_BODY_MAX)
}

/// A call that finds no place. Of a write nothing was done, and the view hears
/// `refused`, which is what no call that may have gone out ends with. A read is
/// `down`, as whatever a view may ask for again.
fn no_call(full: Full, writes: bool) -> Response {
    let (word, why) = match (writes, full) {
        (true, Full::Share) => (
            Word::Refused,
            "Too many of your presses are still under way. Nothing was done.",
        ),
        (true, Full::All) => (
            Word::Refused,
            "Too many presses are under way. Nothing was done.",
        ),
        (false, Full::Share) => (Word::Down, "too many of your calls are under way"),
        (false, Full::All) => (Word::Down, "too many calls are under way"),
    };
    said(word, StatusCode::TOO_MANY_REQUESTS, why)
}

/// A stream that finds no place. It is `down`, so that the view asks for it again.
fn no_stream(full: Full) -> Response {
    let why = match full {
        Full::Share => "too many of your live streams are open",
        Full::All => "too many live streams are open",
    };
    said(Word::Down, StatusCode::TOO_MANY_REQUESTS, why)
}

/// What [`opens`] finds.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Opens {
    Yes,
    No,
    /// Industry cannot say it just now.
    Doubt,
    /// The sign-in is over at the provider. The person's sessions have ended.
    SignedOut,
}

impl Opens {
    /// The answer of a call where the view does not open.
    fn shut(self) -> Option<Response> {
        match self {
            Opens::Yes => None,
            Opens::No => Some(refused(StatusCode::NOT_FOUND, NOTHING_HERE)),
            Opens::Doubt => Some(not_answering()),
            Opens::SignedOut => Some(refused(StatusCode::UNAUTHORIZED, SIGN_IN)),
        }
    }
}

/// Whether a view of `annex`, opened for `factory` where it names one, is there
/// for the person of `session`, by the rules of the view's own page: the annex's
/// view site is served, with a release pinned, and the factory is one with a
/// chat that the annex is on for and that the person may read. Everything else
/// is one refusal, which tells nobody which of them it was. What industry cannot
/// say just now is no refusal: it is `down`, and a view asks again after that.
///
/// `look` is the moment of an open stream's look, which shares its questions
/// with the others ([`looks`]). A call asks for itself.
async fn opens(
    state: &Arc<State>,
    session: &Session,
    annex: &str,
    factory: Option<&str>,
    look: Option<Instant>,
) -> Opens {
    let person = Some(&session.person);
    let reads = async {
        match (factory, look) {
            (None, _) => Reads::Yes,
            // Still awaited is a doubt like any other here.
            (Some(factory), None) => reader::settled(state, session, factory, NoIs::LikeNone)
                .await
                .map_or(Reads::Unsure, |said| said.reads()),
            (Some(factory), Some(at)) => looks::reads(state, person, factory, at).await,
        }
    };
    let annexes = async {
        match look {
            None => {
                let call = sessions::call_for(&session.person);
                let read = crate::views::asked(state, &call).await;
                read.map(|read| read.map(Arc::new))
            }
            Some(_) => Ok(looks::annexes(state, &session.person).await),
        }
    };
    let (annexes, reads) = tokio::join!(annexes, reads);
    let out = matches!(annexes, Err(InsideError::SignedOut { .. }));
    if out || reads == Reads::SignedOut {
        if let Some(seats) = &state.seats {
            seats.end_login(&session.person);
        }
        return Opens::SignedOut;
    }
    let Ok(Some(annexes)) = annexes else {
        return Opens::Doubt;
    };
    let known = |f: &str| state.factories.iter().any(|known| known == f);
    if !annexes.serves(annex) {
        return Opens::No;
    }
    // Before it is looked at whether there is such a factory: a doubt has one answer
    // for every name.
    if reads == Reads::Unsure {
        return Opens::Doubt;
    }
    if !factory.is_none_or(known) {
        return Opens::No;
    }
    // The annexes name to this person the factories that they may read. One in
    // doubt is not among them, and for a moment one may be missing.
    match reads {
        Reads::Yes if factory.is_none_or(|f| annexes.on_for(annex, f)) => Opens::Yes,
        Reads::Yes if annexes.waiting() => Opens::Doubt,
        _ => Opens::No,
    }
}

/// Whether `body` is one JSON text. Nothing is built of it, so it costs no more
/// memory than its own length, however many values it has and however deep they
/// go. What a string's escapes mean is the annex's to judge.
fn is_json(body: &[u8]) -> bool {
    std::str::from_utf8(body)
        .is_ok_and(|text| serde_json::from_str::<serde::de::IgnoredAny>(text).is_ok())
}

/// The JSON a write brings, byte for byte, or None where it brings nothing.
async fn json_of(headers: &HeaderMap, body: Body) -> Result<Option<Bytes>, Box<Response>> {
    let no = |status, why| Err(Box::new(refused(status, why)));
    let body = match arriving::whole(headers, body, RELAY_CALL_MAX, arriving::WHOLE).await {
        Ok(body) => body,
        Err(Unread::TooLong) => return no(StatusCode::PAYLOAD_TOO_LARGE, "the call is too big"),
        Err(Unread::Broken) => return no(StatusCode::BAD_REQUEST, "the call did not read"),
        Err(Unread::Late) => {
            let why = "The call did not arrive in time. Nothing was done.";
            return Err(Box::new(closing(refused(StatusCode::BAD_REQUEST, why))));
        }
    };
    if body.is_empty() {
        return Ok(None);
    }
    if !is_json(&body) {
        return no(StatusCode::BAD_REQUEST, "the call's body is not JSON");
    }
    Ok(Some(body))
}

/// The annex's whole answer. A 204 and a 304 have no body, whatever came.
fn annexs(
    status: StatusCode,
    kind: Option<&HeaderValue>,
    mut body: Bytes,
    writes: bool,
) -> Response {
    if matches!(status, StatusCode::NO_CONTENT | StatusCode::NOT_MODIFIED) {
        body.clear();
    }
    let kind = passed_type(kind);
    if kind.is_none() && !body.is_empty() {
        let why = "the annex answered a type the relay does not pass on";
        return unreadable(why, writes);
    }
    let mut answer = Response::new(Body::from(body));
    *answer.status_mut() = status;
    if let Some(kind) = kind {
        let kind = HeaderValue::from_static(kind);
        answer.headers_mut().insert(CONTENT_TYPE, kind);
    }
    private(answer)
}

/// Industry's own word, with a sentence of the program's. The status is held to
/// those the word goes with.
fn industrys(word: Word, status: StatusCode, writes: bool) -> Response {
    let (status, why) = match (word, status.as_u16()) {
        (Word::Refused, 401) => (status, SIGN_IN),
        (Word::Refused, 404) => (status, NOTHING_HERE),
        // The page shows the person the sentence of these two (its `sentence`).
        (Word::Refused, 409 | 429) if writes => (status, REFUSED),
        (Word::Refused, 400..=499) => (status, "the call was refused"),
        (Word::Refused, _) => (StatusCode::FORBIDDEN, "the call was refused"),
        (Word::Reload, _) => (
            StatusCode::CONFLICT,
            "the annex does not serve this version",
        ),
        (Word::Failed, _) => {
            return unreadable("the annex's answer is none the relay passes on", writes);
        }
        (Word::Down, 504) => return failed(RelayError::TimedOut, writes),
        (Word::Down, 503) => (status, "the annex cannot be asked now"),
        (Word::Down, _) => return failed(RelayError::Lost, writes),
    };
    said(word, status, why)
}

/// An answer of the annex that does not go on, for `why`. The annex has had the
/// call, so of a write it is not known what became of it.
fn unreadable(why: &str, writes: bool) -> Response {
    let of_a_write =
        "The annex's answer cannot be passed on, so it is not known whether this was done.";
    let why = if writes { of_a_write } else { why };
    said(Word::Failed, StatusCode::BAD_GATEWAY, why)
}

fn not_answering() -> Response {
    let why = "industry is not answering";
    said(Word::Down, StatusCode::SERVICE_UNAVAILABLE, why)
}

/// The answer of a call that brought none. A write that may have reached its
/// annex is never told as one that was not done.
fn failed(error: RelayError, writes: bool) -> Response {
    let (word, status, why) = match error {
        RelayError::NotReached => return not_answering(),
        RelayError::NotSent => return refused(StatusCode::BAD_REQUEST, NO_PATH),
        RelayError::SignedOut => return refused(StatusCode::UNAUTHORIZED, SIGN_IN),
        RelayError::TimedOut if writes => (
            Word::Down,
            StatusCode::GATEWAY_TIMEOUT,
            "The annex did not answer in time, so it is not known whether this was done.",
        ),
        RelayError::TimedOut => (
            Word::Down,
            StatusCode::GATEWAY_TIMEOUT,
            "the annex did not answer in time",
        ),
        RelayError::TooLarge => return unreadable("the annex's answer is too large", writes),
        RelayError::Status => return unreadable("the annex's answer is not a final one", writes),
        // Lost, and whatever the client may tell apart one day: not known.
        _ if writes => (
            Word::Down,
            StatusCode::BAD_GATEWAY,
            "No answer came from the annex, so it is not known whether this was done.",
        ),
        _ => (
            Word::Down,
            StatusCode::BAD_GATEWAY,
            "the annex cannot be reached",
        ),
    };
    said(word, status, why)
}

/// The annex's event stream, each piece as it comes, for as long as the session
/// lives and the view of `annex` for `factory` [`opens`]. One lost answer of
/// industry's closes no open page. It has its `place` until it ends.
fn stream(
    state: &Arc<State>,
    session: Session,
    (annex, factory): (String, Option<String>),
    mut body: PublicBody,
    place: StreamPlace,
) -> Response {
    let (tx, rx) = mpsc::channel(4);
    let state = Arc::clone(state);
    tokio::spawn(async move {
        let Some(seats) = state.seats.as_ref() else {
            return;
        };
        let over = || !seats.alive(&session);
        let doubted = &AtomicBool::new(false);
        let (me, on, annex, factory) = (&state, &session, annex.as_str(), factory.as_deref());
        let shut = |at| async move {
            let still = opens(me, on, annex, factory, Some(at)).await;
            let again = doubted.swap(still == Opens::Doubt, Ordering::Relaxed);
            !matches!((still, again), (Opens::Yes, _) | (Opens::Doubt, false))
        };
        let pieces = async {
            while let Ok(Some(piece)) = body.next_chunk().await {
                if over() || tx.send(piece).await.is_err() {
                    return;
                }
            }
        };
        let who = Asker::of(Some(&session.person), factory);
        watched(state.looks.ticks(&who), &tx, over, shut, pieces).await;
        drop(place);
    });
    let mut answer = Response::new(Body::new(Sse(rx)));
    let kind = HeaderValue::from_static("text/event-stream");
    answer.headers_mut().insert(CONTENT_TYPE, kind);
    private(answer)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use tehas_interface_inside::RELAY_LIMIT;

    /// The most memory this process has held, in bytes, since `from_now`.
    fn peak(from_now: bool) -> usize {
        if from_now {
            std::fs::write("/proc/self/clear_refs", "5").expect("the mark is not set");
        }
        let status = std::fs::read_to_string("/proc/self/status").expect("no status");
        let line = status.lines().find_map(|l| l.strip_prefix("VmHWM:"));
        let kib = line.expect("a peak").trim().trim_end_matches(" kB");
        kib.parse::<usize>().expect("a number") << 10
    }

    /// The longest bodies, of as many values and as deep as they can be. Each is
    /// read in no more memory than twice its length, on the stack of a test.
    /// It runs itself once more, since the peak is of a whole process.
    #[test]
    fn a_body_costs_no_more_than_its_length_to_check() {
        const INNER: &str = "TEHAS_INTERFACE_TEST_RELAY_MEMORY";
        if std::env::var_os(INNER).is_none() {
            let me = std::env::current_exe().expect("this test's program");
            let name = "relay::tests::a_body_costs_no_more_than_its_length_to_check";
            let mut again = std::process::Command::new(me);
            again.args(["--exact", name]).env(INNER, "1");
            let out = again.output().expect("it does not run");
            let said = String::from_utf8_lossy(&out.stdout);
            assert!(out.status.success(), "{said}");
            assert!(said.contains("1 passed"), "{said}");
            return;
        }
        let of = |one: &str| one.repeat(RELAY_CALL_MAX / one.len() - 1);
        let many = format!("[{}0]", of("{\"a\":0},"));
        let half = RELAY_CALL_MAX / 2;
        let deep = format!("{}{}", "[".repeat(half), "]".repeat(half));
        let objects = RELAY_CALL_MAX / 6 - 1;
        let within = format!("{}0{}", "{\"\":".repeat(objects), "}".repeat(objects));
        let open = "[".repeat(RELAY_CALL_MAX);
        for (body, whole) in [(many, true), (deep, true), (within, true), (open, false)] {
            assert!(body.len() <= RELAY_CALL_MAX);
            let before = peak(true);
            assert_eq!(is_json(body.as_bytes()), whole);
            let more = peak(false).saturating_sub(before);
            assert!(more < 2 * RELAY_CALL_MAX, "{more} bytes more");
        }
    }

    /// The page gives up a call after the program would have ended it, so that
    /// the page's own clock never ends a write the program has not sent yet.
    #[test]
    fn the_page_waits_longer_than_the_program_can_take() {
        let script = include_str!("../../pages/assets/shell-relay.wire.js");
        let page = |name: &str| {
            let line = script.split_once(&format!("const {name} = "));
            let number = line.expect("it").1.split_once(';').expect("its end").0;
            Duration::from_millis(number.parse().unwrap())
        };
        // The annexes and the right to read (30 and 27), side by side, before
        // the body and after it: ten seconds, and for the place of 30 eight more in the
        // share of the person and two among all.
        // The client's own tests hold both.
        let opens = Duration::from_secs(20);
        let more = Duration::from_secs(5);
        assert_eq!(page("TIMEOUT_MS"), opens + RELAY_LIMIT + more);
        let brings = opens + arriving::WHOLE + opens + RELAY_LIMIT + more;
        assert_eq!(page("BODY_TIMEOUT_MS"), brings);
    }
}
