//! The chat page and what it reads: the factories, the lines, the queue, what
//! waits for a person, and the stream that keeps a window in step.
//!
//! The gate has asked who is signed in, and for what is one factory's who may
//! read its repository. A name with no chat, by `hello`, is 404, and industry is
//! not asked about it. Each call names the person, whom industry asks about
//! itself.

use std::num::ParseIntError;
use std::time::Duration;

use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;

use tehas_interface_auth::Session;
use tehas_interface_inside::{Call, Start};
use tehas_interface_pages::pages;
use tehas_interface_pages::routes::Handler;

use super::data::as_written;
use super::front::bar_on;
use super::press::sign_in_first;
use super::stream::{Rules, handed_on};
use super::{
    Asked, InsideError, login_of, not_found_of, page_under, person_of, plugin_views, refused,
    shell_policy,
};
use crate::door::no_lines;
use crate::leaving::{self, Until};
use crate::reader;
use crate::rights::apart;
use crate::serve::{State, pages_not_served};
use crate::sessions::call_of;
use crate::view_page::param;
use crate::visitor::noted;

/// How long industry has for the first event of a stream it has opened. It says
/// at once who is here, so a stream that says nothing is one of an industry that
/// does not answer, and the page is told so while it still can be.
const FIRST_WAIT: Duration = Duration::from_secs(5);

/// What the page says when industry sends something of the chat that the program
/// cannot hand on.
const CUT: &str = "Part of this chat could not be shown, as it is too large. \
     What came after it is not shown either.";

/// The most lines a new page may begin with.
const TAIL_MAX: u32 = 10_000;

pub(super) async fn answer(asked: Asked<'_>, binds: Vec<String>) -> Result<Response, InsideError> {
    let state = asked.state;
    let path = asked.request.uri().path();
    let factory = binds.first().map(String::as_str);
    if factory.is_some_and(|f| !state.factories.iter().any(|known| known == f)) {
        return Ok(not_found_of(path));
    }
    let call = call_of(asked.session.as_ref());
    match (asked.handler, factory) {
        (Handler::ChatPage, _) => page(asked, factory).await,
        (Handler::Factories, _) => factories(state, &call).await,
        (Handler::Lines, Some(factory)) => {
            let query = asked.request.uri().query().unwrap_or("");
            let Ok(after) = number(param(query, "after")) else {
                return Ok(no_number("after"));
            };
            // Many lines are a large answer, so few of them are held at once.
            let Some(person) = person_of(asked.session.as_ref()) else {
                return Ok(sign_in_first());
            };
            let place = match state.door.lines(person) {
                Ok(place) => place,
                Err(full) => return Ok(no_lines(full)),
            };
            let answer = as_written(state.inside.lines(factory, after, &call).await)?;
            let until = Until::new(place, asked.request.extensions());
            Ok(leaving::held(answer, until))
        }
        (Handler::Queue, Some(factory)) => as_written(state.inside.queue(factory, &call).await),
        (Handler::Waits, Some(factory)) => as_written(state.inside.waits(factory, &call).await),
        (Handler::Events, Some(factory)) => events(asked, factory, call).await,
        _ => Ok(pages_not_served()),
    }
}

/// The factories with a chat that the person may read: 202 while one may still
/// be missing, and the chat looks again.
async fn factories(state: &State, call: &Call) -> Result<Response, InsideError> {
    let (read, seen) = apart(state.inside.factories(call).await);
    let mut answer = as_written(read)?;
    if seen.is_some_and(|seen| seen.waiting) {
        *answer.status_mut() = StatusCode::ACCEPTED;
    }
    Ok(answer)
}

