//! The pages of a people's site (N3a, the design's 1: the pages are
//! Interface's, the state is industry's). What the gate lets through on a
//! site goes by that site's route table ([`dispatch`]). Nine handlers answer
//! from here: the landing page, the room's stub, `usage.json`, the landing's
//! live stream, a factory's page, its usage file, what it holds for a person, its
//! live stream, and the page of a view a plugin opens as a page. The others have files of their own under
//! this one, by family, and those that wait answer 501.
//!
//! Every word a person reads here is the pages crate's, copied from
//! industry: the handlers draw with `pages` and the panels, and the
//! program composes no prose (rule 1, AGENTS.md). What a page is drawn
//! from is what the internal API answers for it (endpoints 2 to 8, the
//! design's 2.4): each read is a call, and a read that does not answer
//! leaves its panel in the state industry's board keeps for a read that
//! has not come — `Unread`, `Unavailable`, the not-read line — and never
//! stops the page (the design's 2.6, rule 4). The one word the program
//! says for itself is the quiet line of a stream industry will not open.
//!
//! The checks a handler keeps are the ones the route table names beside
//! its [`Handler`]: the factory's page, usage and stream answer 404 for a
//! name that is no factory of `known`, plain as industry's `not_found`
//! answers it; the page of a view answers 404 as [`crate::view_page`]
//! says; and a `GET` path no route of the site takes is what
//! industry's otherwise answers it — a page's plain "Not found.", a call
//! path's the same said as a problem (#2093). A method a path does not
//! name is never a route of it, so it is not found too: 404 and never
//! 405, as the table's own page says of industry's otherwise.

mod chat;
mod chat_presses;
mod data;
pub(crate) mod front;
mod menu;
mod plans;
pub(crate) mod press;
mod stream;
mod tickets;

pub(crate) use menu::{is_taken, may_frame};

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::convert::Infallible;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use axum::body::Body;
use axum::extract::Request;
use axum::http::header::{
    CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE, ETAG, HeaderValue, IF_NONE_MATCH,
    X_CONTENT_TYPE_OPTIONS,
};
use axum::http::{Method, StatusCode};
use axum::response::Response;
use bytes::Bytes;
use hyper::body::Frame;
use tokio::sync::mpsc;
use tokio::time::{Instant, Interval, MissedTickBehavior};

use tehas_interface_auth::places::Who;
use tehas_interface_auth::{Person, Reads, Session};
use tehas_interface_inside::{Call, Error as InsideError, Live, UsageRead};
use tehas_interface_model::activity::Kept as ActivityKept;
use tehas_interface_model::reading::Reading;
use tehas_interface_model::seen::{SEEN_EVENT, Seen, SeenData};
use tehas_interface_model::usage::{Book, LiveLine, Usage};
use tehas_interface_model::{Known, TicketLinks};
use tehas_interface_pages::routes::{Handler, Route, Site as PagesSite, core_routes};
use tehas_interface_pages::{activity_panel, pages, usage};
use tehas_interface_routes::{Audience, Table, build};
use tehas_interface_server::{names_tag, tag_of};
// N5: the views, in the program. The bar frames the plugin views the
// views crate reads of the vouched copies, and the view site's own
// `frame-src` is the views crate's `scope` — the one way the versioned
// path of a plugin is made, held by the crate that serves it.
use tehas_interface_views::annex_view;
use tehas_interface_views::view_lists::PluginView;

use crate::door::no_stream;
use crate::looks::{self, Asker};
use crate::reader::{May, awaited, may_read_on};
use crate::rights::{Readable, Rights, apart};
use crate::serve::State;
use crate::sessions::call_of;
use crate::sites::{Site, address_of};
use crate::view_page::page_links;
use crate::views::Read;
use crate::visitor::noted;

/// How long a live stream may go without a line of the gate before the
/// comment that keeps a proxy from closing it (industry's `STREAM_TICK`).
const STREAM_TICK: Duration = Duration::from_secs(15);

/// How soon a live stream that has no numbers yet reads them again.
const NUMBERS_TICK: Duration = Duration::from_secs(5);

/// A page: no script, style, connection or form target but the site's
/// own, and no frame (industry's `POLICY`, copied whole).
pub(crate) const POLICY: &str = "default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self'; \
     font-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'none'; \
     form-action 'self'; frame-ancestors 'none'";

/// One request that the gate let through, for the file that answers it.
struct Asked<'a> {
    state: &'a Arc<State>,
    site: &'a Site,
    handler: Handler,
    session: Option<Session>,
    /// Whole, so that a page can read the query and a press the body.
    request: &'a mut Request,
}

impl<'a> Asked<'a> {
    fn of(
        state: &'a Arc<State>,
        site: &'a Site,
        handler: Handler,
        session: Option<Session>,
        request: &'a mut Request,
    ) -> Asked<'a> {
        Asked {
            state,
            site,
            handler,
            session,
            request,
        }
    }
}

/// One people's site: the routes a request can find, and the handlers
/// beside them. [`build`] orders the table; the handlers ride beside the
/// registrations the table answers with.
struct SiteTable {
    table: Table,
    routes: Vec<Route>,
}

impl SiteTable {
    fn of(site: PagesSite) -> SiteTable {
        let routes = core_routes(site);
        let table = build(routes.iter().map(|r| r.registration.clone()))
            .expect("the core's routes are whole, as their tests hold");
        SiteTable { table, routes }
    }

    /// The route that answers, with what each name in its prefix stands for.
    fn find<'a>(
        &'a self,
        method: &str,
        path: &'a str,
    ) -> Option<(&'a Route, Vec<(&'a str, &'a str)>)> {
        let found = self.table.find(method, path)?;
        let mut routes = self.routes.iter();
        let route = routes.find(|r| &r.registration == found.route)?;
        Some((route, found.binds))
    }
}

/// The routes and handlers of the people's sites, made once at the start.
pub(crate) struct Tables {
    landing: SiteTable,
    chat: SiteTable,
    host: SiteTable,
}

/// A request for what follows a factory's repository.
pub(crate) struct Follows {
    /// The factory, as the path names it, or the host on a host site.
    pub(crate) factory: String,
    /// Whether it wants a signed-in person, public or not.
    pub(crate) wants_person: bool,
}

impl Tables {
    pub(crate) fn build() -> Tables {
        Tables {
            landing: SiteTable::of(PagesSite::Landing),
            chat: SiteTable::of(PagesSite::Chat),
            host: SiteTable::of(PagesSite::Host),
        }
    }

