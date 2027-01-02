//! The ticket page on each site, its data, its events, and what is pressed on
//! it: an act, or a text for the logbook. The page is drawn without a question
//! to industry, so the program itself says which factory and which number there is
//! no ticket page for. Nothing is asked before a press. Of one the program says
//! which number is none, whatever the factory. Who may press what, and whether there
//! is such a factory, is for industry to say ([`super::press`]).

use axum::http::StatusCode;
use axum::response::Response;

use tehas_interface_inside::ACT_BODY_MAX;
use tehas_interface_model::{ISSUE_MAX, issue_number};
use tehas_interface_pages::pages::{self, TicketHome};
use tehas_interface_pages::routes::Handler;

use super::data::as_written;
use super::front::{bar_on, of_factory};
use super::press::{LOG_TIME, Takes, press};
use super::stream::{Rules, handed_on};
use super::{
    Asked, InsideError, login_of, not_found_of, page_under, person_of, plugin_views, refused,
    shell_policy,
};
use crate::sessions::call_of;
use crate::sites::Site;
use crate::visitor::noted;

/// What the page says when industry sends something of the ticket that the
/// program cannot hand on.
const CUT: &str = "A part of this ticket is too large to be shown here, \
     so this page is not kept up to date any more.";

/// The gate has let the request through: who reads may read what is the
/// factory's, and who presses is signed in. Nobody learns here whether there is
/// such a ticket.
pub(super) async fn answer(asked: Asked<'_>, binds: Vec<String>) -> Result<Response, InsideError> {
    let path = asked.request.uri().path();
    let (factory, number) = match (asked.site, binds.as_slice()) {
        (Site::Host { factory }, [number]) => (factory, number),
        (_, [factory, number]) => (factory, number),
        _ => return Ok(not_found_of(path)),
    };
    let pressed = matches!(asked.handler, Handler::TicketAct);
    // The factories with a chat have ticket pages, and no other.
    if !pressed && !asked.state.factories.contains(factory) {
        return Ok(not_found_of(path));
    }
    let Some(number) = issue_number(number) else {
        let why = format!("the issue number is not a number from 1 to {ISSUE_MAX}");
        return Ok(refused(StatusCode::BAD_REQUEST, "bad-request", &why));
    };
    match asked.handler {
        Handler::TicketJson => data(asked, factory, number).await,
        Handler::TicketEvents => events(asked, factory, number).await,
        Handler::TicketAct => Ok(act(asked, factory.clone(), number).await),
        _ => page(asked, factory, number).await,
    }
}

/// The page's skeleton, which its script fills from the stream.
async fn page(asked: Asked<'_>, factory: &str, number: u64) -> Result<Response, InsideError> {
    let session = asked.session.as_ref();
    let plugins = plugin_views(asked.state, session, Some(factory)).await?;
    let (path, login) = (asked.request.uri().path(), login_of(session));
    let shell = bar_on(asked.state, asked.site, path, person_of(session), &plugins);
    let shell = of_factory(asked.state, asked.site, shell, path, factory, &plugins);
    let home = match asked.site {
        Site::Host { .. } => TicketHome::Host,
        _ => TicketHome::Chat,
    };
    let body = pages::ticket_at(home, factory, number, login, Some(&shell));
    Ok(page_under(asked.state, &shell_policy(&shell), body))
}

async fn data(asked: Asked<'_>, factory: &str, number: u64) -> Result<Response, InsideError> {
    let call = call_of(asked.session.as_ref());
    as_written(asked.state.inside.ticket(factory, number, &call).await)
}

async fn events(asked: Asked<'_>, factory: &str, number: u64) -> Result<Response, InsideError> {
    let call = call_of(asked.session.as_ref());
    let last = asked.request.headers().get("last-event-id");
    let last = last.and_then(|id| id.to_str().ok());
    let inside = &asked.state.inside;
    let opening = inside.ticket_events(factory, number, last, &call);
    let who = noted(asked.request);
    let rules = Rules {
        cut: CUT,
        first_within: None,
    };
    handed_on(asked.state, factory, asked.session, &who, opening, rules).await
}

/// What the page wrote, with the question it showed and the key of a text for
/// the logbook.
async fn act(asked: Asked<'_>, factory: String, number: u64) -> Response {
    let takes = Takes {
        body: ACT_BODY_MAX,
        time: LOG_TIME,
        window: false,
    };
    let of = factory.clone();
    press(asked, &of, takes, |inside, body, call| async move {
        inside.act_on_ticket(&factory, number, body, &call).await
    })
    .await
}
