//! A factory's milestones and releases: the two pages, their data, and what is
//! pressed on the milestones.
//!
//! Before a page or its data the gate has asked who may read the factory's
//! repository. A name that is no factory with milestones, by `hello`, is 404 there,
//! and industry is not asked about it. Before a press nothing is asked: industry
//! says who may, and whether there is such a factory ([`super::press`]).

use std::sync::Arc;

use axum::response::Response;

use tehas_interface_auth::Session;
use tehas_interface_inside::PRESS_BODY_MAX;
use tehas_interface_model::Known;
use tehas_interface_pages::pages;
use tehas_interface_pages::routes::Handler;

use super::data::as_written;
use super::press::{PRESS_TIME, Takes, press};
use super::{
    Asked, InsideError, POLICY, bar, known_beside, not_found_of, ok, page_under, person_of,
    plugin_views, shell_policy, ticket_links,
};
use crate::rights::apart;
use crate::serve::{State, pages_not_served};
use crate::sessions::call_of;
use crate::sites::{Site, address_of};

pub(super) async fn answer(asked: Asked<'_>, binds: Vec<String>) -> Result<Response, InsideError> {
    let state = asked.state;
    let path = asked.request.uri().path();
    let Some(factory) = binds.first() else {
        return Ok(not_found_of(path));
    };
    if matches!(asked.handler, Handler::PressMilestone) {
        return Ok(press_milestone(asked, factory.clone()).await);
    }
    if !state.milestones.contains(factory) {
        return Ok(not_found_of(path));
    }
    let session = asked.session.as_ref();
    let call = call_of(session);
    match asked.handler {
        Handler::MilestonesPage => milestones(state, path, session, factory).await,
        Handler::ReleasesPage => releases(state, path, session, factory).await,
        Handler::MilestonesJson => as_written(state.inside.milestones(factory, &call).await),
        Handler::ReleasesJson => as_written(state.inside.releases(factory, &call).await),
        _ => Ok(pages_not_served()),
    }
}

/// A release, a patch, an epic moved or a milestone dropped, as the page wrote
/// it, with the version it showed.
async fn press_milestone(asked: Asked<'_>, factory: String) -> Response {
    let takes = Takes {
        body: PRESS_BODY_MAX,
        time: PRESS_TIME,
        window: false,
    };
    let of = factory.clone();
    press(asked, &of, takes, |inside, body, call| async move {
        inside.press_milestone(&factory, body, &call).await
    })
    .await
}

/// The Milestones view. Its script draws it from the data beside it.
async fn milestones(
    state: &Arc<State>,
    path: &str,
    session: Option<&Session>,
    factory: &str,
) -> Result<Response, InsideError> {
    // The gate found out just now that this person may read this one.
    let plugins = plugin_views(state, session, Some(factory)).await?;
    let known = known_beside(state, session, &plugins).await?;
    let tickets = tickets_of(state, known, factory);
    let shell = bar(state, path, person_of(session), &plugins);
    Ok(page_under(
        state,
        &shell_policy(&shell),
        pages::milestones(factory, tickets.as_deref(), Some(&shell)),
    ))
}

/// The Releases view, which the factory's dashboard frames and nobody else may.
/// The dashboard has a bar of its own, so this has none, and it names nobody.
async fn releases(
    state: &Arc<State>,
    path: &str,
    session: Option<&Session>,
    factory: &str,
) -> Result<Response, InsideError> {
    let dashboard = Site::Factory {
        factory: factory.to_owned(),
    };
    let Some(dashboard) = address_of(&state.origins, &dashboard) else {
        return Ok(not_found_of(path));
    };
    let framed = format!("frame-ancestors {dashboard}");
    let policy = POLICY.replace("frame-ancestors 'none'", &framed);
    let known = ok(apart(state.inside.known(&call_of(session)).await).0)?;
    let tickets = tickets_of(state, known, factory);
    Ok(page_under(
        state,
        &policy,
        pages::releases(factory, tickets.as_deref(), None),
    ))
}

/// Where the factory's tickets open. Without an answer of which repositories
/// there are, the page is drawn and has no such address.
fn tickets_of(state: &State, known: Option<Known>, factory: &str) -> Option<String> {
    ticket_links(state, &known.unwrap_or_default()).base(factory)
}
