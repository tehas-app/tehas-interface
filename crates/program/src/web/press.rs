//! What a signed-in person presses, on every site: [`press`] is the one way
//! from a page to industry (the plan's 2.6). The family of the page says which
//! call it is and what that call takes. The checks, in their order:
//!
//! 1. The page names whom it was drawn for, 400, who is the person signed in now, 409
//!    ([`crate::named`]), and the person has a session on this site: 401.
//! 2. The name in the address can be a factory's, by its letters alone
//!    ([`is_name`]): 404. No other gets into the path of a call.
//! 3. The `Origin` is this site's own, 403, and the body is JSON, 415. The
//!    session's cookie comes with a form on a sibling site too, and a page of
//!    another site can send no JSON here.
//! 4. The page's window, where the call names one: 400.
//! 5. A place: four presses of a person are under way at once, and the next is a
//!    429. It is free again when industry has answered.
//! 6. The body, in its time ([`arriving`]), 400, and up to its size, 413.
//! 7. The session once more, since the body took its time.
//! 8. The press's id, where the page gave one ([`once`]): a press that went out
//!    before makes no second call.
//!
//! Then one call goes out, and no second one, whatever comes back. Whether the
//! person may press this is for industry to say. Nothing is read before a press,
//! so a slow read holds up none.
//!
//! **Whether there is such a factory** is for industry to say too, also of a name
//! that `hello` does not have: a 404 once it knows what the person may do, and until
//! then the one answer that it has for every name. So a press tells no more names
//! than a page does.
//!
//! **What the page is told.** A 4xx, or a 503 with a title, means that nothing
//! was done. Everything else that is no 200 means that it is not known. So of a
//! press that comes again none of the checks says that nothing was done
//! ([`unless_sent`]).

pub(crate) mod once;

use std::sync::Arc;
use std::time::Duration;

use axum::extract::Request;
use axum::http::StatusCode;
use axum::http::header::{CONTENT_TYPE, HeaderMap, HeaderName, ORIGIN};
use axum::response::Response;
use bytes::Bytes;
use http_body_util::BodyExt;

use tehas_interface_auth::same_origin;
use tehas_interface_inside::{Call, Inside, PressAnswer, PressError};
use tehas_interface_model::is_name;

use self::once::{Begun, Named};
use super::{Asked, answered, not_found_of, refused};
use crate::arriving::{self, Unread, closing};
use crate::door::no_press;
use crate::serve::State;
use crate::sessions::call_for;
use crate::sites::{Site, address_of};

/// The header in which a page names its window.
const WINDOW: HeaderName = HeaderName::from_static("x-viewer");

/// Industry's own words for it.
const LATE: &str =
    "This did not arrive whole in time, and nothing was done with it. Send it again.";
const NOT_REACHED: &str = "Industry could not be reached. Nothing was done.";
const NOT_SENT: &str = "This press cannot be sent. Nothing was done.";
const REFUSED: &str = "Industry refused this. Nothing was done.";
const NOT_KNOWN: &str = "It is not known whether this was done. Look before you press again.";
/// What a press of a page is told that an earlier run of the program drew. The
/// sign-ins ended with that run.
const OTHER_RUN: &str = "This page is from before a restart, so it is not known whether this was \
     done. Load the page again, sign in, and look before you press again.";
const NO_ID: &str = "The id of this press does not read. Nothing was done.";
const OTHER_PRESS: &str = "This id belongs to another press. Nothing was done.";
const TOO_MANY: &str = "Too many presses are under way. Nothing was done.";

/// How long the body of a press may take in all, as at industry: a page has it
/// whole before it sends it.
pub(super) const PRESS_TIME: Duration = Duration::from_secs(10);
/// That of a press on a ticket, which may hold a long text for its logbook.
pub(super) const LOG_TIME: Duration = Duration::from_secs(30);

/// What a call takes of the press.
pub(super) struct Takes {
    /// The most bytes of its body, and 0 for a call that has none.
    pub(super) body: usize,
    /// How long that body may take in all.
    pub(super) time: Duration,
    /// Whether it names the page's window.
    pub(super) window: bool,
}

