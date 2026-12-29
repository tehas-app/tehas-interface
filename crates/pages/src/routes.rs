//! The core page table (R3, the plan's section 10): the routes tehas-industry
//! answers people's pages on, as registrations of
//! [`tehas_interface_routes`], each beside the name of its handler.
//!
//! **Unstable.** It is behind the cargo feature `unstable-routes`, off by
//! default, and may change in any release until the program serves the pages
//! (the design's 5.1, docs/plans/2026-12-15-interface-program.md).
//!
//! [`core_routes`] gives the routes of one [`Site`]. A registration holds no
//! handler, so a [`Route`] carries a [`Handler`] beside it: industry matches
//! on that and binds its function to the registration (R4). The match is
//! exhaustive, so a handler added here does not compile there until it is
//! bound. A handler may answer more than one route.
//!
//! The table was read from `crates/workshop/src/web.rs` and its
//! `web/reader.rs`, the read gate, at industry's v2.2.1, kept under
//! `tests/fixtures/industry` until that server leaves industry, and its
//! tests compare the two: the routes, the handlers' names, and hashes of the
//! gates and of the functions that hold the checks named here. They see
//! nothing of what those functions call in other files: `back_of`,
//! `is_challenge`, `same_origin`, the codes and the sessions of
//! `workshop-auth`, and `milestones`. Where more is not held, the [`Handler`]
//! says so.
//!
//! # Audiences
//!
//! Industry checks the session in one place, its gate (`gate_check` and
//! `gate_tail`), before any route. What passes the gate with a session is
//! [`Audience::SignedIn`] here; what the gate lets by without one is
//! [`Audience::Public`], and then the handler holds a check of its own. The
//! checks a handler must keep are on each [`Handler`]. No route is for
//! [`Audience::RepositoryReaders`] yet.
//!
//! A `GET` of what belongs to one factory is
//! [`Audience::FollowsRepository`]: industry's read gate (`page_gate`) asks
//! whether the factory's repository is public, and else whether the person
//! may read it. On a host site no path names the factory, the host does. The
//! gate answers so, and whoever takes the word must too:
//!
//! - A factory it knows no repository of answers the people on its own list, and
//!   nobody else.
//! - Who is not signed in meets the sign-in, as on every other route, where
//!   the repository is private or the code host does not say.
//! - Who is signed in and may not read gets a 403, and an answer that is an
//!   error where the code host does not say.
//!
//! The table only says so: whoever serves it asks. A site that cannot ask must
//! want a signed-in person on such a route, and never take it for a public one.
//! The chat and a ticket's data say more than their audience: they want a
//! signed-in person of a public repository too, and [`Route::wants_person`]
//! answers for them.
//!
//! # Two factory names
//!
//! Industry asks the shapes of the chat site in an order of its own, and the
//! table asks a word before a name. They differ for two names of a factory:
//!
//! - `auth`: `/auth/ticket/5` is its ticket page in industry, which comes to
//!   it after the sign-in's routes. Here it is [`Handler::AuthOther`]'s, a
//!   404.
//! - `ticket`: `GET /api/ticket/lines` is 404 in industry, which takes it for
//!   a ticket of a factory `api`. Here it is that factory's
//!   [`Handler::Lines`], and so are `events`, `queue` and `waits`.
//!
//! # What has no route here
//!
//! Two kinds of request the server answers itself, and no handler of
//! industry's sees them:
//!
//! - A path that is not plain answers 400. Industry lets `//` through, to a
//!   404 or the sign-in.
//! - A path under `/annex/` that no route takes answers 401 to who is not
//!   signed in and 404 to the rest. The program refuses those paths ahead of
//!   this table, so none of them comes so far there.
//!
//! Any other request no route takes goes to the `otherwise` of
//! `tehas_interface_server::Handlers`, **before any check**. In industry the
//! gate runs first there too, so `otherwise` asks for the session as
//! `gate_tail` does, and then answers 404. (Of a public repository industry
//! answers that 404 to who is not signed in, too.) This holds for:
//!
//! - `HEAD`. Industry answers it on no page: 404 to who is signed in, the
//!   sign-in to the rest. So only [`Handler::AuthOther`] takes it.
//! - Any other method a path does not name, also 404 and never 405.
//! - A name with an escape, as `/factory/a%20b`. No factory has one. One
//!   answer differs: industry sends `/chat/a%20b` of the landing site on to
//!   the chat site, which then answers 404.
//!
//! These routes of industry are not in the table:
//!
//! - **The pages' files**. They are core routes too, each open to all, and
//!   `asset_routes` and `ticket_asset_routes` of `tehas_interface_server`
//!   register them (U1a): the first for the landing and chat sites, the
//!   second for a host site.
//! - **`/annex/<name>/*`** on the landing site. A program asks them with the
//!   annex's key, no page does, and the listener refuses them here (`serve.rs`
//!   of `crates/program`).
//! - **The factory site**, `<factory>.<domain>`: `/host/bridge.json`,
//!   `/host/ticket/{n}` and `/host/obeya/ticket/{n}`. They are the contract
//!   with the factory's dashboard, which reads the one and links to the
//!   others, not pages. They hold no session and go with the dashboard.
//! - **`/relay/{annex}/`** on the landing site: the calls of a framed view. It
//!   checks the page's origin and the session itself, before the gate of these
//!   routes, and is the program's own (`relay.rs` of `crates/program`).
//! - **An annex's view site**, `<annex>-view.<domain>`: the files of its
//!   views, [`Kind::AnnexView`] (U2).
//!
//! One route is the program's own and no page's of industry:
//! [`Handler::FactoryHeld`].
//!
//! The programs' routes that share a page's site are in the table as they are in
//! industry's: [`Handler::Health`], and the senders' [`Handler::PostMessage`] and
//! [`Handler::MessageAnswer`]. The senders' two are not taken here: the listener
//! refuses them before it looks at the table.