    /// The table of `site`, and None for a site with no pages of a person's.
    fn of(&self, site: &Site) -> Option<&SiteTable> {
        match site {
            Site::Landing => Some(&self.landing),
            Site::Chat => Some(&self.chat),
            Site::Host { .. } => Some(&self.host),
            Site::Factory { .. } | Site::AnnexView { .. } => None,
        }
    }

    /// Whether the request is for what follows a repository, by the site's
    /// route table alone. A method or a path that no such route takes is not,
    /// `HEAD` among them.
    pub(crate) fn follows(&self, site: &Site, method: &str, path: &str) -> Option<Follows> {
        let of_host = match site {
            Site::Host { factory } => Some(factory.as_str()),
            _ => None,
        };
        let (route, binds) = self.of(site)?.find(method, path)?;
        if !route.follows_repository() {
            return None;
        }
        let named = binds.iter().find(|(name, _)| *name == "factory");
        let factory = of_host.or(named.map(|(_, factory)| *factory));
        Some(Follows {
            factory: factory.unwrap_or_default().to_owned(),
            wants_person: route.wants_person(),
        })
    }

    /// Where whoever has to sign in first for `request` comes back to. The page of a
    /// view keeps its query, which names the factory it opens for. The releases keep the
    /// one word that asks for them with the menu ([`plans::with_menu`]). Every other
    /// address comes back as its path alone.
    pub(crate) fn way_back<'r>(&self, site: &Site, request: &'r Request) -> Cow<'r, str> {
        let uri = request.uri();
        let route = self.of(site).and_then(|t| t.find("GET", uri.path()));
        match (route.map(|(route, _)| route.handler), uri.path_and_query()) {
            (Some(Handler::ViewPage), Some(whole)) => whole.as_str().into(),
            (Some(Handler::ReleasesPage), _) if plans::with_menu(uri) => {
                format!("{}?{}", uri.path(), menu::WITH_MENU).into()
            }
            _ => uri.path().into(),
        }
    }

    /// Whether the request is for a route that takes a person's press: one that does
    /// more than read, and is not open to anybody as Sign out is.
    pub(crate) fn takes_press(&self, site: &Site, request: &Request) -> bool {
        let method = request.method();
        let writes = !matches!(*method, Method::GET | Method::HEAD);
        let table = self.of(site).filter(|_| writes);
        let route = table.and_then(|table| table.find(method.as_str(), request.uri().path()));
        route.is_some_and(|(route, _)| route.registration.audience != Audience::Public)
    }
}

/// What a site's pages answer of a request the gate has let through, by the
/// site's own table. The handlers of the landing and of one factory's tokens
/// are here, and each other family of pages has a file of its own, which says
/// itself which of its handlers wait with the 501. A path no route of the site
/// takes is not found, plain for a page and a problem for a call path.
pub(crate) async fn dispatch(
    state: &Arc<State>,
    site: &Site,
    session: Option<Session>,
    // Whole, not by reference: an answer of a person's call that says the
    // credential is gone ends the login and asks the gate again with the
    // cookies as they came, and axum's body is not `Sync` — the request
    // must be owned to ride an await.
    mut request: Request,
) -> Response {
    let path = request.uri().path().to_owned();
    let method = request.method().as_str().to_owned();
    let table = state.tables.of(site);
    let Some((route, binds)) = table.and_then(|table| table.find(&method, &path)) else {
        // No route of the site takes this method and this path: the
        // otherwise, which for industry is never a 405 (the table page's
        // rule, held above) and answers as nothing names this way.
        return not_found_of(&path);
    };
    let handler = route.handler;
    let binds: Vec<String> = binds.iter().map(|(_, bound)| (*bound).to_owned()).collect();
    let headers = request.headers();
    let if_none_match = headers.get(IF_NONE_MATCH).cloned();
    let last_event_id = headers
        .get("last-event-id")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let person = session.as_ref().map(|s| s.person.clone());
    let personal = person.is_some();
    let who = noted(&request);
    let answer = match handler {
        Handler::Landing => landing(state, &path, session.as_ref()).await,
        Handler::Room => room(state, &path, session.as_ref()).await,
        Handler::UsageJson => usage_json(state, session.as_ref()).await,
        Handler::LandingLive => live_stream(state, None, last_event_id, session, &who).await,
        Handler::FactoryPage => factory_page(state, &path, session.as_ref(), binds).await,
        Handler::FactoryUsage => factory_usage(state, session.as_ref(), binds).await,
        Handler::FactoryHeld => factory_held(state, session.as_ref(), binds).await,
        Handler::FactoryLive => factory_live(state, last_event_id, binds, session, &who).await,
        Handler::ViewPage => {
            let [part, view] = binds.as_slice() else {
                return not_found();
            };
            let query = request.uri().query().unwrap_or("");
            let session = session.as_ref();
            crate::view_page::view_page(state, part, view, query, session).await
        }
        // The other pages, a line for each file that answers some. A handler
        // the table gains is named here too, or this does not compile.
        Handler::ShellSignin | Handler::ChatRedirect => {
            front::answer(
                Asked::of(state, site, handler, session, &mut request),
                binds,
            )
            .await
        }
        Handler::MilestonesPage
        | Handler::MilestonesJson
        | Handler::PressMilestone
        | Handler::ReleasesPage
        | Handler::ReleasesJson => {
            plans::answer(
                Asked::of(state, site, handler, session, &mut request),
                binds,
            )
            .await
        }
        Handler::ShellTicketPage
        | Handler::ChatTicketPage
        | Handler::HostTicketPage
        | Handler::TicketJson
        | Handler::TicketEvents
        | Handler::TicketAct => {
            tickets::answer(
                Asked::of(state, site, handler, session, &mut request),
                binds,
            )
            .await
        }
        Handler::ChatPage
        | Handler::Factories
        | Handler::Lines
        | Handler::Events
        | Handler::Queue
        | Handler::Waits => {
            chat::answer(
                Asked::of(state, site, handler, session, &mut request),
                binds,
            )
            .await
        }
        Handler::MoveQueue | Handler::PressWait | Handler::Say | Handler::Control => {
            chat_presses::answer(
                Asked::of(state, site, handler, session, &mut request),
                binds,
            )
            .await
        }
        // What the listener answers before the gate: its health, the calls of
        // programs, which it refuses, and the sign-in's own routes.
        Handler::Health
        | Handler::PostMessage
        | Handler::MessageAnswer
        | Handler::AuthSignin
        | Handler::AuthCallback
        | Handler::AuthSignout
        | Handler::AuthPass
        | Handler::AuthTake
        | Handler::AuthFrame
        | Handler::AuthOther => return not_found_of(&path),
    };
    match answer {
        // The provider no longer takes this person's credential: the
        // person's sessions up to this sign-in, or its own alone, end everywhere
        // at once (the design's 2.6), and what the person meets is what the site answers
        // for nobody now.
        Err(InsideError::SignedOut { .. }) => {
            crate::serve::ended(state, site, person.as_ref(), &request)
        }
        answer => {
            // Industry may have been slow, and the person signed out meanwhile.
            let over = person.and_then(|_| crate::serve::signed_out_since(state, site, &request));
            match (over, answer) {
                (Some(nobodys), _) => nobodys,
                (None, Ok(answer)) if personal => of_one(answer),
                (None, Ok(answer)) => unless_held(if_none_match.as_ref(), answer),
                // A read that has no other word to say is the one quiet line.
                (None, Err(_)) => crate::serve::quiet_line(),
            }
        }
    }
}