/// The answer to the press `asked` on what is called `factory`, which `send` hands
/// to industry: once, with the body as the page wrote it, for the person of the
/// session and from the window, if `takes` says so.
///
/// A press that has gone out runs to its end, whoever still waits for the
/// answer, so an ended sign-in is heard of all the same.
pub(super) async fn press<S, F>(asked: Asked<'_>, factory: &str, takes: Takes, send: S) -> Response
where
    S: FnOnce(Arc<Inside>, Bytes, Call) -> F,
    F: Future<Output = Result<Bytes, PressError>> + Send + 'static,
{
    let (Some(seats), Some(session)) = (&asked.state.seats, asked.session) else {
        return sign_in_first();
    };
    if !is_name(factory) {
        return not_found_of(asked.request.uri().path());
    }
    let mut call = call_for(&session.person);
    match checked(asked.state, asked.site, asked.request.headers(), &takes) {
        Ok(window) => call.window = window,
        Err(refusal) => return *refusal,
    }
    let place = match asked.state.door.press(&session.person) {
        Ok(place) => place,
        Err(full) => return no_press(full),
    };
    let body = match whole(asked.request, &takes).await {
        Ok(body) => body,
        Err(refusal) => return *refusal,
    };
    if !seats.alive(&session) {
        return sign_in_first();
    }
    let presses = &asked.state.presses;
    let first = match presses.named(asked.request.headers()) {
        Named::No => None,
        Named::Id(id) => {
            let here = address_of(&asked.state.origins, asked.site).unwrap_or_default();
            let at = format!("{here}{}", asked.request.uri().path());
            match presses.begin(id, &session.person, &at, &body) {
                Begun::First(first) => Some(first),
                Begun::Again(again) => {
                    drop(body);
                    return again.answer().await.unwrap_or_else(not_known);
                }
                Begun::OtherSignIn => return not_known(),
                Begun::Other => {
                    let why = refused(StatusCode::BAD_REQUEST, "bad-request", OTHER_PRESS);
                    return said(why);
                }
                Begun::Full => {
                    return refused(StatusCode::TOO_MANY_REQUESTS, "too-many", TOO_MANY);
                }
            }
        }
        odd => return no_id(&odd),
    };
    let sent = send(Arc::clone(&asked.state.inside), body, call);
    let (seats, person) = (Arc::clone(seats), session.person);
    let done = tokio::spawn(async move {
        let end = sent.await;
        drop(place);
        if matches!(end, Err(PressError::SignedOut(_))) {
            seats.end_login(&person);
        }
        let (head, body) = said(told(end)).into_parts();
        // In memory, so it is there at once.
        let body = body.collect().await.map_or(Bytes::new(), |b| b.to_bytes());
        if let Some(first) = first {
            first.told(&head, &body);
        }
        Response::from_parts(head, body.into())
    });
    done.await.unwrap_or_else(|_| not_known())
}

/// Marks an answer that tells what came of the press's id.
#[derive(Clone)]
struct Said;

fn said(mut answer: Response) -> Response {
    answer.extensions_mut().insert(Said);
    answer
}

/// Why a press with these headers is not looked at any further, or the id to ask
/// [`unless_sent`] about.
pub(crate) fn id_of(state: &State, headers: &HeaderMap) -> Result<Option<String>, Box<Response>> {
    match state.presses.named(headers) {
        Named::No => Ok(None),
        Named::Id(id) => Ok(Some(id)),
        odd => Err(Box::new(no_id(&odd))),
    }
}

fn no_id(named: &Named) -> Response {
    match named {
        Named::OtherRun => refused(StatusCode::GATEWAY_TIMEOUT, "internal", OTHER_RUN),
        _ => refused(StatusCode::BAD_REQUEST, "bad-request", NO_ID),
    }
}

/// The `answer` to a request with the press `id`. A check that refuses it now
/// says of itself that nothing was done. When the press went out with an earlier
/// request, that is not so.
pub(crate) fn unless_sent(state: &State, id: &str, answer: Response) -> Response {
    if answer.extensions().get::<Said>().is_none() && state.presses.has_sent(id) {
        return not_known();
    }
    answer
}

/// The 401 of a press with no session, of which nothing was done.
pub(crate) fn sign_in_first() -> Response {
    refused(StatusCode::UNAUTHORIZED, "sign-in", "sign in first")
}

/// The window the call is to name, if it names one, or why this is no press of
/// a page of `site`.
fn checked(
    state: &State,
    site: &Site,
    headers: &HeaderMap,
    takes: &Takes,
) -> Result<Option<String>, Box<Response>> {
    let no = |status, kind, why| Err(Box::new(refused(status, kind, why)));
    let origin = only(headers, &ORIGIN);
    let here = address_of(&state.origins, site);
    if !here.is_some_and(|here| same_origin(origin, here)) {
        let why = "press from the site itself";
        return no(StatusCode::FORBIDDEN, "forbidden", why);
    }
    if takes.body > 0 && !only(headers, &CONTENT_TYPE).is_some_and(is_json) {
        let why = "a press is sent as application/json";
        return no(StatusCode::UNSUPPORTED_MEDIA_TYPE, "bad-request", why);
    }
    if !takes.window {
        return Ok(None);
    }
    let bad = StatusCode::BAD_REQUEST;
    match only(headers, &WINDOW).filter(|id| is_window(id)) {
        Some(id) => Ok(Some(id.to_owned())),
        None if headers.contains_key(&WINDOW) => {
            no(bad, "bad-request", "X-Viewer is not a viewer id")
        }
        None => no(bad, "bad-request", "X-Viewer is missing"),
    }
}

/// The value of the header `name`, when it is there once and is text.
fn only<'h>(headers: &'h HeaderMap, name: &HeaderName) -> Option<&'h str> {
    let mut values = headers.get_all(name).iter();
    let one = values.next()?.to_str().ok()?;
    values.next().is_none().then_some(one)
}