use tehas_interface_routes::{Audience, Kind, Method, Methods, Part, Prefix, Registration};

use Audience::{FollowsRepository, Public, SignedIn};

/// The part the core's routes are registered under.
pub const PART: &str = "core";

/// A site of industry's that has pages. Each is an origin with a session of
/// its own, and so has a table of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Site {
    /// `industry.<domain>`.
    Landing,
    /// `chat.<domain>`.
    Chat,
    /// `<factory>-host.<domain>`, one for each factory: the host names the
    /// factory, no path does.
    Host,
}

impl Site {
    pub const ALL: [Site; 3] = [Site::Landing, Site::Chat, Site::Host];
}

/// A route of the core, and who answers it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    pub handler: Handler,
    pub registration: Registration,
}

impl Route {
    /// Whether the factory's repository says who of the people may ask this
    /// route: every one of [`Audience::FollowsRepository`].
    pub fn follows_repository(&self) -> bool {
        self.registration.audience == FollowsRepository
    }

    /// Whether a route that follows a repository wants a signed-in person of a
    /// public one too: a ticket's data is that person's, and a chat holds what
    /// people wrote with their account on the code host. Every route does but
    /// those that are named here, so a new one is shut until it is.
    pub fn wants_person(&self) -> bool {
        use Handler::{ChatTicketPage, HostTicketPage, ShellTicketPage};
        use Handler::{FactoryLive, FactoryPage, FactoryUsage};
        use Handler::{MilestonesJson, MilestonesPage, ReleasesJson, ReleasesPage};
        let shown_to_anybody = matches!(
            self.handler,
            FactoryPage
                | FactoryUsage
                | FactoryLive
                | MilestonesPage
                | MilestonesJson
                | ReleasesPage
                | ReleasesJson
                | ShellTicketPage
                | ChatTicketPage
                | HostTicketPage
        );
        self.follows_repository() && !shown_to_anybody
    }
}