/// The landing page, drawn from the calls as industry draws it from its
/// board (its `App::landing`): the status, the known factories, the token
/// panel, millwright's activity, and the line's record. Each answer is made for
/// the person, so it has the factories that they may read and names no other.
async fn landing(
    state: &Arc<State>,
    path: &str,
    session: Option<&Session>,
) -> Result<Response, InsideError> {
    let call = call_of(session);
    let now = (state.now)();
    let (status, use_read, activity, line, plugins) = tokio::join!(
        state.inside.status(&call),
        state.inside.usage(&call),
        state.inside.activity(&call),
        state.inside.line(&call),
        plugin_views(state, session, None),
    );
    let (status, by_status) = apart(status);
    let (use_read, by_usage) = apart(use_read);
    let (activity, by_activity) = apart(activity);
    let (line, by_line) = apart(line);
    let mut plugins = plugins?;
    plugins.also([by_status, by_usage, by_activity, by_line]);
    let status = ok(status)?;
    let known = plugins.readable.known.clone().unwrap_or_default();
    let links = ticket_links(state, &known);
    let activity = match activity {
        Ok(read) => ActivityKept {
            acts: read.last,
            failed: read.failed.map(|f| activity_panel::why(f.kind).to_owned()),
        },
        Err(out @ InsideError::SignedOut { .. }) => return Err(out),
        Err(why) => ActivityKept {
            acts: None,
            failed: Some(crate::views::kind(&why)),
        },
    };
    // Who may read no factory has no panel of what factories did.
    let none = plugins.readable.known.is_some() && known.factories.is_empty();
    let activity = if none {
        String::new()
    } else {
        activity_panel::section(&activity, &known.factories, &links, now)
    };
    let (_read, usage_body) = usage_draw(state, use_read, usage::section)?;
    let line = ok(line)?;
    let shell = bar(state, path, person_of(session), &plugins);
    let policy = shell_policy(&shell);
    let chats = state.factories.iter().filter(|f| plugins.may_name(f));
    let chats: Vec<String> = chats.cloned().collect();
    let opts = pages::Landing {
        now,
        domain: address_of(&state.origins, &Site::Landing).and_then(domain_of),
        usage: usage_body,
        activity,
        line,
        annexes: crate::view_page::row_links(state, &plugins),
        shell: Some(shell),
    };
    Ok(page_under(
        state,
        &policy,
        // The chat links are the factories with a chat, as industry's
        // board's tabs are, not every known one.
        pages::landing(status.as_ref(), &known, &chats, &opts),
    ))
}

/// The room's stub (industry's `h_room`): the shell over the pages
/// crate's stub page, which is plain and not available until the view of
/// #2103 replaces it.
async fn room(
    state: &Arc<State>,
    path: &str,
    session: Option<&Session>,
) -> Result<Response, InsideError> {
    let plugins = plugin_views(state, session, None).await?;
    let shell = bar(state, path, person_of(session), &plugins);
    Ok(page_under(
        state,
        &shell_policy(&shell),
        pages::room(Some(&shell)),
    ))
}

/// What `/usage.json` answers (industry's `usage_json`): when the gate's
/// answer was made and how long ago it was read, and the panel drawn from
/// it, which the page swaps in. The age is the one industry's answer names,
/// nil where it names none; and none of the answer's rows ride, as none may
/// (#1132). Beside them it says by which rights the panel was made, so that a page
/// drawn by others is drawn anew.
async fn usage_json(
    state: &Arc<State>,
    session: Option<&Session>,
) -> Result<Response, InsideError> {
    let (read, seen) = apart(state.inside.usage(&call_of(session)).await);
    let (read, body) = usage_draw(state, read, usage::body)?;
    let mut out = serde_json::Map::new();
    let last = read.as_ref().and_then(|read| read.last.as_ref());
    if let Some(last) = last {
        let a = last.usage.answer();
        out.insert("at".to_owned(), serde_json::json!(a.at));
        out.insert("live_at".to_owned(), serde_json::json!(a.live_at));
        out.insert("behind_bytes".to_owned(), serde_json::json!(a.behind_bytes));
        out.insert("unreadable".to_owned(), serde_json::json!(a.unreadable));
    }
    // The age of the read the file answers with, and nothing at all where
    // there is no read, as industry's file gives it (`kept.map(|(_, age)| age)`), not a zero that claims one.
    out.insert(
        "age_seconds".to_owned(),
        serde_json::json!(read.as_ref().filter(|r| r.last.is_some()).and_then(age)),
    );
    out.insert("panel".to_owned(), serde_json::json!(body));
    out.insert("seen".to_owned(), serde_json::json!(seen));
    Ok(json_answer(&serde_json::Value::Object(out)))
}

/// A factory's page (industry's `factory_page`): 404 for a name the
/// settings have no factory for, and else its own page — the usage
/// narrowed to it, and the link to its milestones when `hello` names it
/// among the factories that have them.
async fn factory_page(
    state: &Arc<State>,
    path: &str,
    session: Option<&Session>,
    binds: Vec<String>,
) -> Result<Response, InsideError> {
    let Some(name) = binds.into_iter().next() else {
        return Ok(not_found());
    };
    // The gate found out just now that this person may read this one, or that it
    // is none.
    let plugins = plugin_views(state, session, Some(&name)).await?;
    let known = known_beside(state, session, &plugins).await?;
    match is_factory(known, plugins.readable.may_miss(), session, &name)? {
        Named::One => {}
        Named::None => return Ok(not_found()),
        Named::Awaited => return Ok(awaited()),
    }
    let read = apart(state.inside.usage(&call_of(session)).await).0;
    let section = factory_draw(state, &name, read, usage::section)?;
    let shell = bar(state, path, person_of(session), &plugins);
    let shell = front::of_factory(state, &Site::Landing, shell, path, &name, &plugins);
    Ok(page_under(
        state,
        &shell_policy(&shell),
        pages::factory(&name, &section, Some(&shell)),
    ))
}