fn is_json(kind: &str) -> bool {
    let kind = kind.split(';').next().unwrap_or("");
    kind.trim().eq_ignore_ascii_case("application/json")
}

/// Whether `id` is a window's, as a page makes it and industry takes it.
fn is_window(id: &str) -> bool {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'_';
    (1..=64).contains(&id.len()) && id.bytes().all(plain)
}

/// The whole body, as the call `takes` it.
async fn whole(request: &mut Request, takes: &Takes) -> Result<Bytes, Box<Response>> {
    let body = std::mem::take(request.body_mut());
    let bad = StatusCode::BAD_REQUEST;
    let why = match arriving::whole(request.headers(), body, takes.body, takes.time).await {
        Ok(body) => return Ok(body),
        Err(why) => why,
    };
    Err(Box::new(match why {
        Unread::TooLong => {
            let why = "the request is too big";
            refused(StatusCode::PAYLOAD_TOO_LARGE, "too-large", why)
        }
        Unread::Broken => refused(bad, "bad-request", "the request could not be read"),
        Unread::Late => closing(refused(bad, "bad-request", LATE)),
    }))
}

/// What the page is told of a press that came to `end`. Industry's words go on
/// as it wrote them, always as JSON. Where it has none to show the program has
/// its own, which claim no more than is known.
fn told(end: Result<Bytes, PressError>) -> Response {
    let error = match end {
        Ok(json) => return answered(StatusCode::OK, "application/json", json),
        Err(error) => error,
    };
    if !matches!(error, PressError::Refused(_) | PressError::SignedOut(_)) {
        eprintln!("industry-interface: {error}");
    }
    match error {
        PressError::Refused(answer) => {
            words_of(&answer).unwrap_or_else(|| refused(answer.status(), "refused", REFUSED))
        }
        PressError::SignedOut(_) => sign_in_first(),
        PressError::NotReached { .. } => {
            refused(StatusCode::SERVICE_UNAVAILABLE, "unavailable", NOT_REACHED)
        }
        PressError::NotSent { .. } => refused(StatusCode::BAD_REQUEST, "bad-request", NOT_SENT),
        PressError::NotKnown {
            answer: Some(answer),
            ..
        } => words_of(&answer).unwrap_or_else(not_known),
        // And a kind this program does not know.
        _ => not_known(),
    }
}

fn words_of(answer: &PressAnswer) -> Option<Response> {
    let body = answer.shown()?.clone();
    let kind = "application/problem+json";
    Some(answered(answer.status(), kind, body))
}

/// Never a 503: with a title that would say that nothing was done.
fn not_known() -> Response {
    refused(StatusCode::GATEWAY_TIMEOUT, "internal", NOT_KNOWN)
}

#[cfg(test)]
mod tests;