/// Who answers a route, named for what it answers. Each says the function of
/// industry's `web.rs` it stands for, and the checks of it that the audience
/// cannot say, which it must keep.
///
/// Three checks come back. **Same origin**: the request's `origin` is the
/// site's own (`check_origin`). **Operator**: the person is one of the
/// factory's allowed labellers (`operator`). **The control lock**: 423 while
/// another window has control of the chat (`act`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Handler {
    /// `landing`: the landing page.
    Landing,
    /// `h_shell_signin`: the shell's sign-in page. Industry's gate stands
    /// before it, so who is signed out gets the gate's own sign-in card.
    ShellSignin,
    /// `h_room`: the room's page.
    Room,
    /// `h_chat_redirect`: on to the same path of the chat site, for a
    /// signed-in person ([`Route::wants_person`]).
    ChatRedirect,
    /// `usage_json`: every factory's usage.
    UsageJson,
    /// `live_stream` of every factory.
    LandingLive,
    /// `factory_page`: a factory's page.
    FactoryPage,
    /// `factory_usage`: what a factory's page polls.
    FactoryUsage,
    /// What a factory holds for a person, which its page asks for once it has
    /// loaded, for a signed-in person ([`Route::wants_person`]). Industry's pages
    /// have no such route. Keeps: 404 for an unknown factory; who may be told is
    /// industry's to say.
    FactoryHeld,
    /// `live_stream` of one factory. Keeps: 404 for an unknown factory.
    FactoryLive,
    /// `h_milestones_page`.
    MilestonesPage,
    /// `milestones_json`.
    MilestonesJson,
    /// `press_milestone`, written to GitHub as the person. Keeps: same
    /// origin, and the session's person.
    PressMilestone,
    /// `releases_page`. The factory's dashboard, which has no sign-in, frames
    /// it, and of a private repository gets the sign-in there.
    ReleasesPage,
    /// `releases_json`. Keeps: only what `milestones::public` lets out.
    ReleasesJson,
    /// `shell_ticket_page`: a ticket in the shell, on the landing site.
    ShellTicketPage,
    /// `h_view_page`: a view an annex's plugin opens as a page. Keeps: 404
    /// for a view that is not one the bar may frame now, or whose manifest
    /// does not open it as a page, and for a `factory` in the query that the
    /// annex is not on for.
    ViewPage,
    /// `ticket_page`: a ticket on the chat site.
    ChatTicketPage,
    /// `host_ticket_page`: a ticket on its factory's host site. The factory
    /// is the host's, as in every ticket route of that site.
    HostTicketPage,
    /// `ticket_json`. Keeps: the session's person, whose chat it shows, so
    /// who is not signed in gets a 401 of a public repository too.
    TicketJson,
    /// `ticket_events`. Keeps: the session's person, as
    /// [`Handler::TicketJson`] does.
    TicketEvents,
    /// `ticket_act`. Keeps: same origin, the session's person, and the
    /// checks of each press (`act_as`). The table's tests hold the first
    /// two, not those of the press: `act_as` and what it calls are too much
    /// to read again at each change.
    TicketAct,
    /// `chat_page`, for a signed-in person ([`Route::wants_person`]), as all of
    /// the chat is. Keeps: 404 for `/chat/{factory}` of an unknown factory.
    ChatPage,
    /// `factories`: the chat's factories.
    Factories,
    /// `lines`: a factory's chat.
    Lines,
    /// `events`: a factory's chat as it goes on.
    Events,
    /// `queue_json`: a factory's queue, for a signed-in person who may read its
    /// repository.
    Queue,
    /// `move_queue`: a person's move in the queue. Keeps: operator, and the
    /// control lock.
    MoveQueue,
    /// `waits_json`.
    Waits,
    /// `press_wait`. Keeps: operator, and the control lock.
    PressWait,
    /// `say`: the administrator's word to the agent. Keeps: operator, and the
    /// control lock.
    Say,
    /// `control`: takes the chat's control. Keeps: operator.
    Control,
    /// `post_message`, a program's; not taken here. Keeps: the sender's key, that the sender
    /// may message this factory, and the hourly limit.
    PostMessage,
    /// `message_answer`, a program's; not taken here. Keeps: the sender's key, its
    /// factories, and that the message is the sender's own.
    MessageAnswer,
    /// `h_health`. Says nothing but `ok`.
    Health,
    /// `h_signin`: off to GitHub's sign-in. Keeps: the way back is a path of
    /// the site (`back_of`), so no link sends a person to another one.
    AuthSignin,
    /// `h_callback`: back from GitHub. Keeps: the state, by its cookie.
    AuthCallback,
    /// `h_signout`. Keeps: same origin.
    AuthSignout,
    /// `h_pass`: the landing site's session, handed to another site. Keeps:
    /// the state, and the session, without which it answers a sign-in page.
    AuthPass,
    /// `h_take`: the handed session taken. Keeps: the one-use code, by its
    /// cookie.
    AuthTake,
    /// `h_frame`: a one-use code for an annex's page. Keeps: the origin of an
    /// annex alone, the challenge, and the session, without which it answers a
    /// sign-in page.
    AuthFrame,
    /// `h_auth_other`: every other path and method under `/auth`. Keeps the
    /// gate: the sign-in for who is signed out, and then 404.
    AuthOther,
}