/// What a factory's page polls (industry's `factory_usage`): the panel's
/// body, and no rows — the page already holds the section, and its script
/// swaps the block inside it.
async fn factory_usage(
    state: &Arc<State>,
    session: Option<&Session>,
    binds: Vec<String>,
) -> Result<Response, InsideError> {
    let Some(name) = binds.into_iter().next() else {
        return Ok(not_found_problem());
    };
    match asks_of_factory(state, session, &name).await? {
        Named::One => {}
        Named::None => return Ok(not_found_problem()),
        Named::Awaited => return Ok(awaited()),
    }
    let read = apart(state.inside.usage(&call_of(session)).await).0;
    let body = factory_draw(state, &name, read, usage::body)?;
    Ok(json_answer(&serde_json::json!({ "panel": body })))
}

/// What the factory holds for a person, as industry wrote it, for the script of
/// the factory's page. Industry says who is told; its refusal and its doubt go on
/// as they are.
async fn factory_held(
    state: &Arc<State>,
    session: Option<&Session>,
    binds: Vec<String>,
) -> Result<Response, InsideError> {
    let Some(name) = binds.into_iter().next() else {
        return Ok(not_found_problem());
    };
    match asks_of_factory(state, session, &name).await? {
        Named::One => {}
        Named::None => return Ok(not_found_problem()),
        Named::Awaited => return Ok(awaited()),
    }
    data::as_written(state.inside.held(&name, &call_of(session)).await)
}

/// The landing's live stream, and a factory's (industry's `live_stream`):
/// the blocks of requests in flight and tokens per second each time a
/// line of the gate's `live --json` comes, and a comment when none has
/// for a while, so a proxy does not close a quiet stream. A stream
/// industry will not open is the one quiet line, said before any header
/// of a stream goes out. It has a place among the streams until it ends.
async fn live_stream(
    state: &Arc<State>,
    factory: Option<String>,
    last_event_id: Option<String>,
    session: Option<Session>,
    who: &Who,
) -> Result<Response, InsideError> {
    let place = match state.door.stream(person_of(session.as_ref()), who) {
        Ok(place) => place,
        Err(full) => return Ok(no_stream(full, session.is_some())),
    };
    let call = call_of(session.as_ref());
    let live = state
        .inside
        .live(factory.as_deref(), last_event_id.as_deref(), &call)
        .await?;
    // The blocks of a second say no age, so the stream keeps the numbers
    // alone, with the line they came with.
    let (numbers, seen) = apart(state.inside.usage(&call).await);
    let numbers = ok(numbers)?.and_then(|read| read.last);
    let numbers = numbers.zip(seen);
    let (tx, rx) = mpsc::channel(4);
    let to_page = tx.clone();
    let task = live_task(Arc::clone(state), factory, live, tx, numbers, session);
    // Free again when the stream ends, whoever ends it.
    tokio::spawn(stream::in_place(place, to_page, task));
    let mut answer = Response::new(Body::new(Sse(rx)));
    let h = answer.headers_mut();
    h.insert(CONTENT_TYPE, HeaderValue::from_static("text/event-stream"));
    h.insert(CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    Ok(answer)
}

/// A factory's stream: 404, plain, for a name that is no factory
/// (industry's dispatch arm held the check beside the stream, and the
/// table names it beside [`Handler::FactoryLive`]).
async fn factory_live(
    state: &Arc<State>,
    last_event_id: Option<String>,
    binds: Vec<String>,
    session: Option<Session>,
    who: &Who,
) -> Result<Response, InsideError> {
    let Some(name) = binds.into_iter().next() else {
        return Ok(not_found());
    };
    match asks_of_factory(state, session.as_ref(), &name).await? {
        Named::One => {}
        Named::None => return Ok(not_found()),
        Named::Awaited => return Ok(awaited()),
    }
    live_stream(state, Some(name), last_event_id, session, who).await
}

/// The last word of a stream of seconds whose next line is too long.
const SECONDS_CUT: &str = "The newest numbers are too large to send.";

/// The stream's task, industry's own shape: the first block at once, then
/// one per line of the gate, a comment per quiet tick, and an end when
/// the window goes, the stream does, the session, or the right to read what is
/// the factory's. A slow page skips a second rather than holding the rest. The
/// numbers are the read the stream holds: the usage read at the open and again
/// [`STREAM_TICK`] after each, or [`NUMBERS_TICK`] while there is none, and the
/// last line of the gate that read.
///
/// Whether the window or the session has gone is watched beside all of it, so
/// that a slow answer of industry's holds no stream open. An ended session ends
/// it at the next look, five seconds later at the most. The right to read is
/// asked for as often, and an answer that does not come within the ten seconds
/// of its call is none. So the stream ends 15 seconds at the most after industry
/// stops saying yes, or 20 when a slow yes was under way. A stream that begins has
/// the gate's yes first, then three reads, each with its wait for a place, and
/// then its first look. Industry itself may say yes from what it kept, for up to
/// five minutes.
async fn live_task(
    state: Arc<State>,
    factory: Option<String>,
    live: Live,
    tx: mpsc::Sender<Bytes>,
    numbers: Option<(UsageRead, Seen)>,
    session: Option<Session>,
) {
    // The stream ends with the session it was opened in, and has nothing to
    // say when that ended before it began. A factory's may have been opened by
    // nobody signed in, and the landing's never. Without the sign-in, as in a
    // test of the pages alone, nobody has a session.
    let over = || {
        let seats = state.seats.as_ref();
        seats.is_some_and(|seats| match &session {
            Some(session) => !seats.alive(session),
            None => factory.is_none(),
        })
    };
    // A right that was taken away, or that nobody can say any more, ends it
    // too. The landing's follows no repository. It asks about the first factory
    // there is, and ends only when the sign-in is over.
    let first = state.factories.first();
    let asks = factory.as_ref().or(first);
    let (of, on, me) = (factory.as_deref(), session.as_ref(), &state);
    let shut = |at| async move {
        match (of, on, asks) {
            _ if me.seats.is_none() => false,
            (Some(factory), session, _) => may_read_on(me, session, factory, at).await != May::Read,
            (None, Some(session), Some(first)) => signed_out(me, session, first, at).await,
            _ => false,
        }
    };
    let who = Asker::of(
        session.as_ref().map(|s| &s.person),
        asks.map(String::as_str),
    );
    let call = call_of(session.as_ref());
    let blocks = live_blocks(&state, factory.as_deref(), live, &tx, numbers, &call, &over);
    watched(state.looks.ticks(&who), &tx, &over, shut, blocks).await;
}

/// Whether the provider no longer takes the sign-in of `session`, by what
/// industry says of it about `factory`. Their sessions end then.
async fn signed_out(state: &Arc<State>, session: &Session, factory: &str, at: Instant) -> bool {
    let reads = looks::reads(state, Some(&session.person), factory, at).await;
    let out = reads == Reads::SignedOut;
    if let (true, Some(seats)) = (out, &state.seats) {
        seats.end_login(&session.person);
    }
    out
}

/// Runs `sends`, what a live stream sends into `tx`, until it is done, the
/// browser has gone, or a look finds that the session is `over` or the right to
/// read is `shut`. The looks at the right are at `ticks`, and `shut` hears which
/// one it is asked for.
///
/// The two looks are beside each other: the one at the session waits for no
/// answer.
pub(crate) async fn watched<F: Future<Output = bool>>(
    mut ticks: Interval,
    tx: &mpsc::Sender<Bytes>,
    over: impl Fn() -> bool,
    shut: impl Fn(Instant) -> F,
    sends: impl Future<Output = ()>,
) {
    let ended = async {
        let mut check = tokio::time::interval(looks::EVERY);
        check.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            check.tick().await;
            if over() {
                return;
            }
        }
    };
    let lost = async {
        loop {
            let at = ticks.tick().await;
            if shut(at).await {
                return;
            }
        }
    };
    tokio::select! {
        // Asked first, so that a stream whose session is over says nothing.
        biased;
        () = tx.closed() => {}
        () = ended => {}
        () = lost => {}
        () = sends => {}
    }
}

