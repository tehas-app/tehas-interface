//! A factory's milestones and releases: the two pages, their data, and what is
//! pressed on the milestones.
//!
//! Before a page or its data the gate has asked who may read the factory's
//! repository. A name that is no factory with milestones, by `hello`, is 404 there,
//! and industry is not asked about it. Before a press nothing is asked: industry
//! says who may, and whether there is such a factory ([`super::press`]).

use std::sync::Arc;

use axum::http::Uri;
use axum::response::Response;

use tehas_interface_auth::Session;
use tehas_interface_inside::PRESS_BODY_MAX;
use tehas_interface_model::Known;
use tehas_interface_pages::pages;
use tehas_interface_pages::routes::Handler;

use super::data::as_written;
use super::front::of_factory;
use super::menu::WITH_MENU;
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
        Handler::ReleasesPage => {
            releases(
                state,
                path,
                session,
                factory,
                with_menu(asked.request.uri()),
            )
            .await
        }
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
    let shell = of_factory(state, &Site::Landing, shell, path, factory, &plugins);
    Ok(page_under(
        state,
        &shell_policy(&shell),
        pages::milestones(factory, tickets.as_deref(), Some(&shell)),
    ))
}

/// Whether the address of the releases asks for them with the menu. The address says it
/// and not the browser, which tells a frame from a page on https and localhost alone.
pub(super) fn with_menu(at: &Uri) -> bool {
    let query = at.query().unwrap_or_default();
    query.split('&').any(|word| word == WITH_MENU)
}

/// The Releases view. At its bare address the factory's dashboard frames it and nobody
/// else may. The dashboard has a bar of its own, so there it has none and names nobody.
/// As a `page` of its own it has the bar, its policy lets the views of that be framed,
/// and nobody at all may frame the page.
async fn releases(
    state: &Arc<State>,
    path: &str,
    session: Option<&Session>,
    factory: &str,
    page: bool,
) -> Result<Response, InsideError> {
    let dashboard = address_of(
        &state.origins,
        &Site::Factory {
            factory: factory.to_owned(),
        },
    );
    if !page && dashboard.is_none() {
        return Ok(not_found_of(path));
    }
    let known = ok(apart(state.inside.known(&call_of(session)).await).0)?;
    let tickets = tickets_of(state, known, factory);
    let shell = if page {
        let plugins = plugin_views(state, session, Some(factory)).await?;
        let shell = bar(state, path, person_of(session), &plugins);
        Some(of_factory(
            state,
            &Site::Landing,
            shell,
            path,
            factory,
            &plugins,
        ))
    } else {
        None
    };
    let policy = match (&shell, dashboard) {
        (None, Some(dashboard)) => {
            let framed = format!("frame-ancestors {dashboard}");
            POLICY.replace("frame-ancestors 'none'", &framed)
        }
        (shell, _) => shell.as_ref().map_or(POLICY.to_owned(), shell_policy),
    };
    Ok(page_under(
        state,
        &policy,
        pages::releases(factory, tickets.as_deref(), shell.as_ref()),
    ))
}

/// Where the factory's tickets open. Without an answer of which repositories
/// there are, the page is drawn and has no such address.
fn tickets_of(state: &State, known: Option<Known>, factory: &str) -> Option<String> {
    ticket_links(state, &known.unwrap_or_default()).base(factory)
}