/// The core's routes of `site`, in no order: their table is
/// [`build`](tehas_interface_routes::build)'s of the registrations, with the
/// parts' own beside them.
pub fn core_routes(site: Site) -> Vec<Route> {
    match site {
        Site::Landing => landing(),
        Site::Chat => chat(),
        Site::Host => host(),
    }
}

fn landing() -> Vec<Route> {
    vec![
        get(SignedIn, "/", Handler::Landing),
        get(SignedIn, "/signin", Handler::ShellSignin),
        get(SignedIn, "/room", Handler::Room),
        get(SignedIn, "/chat", Handler::ChatRedirect),
        get(FollowsRepository, "/chat/{factory}", Handler::ChatRedirect),
        get(SignedIn, "/usage.json", Handler::UsageJson),
        stream(SignedIn, "/live", Handler::LandingLive),
        get(
            FollowsRepository,
            "/factory/{factory}",
            Handler::FactoryPage,
        ),
        get(
            FollowsRepository,
            "/factory/{factory}/usage.json",
            Handler::FactoryUsage,
        ),
        get(
            FollowsRepository,
            "/factory/{factory}/held.json",
            Handler::FactoryHeld,
        ),
        stream(
            FollowsRepository,
            "/factory/{factory}/live",
            Handler::FactoryLive,
        ),
        get(
            FollowsRepository,
            "/factory/{factory}/milestones",
            Handler::MilestonesPage,
        ),
        post(
            SignedIn,
            "/factory/{factory}/milestones",
            Handler::PressMilestone,
        ),
        get(
            FollowsRepository,
            "/factory/{factory}/milestones.json",
            Handler::MilestonesJson,
        ),
        get(
            FollowsRepository,
            "/factory/{factory}/releases",
            Handler::ReleasesPage,
        ),
        get(
            FollowsRepository,
            "/factory/{factory}/releases.json",
            Handler::ReleasesJson,
        ),
        get(
            FollowsRepository,
            "/f/{factory}/t/{n}",
            Handler::ShellTicketPage,
        ),
        get(SignedIn, "/v/{part}/{view}", Handler::ViewPage),
        get(
            FollowsRepository,
            "/api/{factory}/ticket/{n}",
            Handler::TicketJson,
        ),
        stream(
            FollowsRepository,
            "/api/{factory}/ticket/{n}/events",
            Handler::TicketEvents,
        ),
        post(
            SignedIn,
            "/api/{factory}/ticket/{n}/act",
            Handler::TicketAct,
        ),
        get(Public, "/health", Handler::Health),
        get(Public, "/auth/signin", Handler::AuthSignin),
        get(Public, "/auth/callback", Handler::AuthCallback),
        post(Public, "/auth/signout", Handler::AuthSignout),
        get(Public, "/auth/pass", Handler::AuthPass),
        get(Public, "/auth/frame", Handler::AuthFrame),
        any(Public, "/auth", Handler::AuthOther),
        any(Public, "/auth/", Handler::AuthOther),
    ]
}