/// What [`live_task`] sends. The stream of all factories says by which rights its
/// numbers are, first of all and whenever that changes. What was made by other
/// rights is dropped then: a second goes out again once the numbers are read anew.
async fn live_blocks(
    state: &State,
    factory: Option<&str>,
    mut live: Live,
    tx: &mpsc::Sender<Bytes>,
    numbers: Option<(UsageRead, Seen)>,
    call: &Call,
    over: &impl Fn() -> bool,
) {
    let (mut numbers, mut held, mut by) = match numbers {
        Some((read, seen)) => (Some((read.usage, read.colours)), read.live, Some(seen)),
        None => (None, None, None),
    };
    // Read beside the lines, so that a slow answer holds no second back.
    let read_in = |after: Duration| async move {
        tokio::time::sleep(after).await;
        apart(state.inside.usage(call).await)
    };
    let read_again = |has: bool| read_in(if has { STREAM_TICK } else { NUMBERS_TICK });
    let mut fresh = std::pin::pin!(read_again(numbers.is_some()));
    let send = |tx: &mpsc::Sender<Bytes>, block: Option<(String, String)>| {
        let tx = tx.clone();
        async move {
            let b = match block {
                Some((flight, graph)) => event(
                    "second",
                    None,
                    &serde_json::json!({ "flight": flight, "html": graph }),
                ),
                None => Bytes::from_static(b": keep\n\n"),
            };
            tx.send(b).await.is_ok()
        }
    };
    if !send(tx, second_block(state, factory, &numbers, held.as_ref())).await {
        return;
    }
    let mut quiet_until = tokio::time::Instant::now() + STREAM_TICK;
    loop {
        let next = tokio::select! {
            // The numbers fresh again for the second the next line brings.
            // A read that fails keeps the last one, as the board always has
            // its last: one lost answer does not empty the numbers of every
            // following block.
            (read, seen) = &mut fresh => {
                if let Ok(Reading { last: Some(last), .. }) = read {
                    numbers = Some((last.usage, last.colours));
                    held = held.or(last.live);
                    by = seen;
                }
                fresh.set(read_again(numbers.is_some()));
                continue;
            }
            next = tokio::time::timeout_at(quiet_until, live.next()) => next,
        };
        let block = match next {
            // A tick with no line: the keep comment.
            Err(_) => None,
            // The stream died, or industry ended it: the page keeps
            // what it was shown, and the body ends with it. When it would be
            // the same the next time, the page hears so and does not ask again.
            Ok(Err(why)) => {
                if let Some(last) = stream::last_word(&why, SECONDS_CUT) {
                    let _ = tx.send(last).await;
                }
                return;
            }
            Ok(Ok(None)) => return,
            Ok(Ok(Some(said))) if factory.is_none() && said.event == SEEN_EVENT => {
                // One that does not read says no rights, and nothing is by them.
                let now = serde_json::from_str::<SeenData>(&said.data).ok();
                if now.is_none() || now.as_ref().map(|now| &now.seen) != by.as_ref() {
                    (numbers, held, by) = (None, None, None);
                    fresh.set(read_in(Duration::ZERO));
                }
                let Some(now) = now else { continue };
                let words = serde_json::json!(now);
                if over() || tx.send(event(SEEN_EVENT, None, &words)).await.is_err() {
                    return;
                }
                continue;
            }
            Ok(Ok(Some(line))) => {
                if let Ok(read) = line.line() {
                    held = Some(read);
                }
                second_block(state, factory, &numbers, held.as_ref())
            }
        };
        quiet_until = tokio::time::Instant::now() + STREAM_TICK;
        // A slow page skips a second rather than holding the rest.
        if tx.capacity() == 0 {
            continue;
        }
        if over() || !send(tx, block).await {
            return;
        }
    }
}

/// The blocks that move each second (industry's `second_block`): requests
/// in flight and the graph, of the numbers the stream holds and the last
/// line that read, in the colours that came with the numbers. No numbers is no
/// block, and the comment stands for it.
fn second_block(
    state: &State,
    factory: Option<&str>,
    numbers: &Option<(Usage, Option<Book>)>,
    held: Option<&LiveLine>,
) -> Option<(String, String)> {
    let (read, colours) = numbers.as_ref()?;
    let mut book = colours.clone().unwrap_or_else(|| state.colours());
    match factory {
        None => usage::live_parts(&usage::Panel::Read {
            usage: read,
            book: &book,
            age: 0,
            failed: false,
            live: held,
        }),
        Some(f) => {
            let narrowed = read.narrow(f);
            usage::keep_colours(&mut book, &narrowed);
            let live = held.map(|l| usage::live_of(l, f));
            usage::live_parts(&usage::Panel::Read {
                usage: &narrowed,
                book: &book,
                age: 0,
                failed: false,
                live: live.as_ref(),
            })
        }
    }
}