/// What the person of `session` is told in place of the page of `factory`'s chat, or
/// of the way to it, or None where that is theirs to open.
///
/// The gate's yes may be of what anybody reads of a public repository, which a chat
/// is not: it asks for the person's own right to read. So one of the chat's own reads
/// is made first, and what it says of the person decides. Any other failure of that
/// read is for the page to tell, which makes it again. Nobody signed in is for the gate.
pub(super) async fn kept_out(
    state: &State,
    session: Option<&Session>,
    factory: Option<&str>,
) -> Result<Option<Response>, InsideError> {
    let (Some(session), Some(factory)) = (session, factory) else {
        return Ok(None);
    };
    let read = state.inside.waits(factory, &call_of(Some(session))).await;
    let (status, kind, title) = match read {
        Err(out @ InsideError::SignedOut { .. }) => return Err(out),
        Err(InsideError::Problem {
            status,
            kind,
            title,
            ..
        }) => (status, kind, title),
        _ => return Ok(None),
    };
    Ok(match (status, kind.as_deref()) {
        (StatusCode::FORBIDDEN, Some("forbidden")) => {
            Some(title.map_or_else(reader::not_a_reader, |own| {
                reader::shut(Some((status, own)))
            }))
        }
        (StatusCode::FORBIDDEN, _) => Some(reader::not_a_reader()),
        (_, Some("unsure")) => Some(reader::awaited()),
        (_, Some("no-way-to-tell")) => Some(reader::shut(None)),
        _ => None,
    })
}

/// The chat's page, which reads everything itself. The one of `factory` opens
/// with its tab; the page of the site's root has the address of the chat.
async fn page(asked: Asked<'_>, factory: Option<&str>) -> Result<Response, InsideError> {
    let (state, session) = (asked.state, asked.session.as_ref());
    let path = match asked.request.uri().path() {
        "/" => "/chat",
        path => path,
    };
    // The gate found out just now that this person may read this one's pages.
    let (kept_out, plugins) = tokio::join!(
        kept_out(state, session, factory),
        plugin_views(state, session, factory),
    );
    if let Some(refused) = kept_out? {
        return Ok(refused);
    }
    let plugins = plugins?;
    let login = login_of(session);
    let shell = bar_on(state, asked.site, path, person_of(session), &plugins);
    let body = pages::chat(login, Some(&shell));
    Ok(page_under(state, &shell_policy(&shell), body))
}

/// The stream of a window, which is here for as long as it is open. It begins
/// after the last line the browser has, else after the one the page names, else
/// with as many of the last lines as the page asks for, else with the next.
async fn events(asked: Asked<'_>, factory: &str, call: Call) -> Result<Response, InsideError> {
    let query = asked.request.uri().query().unwrap_or("");
    let Some(viewer) = param(query, "viewer").filter(|v| is_viewer(v)) else {
        let why = "viewer is missing or not a viewer id";
        return Ok(refused(StatusCode::BAD_REQUEST, "bad-request", why));
    };
    let last = last_event_id(asked.request.headers());
    let Ok(after) = number(last.or_else(|| param(query, "after"))) else {
        return Ok(no_number("after"));
    };
    let Ok(tail) = param(query, "tail").map(str::parse::<u32>).transpose() else {
        return Ok(no_number("tail"));
    };
    let start = match (after, tail) {
        (Some(line), _) => Some(Start::After(line)),
        (None, tail) => tail.map(|lines| Start::Tail(lines.min(TAIL_MAX))),
    };
    let last = last.and(after).map(|line| line.to_string());
    let call = call.window(viewer);
    let inside = &asked.state.inside;
    let opening = inside.events(factory, start, last.as_deref(), &call);
    let who = noted(asked.request);
    let rules = Rules {
        cut: CUT,
        first_within: Some(FIRST_WAIT),
    };
    handed_on(asked.state, factory, asked.session, &who, opening, rules).await
}

fn last_event_id(headers: &HeaderMap) -> Option<&str> {
    headers.get("last-event-id")?.to_str().ok()
}

/// Whether `id` is one that a page makes for its window.
fn is_viewer(id: &str) -> bool {
    let fits = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'_';
    (1..=64).contains(&id.len()) && id.bytes().all(fits)
}

/// The number of a line in an address, or none. One below the first line
/// stands before all of them.
fn number(named: Option<&str>) -> Result<Option<u64>, ParseIntError> {
    let line = named.map(str::parse::<i64>).transpose()?;
    Ok(line.map(|line| u64::try_from(line).unwrap_or(0)))
}

fn no_number(name: &str) -> Response {
    let why = format!("{name} is not a number");
    refused(StatusCode::BAD_REQUEST, "bad-request", &why)
}