fn chat() -> Vec<Route> {
    vec![
        get(SignedIn, "/", Handler::ChatPage),
        get(SignedIn, "/chat", Handler::ChatPage),
        get(FollowsRepository, "/chat/{factory}", Handler::ChatPage),
        get(
            FollowsRepository,
            "/{factory}/ticket/{n}",
            Handler::ChatTicketPage,
        ),
        get(SignedIn, "/api/factories", Handler::Factories),
        get(
            FollowsRepository,
            "/api/{factory}/ticket/{n}",
            Handler::TicketJson,
        ),
        stream(
            FollowsRepository,
            "/api/{factory}/ticket/{n}/events",
            Handler::TicketEvents,
        ),
        post(
            SignedIn,
            "/api/{factory}/ticket/{n}/act",
            Handler::TicketAct,
        ),
        post(Public, "/api/{factory}/messages", Handler::PostMessage),
        get(
            Public,
            "/api/{factory}/messages/{id}",
            Handler::MessageAnswer,
        ),
        get(FollowsRepository, "/api/{factory}/lines", Handler::Lines),
        stream(FollowsRepository, "/api/{factory}/events", Handler::Events),
        get(FollowsRepository, "/api/{factory}/queue", Handler::Queue),
        post(SignedIn, "/api/{factory}/queue", Handler::MoveQueue),
        get(FollowsRepository, "/api/{factory}/waits", Handler::Waits),
        post(SignedIn, "/api/{factory}/waits", Handler::PressWait),
        post(SignedIn, "/api/{factory}/say", Handler::Say),
        post(SignedIn, "/api/{factory}/control", Handler::Control),
        get(Public, "/health", Handler::Health),
        get(Public, "/auth/signin", Handler::AuthSignin),
        get(Public, "/auth/callback", Handler::AuthCallback),
        post(Public, "/auth/signout", Handler::AuthSignout),
        get(Public, "/auth/take", Handler::AuthTake),
        any(Public, "/auth", Handler::AuthOther),
        any(Public, "/auth/", Handler::AuthOther),
    ]
}

fn host() -> Vec<Route> {
    vec![
        get(FollowsRepository, "/ticket/{n}", Handler::HostTicketPage),
        get(FollowsRepository, "/api/ticket/{n}", Handler::TicketJson),
        stream(
            FollowsRepository,
            "/api/ticket/{n}/events",
            Handler::TicketEvents,
        ),
        post(SignedIn, "/api/ticket/{n}/act", Handler::TicketAct),
        post(Public, "/auth/signout", Handler::AuthSignout),
        get(Public, "/auth/take", Handler::AuthTake),
        any(Public, "/auth", Handler::AuthOther),
        any(Public, "/auth/", Handler::AuthOther),
    ]
}

fn get(audience: Audience, path: &str, handler: Handler) -> Route {
    route(Methods::from_iter([Method::Get]), audience, path, handler)
}

fn post(audience: Audience, path: &str, handler: Handler) -> Route {
    route(Methods::from_iter([Method::Post]), audience, path, handler)
}

fn any(audience: Audience, path: &str, handler: Handler) -> Route {
    route(Methods::Any, audience, path, handler)
}

/// A `GET` that answers with events.
fn stream(audience: Audience, path: &str, handler: Handler) -> Route {
    let mut route = get(audience, path, handler);
    route.registration.stream = true;
    route
}

fn route(methods: Methods, audience: Audience, path: &str, handler: Handler) -> Route {
    Route {
        handler,
        registration: Registration {
            prefix: Prefix::parse(path).expect("a path of the core is a prefix"),
            part: Part::parse(PART).expect("the core's name is a part's"),
            kind: Kind::Core,
            methods,
            audience,
            stream: false,
        },
    }
}