/// What industry has of the token use, or None when it does not answer.
type UsageReading = Option<Reading<UsageRead>>;

/// The panel of the whole industry (industry's `usage_view`), drawn at
/// once by `then` — `usage::section` for a page, `usage::body` for the
/// polled file — with the read handed back beside it, which is what
/// `/usage.json` names. The colours are industry's, and the program keeps some of
/// its own only for an industry that sends none. A read that says the credential is
/// gone says so.
fn usage_draw<T>(
    state: &State,
    read: Result<Reading<UsageRead>, InsideError>,
    then: impl FnOnce(&usage::Panel<'_>) -> T,
) -> Result<(UsageReading, T), InsideError> {
    let read = ok(read)?;
    let drawn = match read.as_ref().and_then(|r| Some((r, r.last.as_ref()?))) {
        Some((read, last)) => {
            let sent = last.colours.clone();
            then(&usage::Panel::Read {
                usage: &last.usage,
                book: &sent.unwrap_or_else(|| state.keep_colours(&last.usage)),
                age: age(read).unwrap_or(usage::UNKNOWN_AGE),
                failed: read.failed.is_some(),
                live: last.live.as_ref(),
            })
        }
        None => then(&nothing_read(read.as_ref())),
    };
    Ok((read, drawn))
}

/// `then`, on the panel of `factory` alone (industry's `factory_view`):
/// the kept answer narrowed, with a copy of the colours so a model looks
/// as it does on the landing page and a factory with few models never
/// gets `other`, and nothing stored. If the narrowed answer does not read
/// it is not available: the whole answer is never the way out.
fn factory_draw<T>(
    state: &State,
    factory: &str,
    read: Result<Reading<UsageRead>, InsideError>,
    then: impl FnOnce(&usage::Panel<'_>) -> T,
) -> Result<T, InsideError> {
    let read = ok(read)?;
    let Some((read, last)) = read.as_ref().and_then(|r| Some((r, r.last.as_ref()?))) else {
        return Ok(then(&nothing_read(read.as_ref())));
    };
    // A copy of industry's book, or of the kept one, coloured for the narrowed read
    // and no more: what a factory's page shows never writes
    // back, as industry's `factory_view` keeps nothing.
    let sent = last.colours.clone();
    let mut book = sent.unwrap_or_else(|| state.colours());
    let narrowed = last.usage.narrow(factory);
    usage::keep_colours(&mut book, &narrowed);
    let live = last.live.as_ref().map(|l| usage::live_of(l, factory));
    Ok(then(&usage::Panel::Read {
        usage: &narrowed,
        book: &book,
        age: age(read).unwrap_or(usage::UNKNOWN_AGE),
        failed: read.failed.is_some(),
        live: live.as_ref(),
    }))
}

/// The panel with no numbers to show: `Unread` when industry says that the
/// gate was not asked yet, and else `Unavailable`, the state of a board that
/// asked and got no answer.
fn nothing_read(read: Option<&Reading<UsageRead>>) -> usage::Panel<'static> {
    match read {
        Some(read) if read.failed.is_none() => usage::Panel::Unread,
        _ => usage::Panel::Unavailable,
    }
}

/// How long ago industry read the answer, in seconds: what the panel says of
/// it. None when the answer does not say, or says what is no age.
fn age<T>(read: &Reading<T>) -> Option<i64> {
    read.age.and_then(|s| i64::try_from(s).ok())
}

/// Where a page's tickets link: the shell's ticket page on the landing
/// site, with the known repositories (industry builds the same from its
/// sign-in's sites and its board).
fn ticket_links(state: &State, known: &Known) -> TicketLinks {
    TicketLinks {
        landing: state.landing.clone(),
        repos: known.repos.clone(),
    }
}

/// The plugin views the bar may frame now (N5, #2528): the views of the
/// vouched copies, read through the views crate over the program's
/// `Registry` and `Vouched` — endpoint 30 read at this moment, the pin
/// with it, never kept from the start. The bar draws views for a person
/// only, and never on the sign-in's own page (the views crate's rule,
/// held at the caller as industry holds it); nobody is none, and an
/// industry that does not answer the annexes is none too — the page
/// draws without frames, never stopped by a read that did not come
/// (the design's 2.6, rule 4). The keeper says each fault once.
///
/// With them come the factories that the person may read (endpoint 5), read at
/// the same time, for the bar names no other; `already` is the one the gate has
/// let them read.
pub(crate) async fn plugin_views(
    state: &Arc<State>,
    session: Option<&Session>,
    already: Option<&str>,
) -> Result<Plugins, InsideError> {
    let Some(session) = session else {
        return Ok(Plugins {
            read: Read::new(Default::default()),
            unread: false,
            views: Vec::new(),
            readable: Readable::default(),
            already: None,
            rights: Rights::default(),
        });
    };
    let call = call_of(Some(session));
    let read = crate::views::asked_for_page(state, &call);
    let (read, known) = tokio::join!(read, state.inside.known(&call));
    let (known, seen) = apart(known);
    let known = ok(known)?;
    let read = read?;
    let unread = read.is_none();
    let read = read.unwrap_or_else(|| Read::new(Default::default()));
    let copies = crate::views::Copies::new(&state.copies, &read);
    let views = state.views.plugin_views(&read, &copies);
    let mut plugins = Plugins {
        read,
        unread,
        views,
        readable: Readable { known, seen },
        already: already.map(str::to_owned),
        rights: Rights::default(),
    };
    plugins.also([]);
    Ok(plugins)
}

/// The plugin views a page's bar is drawn from, and the read of the annexes
/// they came of, so one page asks one answer of both.
pub(crate) struct Plugins {
    pub(crate) read: Read,
    /// Whether that read had no answer, so that it says nothing of any view.
    pub(crate) unread: bool,
    pub(crate) views: Vec<PluginView>,
    /// The factories that the person may read.
    pub(crate) readable: Readable,
    /// The one of the page, when they may read it: it is named also where the
    /// others are not known.
    already: Option<String>,
    /// By which rights the page is drawn.
    rights: Rights,
}

impl Plugins {
    /// Whether the page may name factory `f` to its person.
    pub(crate) fn may_name(&self, f: &str) -> bool {
        self.already.as_deref() == Some(f) || self.readable.has(f)
    }

    /// The page is drawn from `others` too.
    fn also<const N: usize>(&mut self, others: [Option<Seen>; N]) {
        let both = [self.readable.seen.clone(), self.read.seen.clone()];
        let known = self.readable.known.is_some();
        self.rights = Rights::of(known, both.into_iter().chain(others));
    }
}

/// Whom a page is drawn for.
pub(crate) fn login_of(session: Option<&Session>) -> Option<&str> {
    session.map(|s| s.person.login.as_str())
}

/// Who is signed in, if anybody.
pub(crate) fn person_of(session: Option<&Session>) -> Option<&Person> {
    session.map(|s| &s.person)
}

/// The shell's bar of the page at `path`, with the menu [`menu::entries`] makes. A
/// view its manifest opens as a page is linked and not framed ([`page_links`]). It
/// names `person`, who is signed in, and the number of their account.
pub(crate) fn bar(
    state: &State,
    path: &str,
    person: Option<&Person>,
    plugins: &Plugins,
) -> pages::Shell {
    let login = person.map(|p| p.login.as_str());
    let entries = menu::entries(state, path, login, plugins);
    let entries = menu::one_marked(page_links(state, entries, plugins, path));
    let shell = pages::Shell::bar(login, entries);
    let shell = shell.of_account(person.and_then(Person::account));
    match login {
        Some(_) => shell.seen(plugins.rights.value(), plugins.rights.waiting()),
        None => pages::Shell {
            sign_in: Some("/signin".to_owned()),
            ..shell
        },
    }
}

/// What is known of a name that a page has in its path.
enum Named {
    /// A factory that the person may read.
    One,
    None,
    /// One of theirs may still be missing, so nobody can say that it is none.
    Awaited,
}

/// A factory the page cannot tell known from unknown because industry
/// did not answer is not a factory there is no page for: the quiet line,
/// the one word that says who is missing, rather than the 404 of a name
/// that is none.
async fn asks_of_factory(
    state: &Arc<State>,
    session: Option<&Session>,
    name: &str,
) -> Result<Named, InsideError> {
    let (known, seen) = apart(state.inside.known(&call_of(session)).await);
    let readable = Readable {
        known: ok(known)?,
        seen,
    };
    let may_miss = readable.may_miss();
    is_factory(readable.known, may_miss, session, name)
}

/// The same of what was read already. The gate has let the page through, so a
/// name that is not among those the person may read is no factory; but for a
/// moment one of theirs may be missing.
fn is_factory(
    known: Option<Known>,
    may_miss: bool,
    session: Option<&Session>,
    name: &str,
) -> Result<Named, InsideError> {
    match known {
        Some(known) if known.factories.contains(name) => Ok(Named::One),
        Some(_) if session.is_some() && may_miss => Ok(Named::Awaited),
        Some(_) => Ok(Named::None),
        None => Err(InsideError::Quiet("5 known".to_owned())),
    }
}

/// The factories beside a page's `plugins`: those of the person, read with the
/// bar, or those that anybody may read where nobody is signed in and the bar
/// names none.
async fn known_beside(
    state: &Arc<State>,
    session: Option<&Session>,
    plugins: &Plugins,
) -> Result<Option<Known>, InsideError> {
    match session {
        Some(_) => Ok(plugins.readable.known.clone()),
        None => ok(apart(state.inside.known(&Call::none()).await).0),
    }
}

/// A read that did not answer still says `signed-out` when that is what
/// it says, and nothing else stops the page: the value becomes None
/// where the panel has a not-read state of its own.
fn ok<T>(read: Result<T, InsideError>) -> Result<Option<T>, InsideError> {
    match read {
        Ok(value) => Ok(Some(value)),
        Err(out @ InsideError::SignedOut { .. }) => Err(out),
        Err(_) => Ok(None),
    }
}

/// The policy of a page whose bar is `shell` (industry's `shell_policy`):
/// a bar that frames no plugin view is [`POLICY`] as it is; a bar that
/// frames views names each one's versioned path on its annex's view
/// site, the paths the pages' `<tehas-plugin-view>` loads — made by the
/// views crate's own [`annex_view::scope`], the one way that path is
/// built (N5).
fn shell_policy(shell: &pages::Shell) -> String {
    framing_policy(shell.entries.iter().filter_map(|e| e.view.as_ref()))
}

/// [`POLICY`] with a `frame-src` naming the plugin path of each of
/// `frames`, as [`shell_policy`] says, for a page that frames views beside
/// its bar's (industry's `framing_policy`).
pub(crate) fn framing_policy<'f>(
    frames: impl IntoIterator<Item = &'f pages::PluginFrame>,
) -> String {
    let paths: BTreeSet<String> = frames
        .into_iter()
        .map(|v| annex_view::scope(&v.origin, &v.version, &v.name))
        .collect();
    if paths.is_empty() {
        return POLICY.to_owned();
    }
    let paths: Vec<String> = paths.into_iter().collect();
    format!("{POLICY}; frame-src {}", paths.join(" "))
}

/// A page with `policy`: the workshop's headers, the policy, and an
/// entity tag of its bytes, so `no-cache` costs a 304 and no body while
/// the page reads the same (industry's `page_under` and `tag_of`), for as long as
/// it is nobody's ([`of_one`]). Its first
/// element has the mark of this run of the program, with which the ids of its
/// presses begin ([`press`]): here, so that no page is without it.
pub(crate) fn page_under(state: &State, policy: &str, body: String) -> Response {
    let marked = format!("<html data-run=\"{}\"", state.presses.run());
    let body = body.replacen("<html", &marked, 1);
    let tag = tag_of(body.as_bytes());
    let policy = HeaderValue::from_str(policy).unwrap_or(HeaderValue::from_static(POLICY));
    let mut answer = answered(StatusCode::OK, "text/html; charset=utf-8", body);
    answer.headers_mut().insert(CONTENT_SECURITY_POLICY, policy);
    answer.headers_mut().insert(ETAG, tag);
    answer
}

/// `body` with `status`, in place of the page that was asked for: nobody keeps it.
pub(crate) fn in_place_of_page(state: &State, status: StatusCode, body: String) -> Response {
    let mut answer = page_under(state, POLICY, body);
    *answer.status_mut() = status;
    let headers = answer.headers_mut();
    headers.remove(ETAG);
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    answer
}

/// `answer` for a person who is signed in: no cache keeps it, the browser's own
/// neither. A browser asks for nothing again when it goes back or restores a tab,
/// also not for what says `no-cache`, and somebody else may be signed in by then.
/// So there is no tag by which it could ask either.
fn of_one(mut answer: Response) -> Response {
    let headers = answer.headers_mut();
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
    headers.remove(ETAG);
    answer
}

/// `answer`, or a 304 with no body when it is a page the client already
/// holds (industry's `unless_held`, which its door holds over every
/// answer of a site).
fn unless_held(if_none_match: Option<&HeaderValue>, answer: Response) -> Response {
    let held = answer.status() == StatusCode::OK
        && if_none_match
            .zip(answer.headers().get(ETAG))
            .is_some_and(|(asked, tag)| names_tag(asked, tag));
    if !held {
        return answer;
    }
    let (mut parts, _) = answer.into_parts();
    parts.status = StatusCode::NOT_MODIFIED;
    parts.headers.remove(CONTENT_TYPE);
    Response::from_parts(parts, Body::empty())
}

/// An answer with the workshop's headers (industry's `kit`): checked
/// before each use, never sniffed.
fn answered(status: StatusCode, kind: &str, body: impl Into<Body>) -> Response {
    Response::builder()
        .status(status)
        .header(CONTENT_TYPE, kind)
        .header(CACHE_CONTROL, "no-cache")
        .header(X_CONTENT_TYPE_OPTIONS, "nosniff")
        .body(body.into())
        .unwrap_or_else(|_| crate::serve::quiet_line())
}

/// A JSON answer as industry answers one: `application/json` and the
/// workshop's headers (its `json_answer`).
fn json_answer(v: &serde_json::Value) -> Response {
    answered(StatusCode::OK, "application/json", v.to_string())
}

/// Whether `answer` is a live stream, which goes on for as long as somebody has
/// a page open.
pub(crate) fn is_stream(answer: &Response) -> bool {
    answer
        .headers()
        .get(CONTENT_TYPE)
        .is_some_and(is_event_stream)
}

/// Whether a content type is a live stream's.
pub(crate) fn is_event_stream(kind: &HeaderValue) -> bool {
    let essence = kind.as_bytes().split(|b| *b == b';').next();
    essence.is_some_and(|e| e.trim_ascii().eq_ignore_ascii_case(b"text/event-stream"))
}

/// A word in plain text.
pub(crate) fn plain(status: StatusCode, word: String) -> Response {
    answered(status, "text/plain; charset=utf-8", word)
}

/// A page's plain 404, as industry's `not_found` answers it: the two
/// words and nothing else, with the workshop's headers.
pub(crate) fn not_found() -> Response {
    plain(StatusCode::NOT_FOUND, "Not found.\n".to_owned())
}

/// What a call path, and each of the routes a program calls, answers for
/// a path that names nothing: the plain 404 said as a problem (#2093).
/// The kind and the sentence are industry's, kept as its public answers
/// name them — the 2.x contract keeps them, as the gate's refusals are
/// kept the same way.
fn not_found_problem() -> Response {
    refused(
        StatusCode::NOT_FOUND,
        "not-found",
        "There is nothing here by that name.",
    )
}

/// A refusal in industry's words and shape (its `error`): one of its problem
/// types, the sentence, and the workshop's headers.
pub(crate) fn refused(status: StatusCode, kind: &str, title: &str) -> Response {
    let problem = serde_json::json!({
        "type": format!("urn:tehas:industry:{kind}"),
        "title": title,
        "status": status.as_u16(),
    });
    answered(status, "application/problem+json", problem.to_string())
}

/// Whether this path is one a program calls rather than a page's (the
/// rule of industry's door, whole): one under `/api/`, or one that names
/// a `.json` file.
fn call_path(path: &str) -> bool {
    path.starts_with("/api/") || path.split('/').any(|s| s.ends_with(".json"))
}

/// What the site answers for a path no route of it takes: a call path's
/// plain 404 said as a problem, and a page's plain one (industry's
/// `fallback` over its `dispatch`).
pub(crate) fn not_found_of(path: &str) -> Response {
    if call_path(path) {
        not_found_problem()
    } else {
        not_found()
    }
}

/// One event of a stream, as industry's `event` frames it.
fn event(name: &str, id: Option<&str>, data: &dyn std::fmt::Display) -> Bytes {
    let id = id.map(|i| format!("id: {i}\n")).unwrap_or_default();
    Bytes::from(format!("{id}event: {name}\ndata: {data}\n\n"))
}

/// An SSE body fed from a channel: the stream's task writes, hyper reads
/// (industry's `Sse`, whole: when the window goes, hyper drops this and
/// the task sees the channel closed).
pub(crate) struct Sse(pub(crate) mpsc::Receiver<Bytes>);

impl hyper::body::Body for Sse {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        self.0.poll_recv(cx).map(|b| b.map(|b| Ok(Frame::data(b))))
    }
}

/// The domain of the sites, for the links of the landing page: `landing`, its own address as
/// `hello` names it, without the scheme and the first label, and with the port where
/// it has one. The `Host` of a request does not say it: behind the people's proxy it
/// is the site's name alone. None where the rest is no plain host name.
fn domain_of(landing: &str) -> Option<String> {
    let (_, host) = landing.split_once("://")?;
    let (_, rest) = host.split_once('.')?;
    let name = host_name(rest);
    let port = &rest[name.len()..];
    let plain = !name.is_empty()
        && name
            .split('.')
            .all(|l| !l.is_empty() && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'));
    plain.then(|| format!("{}{port}", name.to_ascii_lowercase()))
}

/// A host without its port, when what follows the last colon is a port
/// (industry's `host_name`, whole).
fn host_name(host: &str) -> &str {
    host.rsplit_once(':').map_or(host, |(h, port)| {
        if port.bytes().all(|b| b.is_ascii_digit()) {
            h
        } else {
            host
        }
    })
}

/// A read of the kept colours, and a kept read of the whole answer: the
/// colours follow their models, as industry's board keeps them, and the
/// unit's pages keep them across requests (the landing page colours the
/// whole answer, a factory page narrows from what is kept, and nothing
/// else touches the book). They are for an industry that sends none.
impl State {
    /// The colours kept so far.
    pub(crate) fn colours(&self) -> Book {
        self.book
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Gives a colour to each model of `read` that has none, and hands
    /// back the book as it is kept now (pages' `keep_colours` over the
    /// kept book). The read, the colouring and the keeping are one hold
    /// of the lock, as industry's board does its reads under one lock:
    /// two first reads cannot both be given the same free slot.
    pub(crate) fn keep_colours(&self, read: &Usage) -> Book {
        let mut book = self
            .book
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        usage::keep_colours(&mut book, read);
        book.clone()
    }
}
