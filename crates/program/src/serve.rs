//! The people's listener: what the program answers of its own, and where
//! the rest goes. N1 is the shape of it: `/health` the program answers
//! itself while `hello` answers (the design's 2.5), the `Host` of every
//! other request picks its site (the design's 1), and the site answers
//! its pages. N3a lands the unit's seven of them — the landing page, the
//! room, `usage.json`, the live streams and the factory's three — behind
//! the gate, over the route table of the pages crate ([`web`]); what the
//! table holds and its unit has not landed yet is still the 501. A file
//! the site serves answers already, from U1a's arms in the server crate
//! (N4, #53); the public routes industry keeps on the people's sites are
//! carried to endpoint 32 and back as they stand (N8, the design's 2.5).
//! The sessions and the gate are the program's since N6a (the design's
//! 3.1 and 3.2): the sign-in family under `/auth` answers on each site,
//! the gate of the crate answers what is not open to all before it reaches
//! the pages, and a `signed-out` answer of a person's call ends that
//! login on every site at once (the design's 2.6). An unknown `Host` is
//! nobody's site: 404.
//!
//! The answers are RFC 9457 problems, the one shape industry uses
//! (the design's 2.6); `/health` is not a problem, it is the word `ok`.
//! The words of the sign-in and the gate are the auth crate's, copied
//! from industry: the program adds none.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use axum::Router;
use axum::body::Body;
use axum::extract::Request;
use axum::http::Method;
use axum::http::StatusCode;
use axum::http::header::{ALLOW, CONTENT_TYPE, HOST, HeaderName};
use axum::response::{IntoResponse, Response};
use axum::routing::any;
use bytes::Bytes;
use http_body_util::BodyExt;
use hyper::body::Frame;
use tower_service::Service;

use tehas_interface_auth::Session;
use tehas_interface_inside::{
    BoxError, CallBody, Inside, PublicRequest, PublicResponse, is_signed_out,
};
use tehas_interface_model::hello::{Hello, OriginSite};
use tehas_interface_model::usage::Book;
use tehas_interface_pages::pages;
use tehas_interface_routes::Part;
use tehas_interface_server::{Clock, h_asset, h_ticket_asset};

use tehas_interface_auth::Person;

use crate::named;
use crate::reader::{self, May, may_read};
use crate::sessions::{Seats, system_clock};
use crate::sites::{self, Origin, Site};
use crate::web::{self, Tables};

/// What the listener knows while it runs: the origins from `hello`, and
/// whether `hello` has answered. `/health` is the word `ok` only while
/// `hello` answers (the design's 2.5): it says the program reached
/// industry once and nothing since has said it cannot.
pub struct State {
    pub(crate) origins: Vec<Origin>,
    /// Set when `hello` answered at the start, and every time the internal
    /// API is reached after it (N2a brings the calls that say so).
    hello_answered: AtomicBool,
    /// The door to the internal API: the public routes industry keeps on
    /// the people's sites are carried through it to endpoint 32 (N8, the
    /// design's 2.5). The path is the compiled one, or the fake's in the
    /// tests; the client dials it when a public call comes, and nothing
    /// else.
    pub(crate) inside: Arc<Inside>,
    /// The people's sessions and the gate, held by the program since N6a
    /// (the design's 3.1): one table for every site, so a sign-in on the
    /// landing site reaches the chat and the host sites by hand-off, and
    /// ending a login ends it everywhere. `None` is a start that mounted
    /// no sessions: [`crate::run_from`] keeps the listener of N1, where
    /// the sign-in family is not asked and every page path of a known
    /// site still waits for its pages with the 501.
    pub(crate) seats: Option<Arc<dyn Seats>>,
    /// The route table of each people's site, and the handlers beside
    /// them (N3a): the pages crate's table, which its tests hold against
    /// industry's `web.rs` at the sync commit.
    pub(crate) tables: Tables,
    /// The time the pages are drawn at — the mount's clock, so a test's
    /// pages read the same moment its sign-in does, and the binary reads
    /// the system's (N6a's `Mount`, riding on to the pages with N3a).
    pub(crate) now: Clock,
    /// Which model holds which colour, kept across requests as
    /// industry's board keeps it (N3a): a colour follows its model, and
    /// the pages that draw the token panel keep it there.
    pub(crate) book: Mutex<Book>,
    /// The landing site's origin as a browser writes it, from `hello`
    /// alone: where the pages link a ticket's shell page (the pages
    /// crate's [`pages::TicketLinks`], N3a).
    pub(crate) landing: Option<String>,
    /// The folder of the annexes' copies the `Vouched` reads (N5): the
    /// compiled [`crate::views::COPIES_FOLDER`] of a start, or the
    /// folder the tests name through [`crate::run_with_copies`] — the
    /// same way industry's tests named theirs beside `FOLDER`.
    pub(crate) copies: PathBuf,
    /// What the view-list keeper holds (N5): the plugin views the bar
    /// frames are read through it, so a fault of one is said once and
    /// not every round. The list poll itself waits on the door's
    /// endpoints (`Registry::door`, the design's 2.4 with N2b).
    pub(crate) views: tehas_interface_views::view_lists::Kept,
    /// What the log last said of the read of the annexes.
    pub(crate) annexes_said: crate::views::Said,
    /// The origins that may frame a view (N5, the views crate's
    /// `ancestors`): the landing site and the factories' own sites, from
    /// `hello` alone (the design's 1).
    pub(crate) view_ancestors: Vec<String>,
    /// The factories with a chat, in `hello`'s order: the ones the menu and
    /// the chat links name.
    pub(crate) factories: Vec<String>,
    /// The factories with a Milestones view.
    pub(crate) milestones: BTreeSet<String>,
    /// The presses that went out, by the id their page gave each.
    pub(crate) presses: Arc<web::press::once::Presses>,
}

impl State {
    /// The state a start of `hello` gives: the origins it named, the
    /// socket of the calls, and `/health` answering, since it just did.
    pub fn started(hello: &Hello, ui_sock: &Path) -> Arc<State> {
        State::make(
            hello,
            ui_sock,
            None,
            system_clock(),
            PathBuf::from(crate::views::COPIES_FOLDER),
        )
    }

    /// [`State::started`] with the people's sessions mounted beside it
    /// (N6a): the sign-in family answers, the gate answers before the
    /// pages do, and a `signed-out` answer of a person's call ends that
    /// login on every site (the design's 2.6). With the sessions mounted
    /// the pages answer too (N3a), drawn at the mount's own clock — the
    /// time the sign-in keeps is the time the pages keep. The annexes'
    /// copies are read from `copies` (N5): the compiled folder of a
    /// start, the tests' own of a test.
    pub fn started_signed(
        hello: &Hello,
        ui_sock: &Path,
        seats: Arc<dyn Seats>,
        now: Clock,
        copies: PathBuf,
    ) -> Arc<State> {
        State::make(hello, ui_sock, Some(seats), now, copies)
    }

    /// The one build every start shares: the reads, the origins, the
    /// tables, and the origin the pages link tickets from — all of it
    /// from `hello` and the socket, as the design's 4.1 holds (no
    /// setting, no secret).
    fn make(
        hello: &Hello,
        ui_sock: &Path,
        seats: Option<Arc<dyn Seats>>,
        now: Clock,
        copies: PathBuf,
    ) -> Arc<State> {
        let origins = sites::from_hello(hello);
        let landing = hello
            .origins
            .iter()
            .find(|origin| origin.site == OriginSite::Landing)
            .map(|origin| origin.origin.clone());
        // The origins that may frame a view (N5, the views crate's
        // `ancestors`): the landing site first, then the factories'
        // dashboards, each as `hello` writes its origin — the ones
        // industry's workshop names.
        let mut view_ancestors: Vec<String> = Vec::new();
        for origin in &hello.origins {
            let at = match &origin.site {
                OriginSite::Landing | OriginSite::Factory { .. } => origin.origin.clone(),
                _ => continue,
            };
            if !view_ancestors.contains(&at) {
                view_ancestors.push(at);
            }
        }
        Arc::new(State {
            origins,
            hello_answered: AtomicBool::new(true),
            inside: Arc::new(Inside::new(ui_sock)),
            seats,
            tables: web::Tables::build(),
            now,
            book: Mutex::new(std::array::from_fn(|_| None)),
            landing,
            copies,
            views: tehas_interface_views::view_lists::Kept::default(),
            annexes_said: Default::default(),
            view_ancestors,
            factories: hello.factories.clone(),
            milestones: hello.milestones.iter().cloned().collect(),
            presses: web::press::once::Presses::new(),
        })
    }

    /// The state before `hello` answers, or after the internal API fell
    /// quiet: `/health` then gives the 503 line. `run` only ever builds
    /// [`State::started`] — the listener exists after a `hello` — but
    /// the calls N2a brings are what set and clear this flag, and the
    /// tests of the 503 line build this shape directly.
    pub fn waiting(hello: &Hello, ui_sock: &Path) -> Arc<State> {
        let state = State::make(
            hello,
            ui_sock,
            None,
            system_clock(),
            PathBuf::from(crate::views::COPIES_FOLDER),
        );
        state.hello_answered.store(false, Ordering::Relaxed);
        state
    }

    /// Whether `/health` answers `ok`: has `hello` answered.
    fn healthy(&self) -> bool {
        self.hello_answered.load(Ordering::Relaxed)
    }
}

/// The listener's router: `/health` of the program's own, and every other
/// path judged by its `Host`.
pub fn router(state: Arc<State>) -> Router {
    let health_state = Arc::clone(&state);
    let fallback_state = Arc::clone(&state);
    Router::new()
        .route(
            "/health",
            any(move |request: Request| {
                let state = Arc::clone(&health_state);
                async move {
                    // A factory's own site has `/host/` and nothing else.
                    let site = sites::pick(&state.origins, &host_of(&request));
                    if matches!(site, Some(Site::Factory { .. })) {
                        answer(&state, request).await
                    } else if !matches!(*request.method(), Method::GET | Method::HEAD) {
                        (StatusCode::METHOD_NOT_ALLOWED, [(ALLOW, "GET,HEAD")]).into_response()
                    } else if state.healthy() {
                        (
                            StatusCode::OK,
                            [(CONTENT_TYPE, "text/plain; charset=utf-8")],
                            "ok",
                        )
                            .into_response()
                    } else {
                        // The line people get while industry is not
                        // answering (the design's 2.6, rule 4: sign-in is
                        // never blocked by it).
                        problem(
                            StatusCode::SERVICE_UNAVAILABLE,
                            "not-answering",
                            "industry is not answering",
                        )
                    }
                }
            }),
        )
        .fallback(move |request: Request| {
            let state = Arc::clone(&fallback_state);
            async move { answer(&state, request).await }
        })
}

/// The `Host` of `request`, empty when it has none that reads.
fn host_of(request: &Request) -> String {
    let host = request.headers().get(HOST);
    let host = host.and_then(|value| value.to_str().ok());
    host.unwrap_or("").to_owned()
}

/// One request. A press that names an id is told what became of that id, also
/// where a check refuses the request that brings it now.
async fn answer(state: &Arc<State>, request: Request) -> Response {
    let site = sites::pick(&state.origins, &host_of(&request));
    if !site.is_some_and(|site| state.tables.takes_press(site, &request)) {
        return answer_of(state, request).await;
    }
    match web::press::id_of(state, request.headers()) {
        Ok(None) => answer_of(state, request).await,
        Ok(Some(id)) => {
            let answer = answer_of(state, request).await;
            web::press::unless_sent(state, &id, answer)
        }
        Err(refusal) => *refusal,
    }
}

/// One request of a people's site. Its `Host` names the site, or nobody's;
/// a public route of industry is carried to endpoint 32; a file the site
/// serves answers from U1a's arms; and the rest of the site's paths wait
/// for its pages.
async fn answer_of(state: &Arc<State>, request: Request) -> Response {
    let host = host_of(&request);
    match sites::pick(&state.origins, &host) {
        Some(site) => {
            // The site's own first word, before any route of it: a path
            // that climbs, or hides a slash, a dot or a percent, is
            // nobody's route (the rule of industry's own site, and the
            // caller duty the mounted sign-in states: it is refused
            // before this router and behind it, so the program holds it
            // ahead of the files, the family and the gate alike). It holds
            // for every site, so a view site's 400 for such a path is the
            // listener's own and not the views'.
            if !plain_path(request.uri().path()) {
                return problem(
                    StatusCode::BAD_REQUEST,
                    "bad-request",
                    "the path is not a plain one",
                );
            }
            // A factory's own site is asked before everything that reads a
            // session or a table: `GET` of `/host/` is industry's, for
            // nobody, and nothing else is there.
            if matches!(site, Site::Factory { .. }) {
                let bridge = request.method() == Method::GET && under_host(request.uri().path());
                return if bridge {
                    through(state, &host, None, request).await
                } else {
                    web::not_found_of(request.uri().path())
                };
            }
            // An annex's own view site is the views' (N5, #2528): it
            // reads no session and sets no cookie, so it is answered before
            // the person a press names, industry's public routes, the gate,
            // the sign-in and every table. The files come from the
            // copy in the folder of the copies through the program's
            // `Vouched`, at the tag endpoint 30 pins now; every other
            // answer of the site is the views crate's one 404, but for a
            // path that is not plain, which is refused above.
            if let Site::AnnexView { annex } = site {
                return crate::views::answer_site(state, annex, request).await;
            }
            // A press that names another person than the one signed in now
            // does nothing, whatever route it is for ([`named`]).
            let login = || {
                let seats = state.seats.as_ref()?;
                let session = seats.session(&auth_site(site), request.headers())?;
                Some(session.person.login)
            };
            if let Some(answer) = named::refused(&request, login) {
                return answer;
            }
            // Industry keeps its public routes on the people's sites, and
            // the program owns the listener: the senders' messages, what
            // is under `/host/` and what is under an annex's own name go to
            // endpoint 32 as they stand (the design's 2.5).
            if public_route(site, &request) {
                // Who is riding on this call, if anyone: a public call is
                // the person's like any other, and if industry answers it
                // `signed-out` the login ends everywhere (the design's
                // 2.6). Read before the body is taken apart, as the
                // cookie rides in the headers.
                let riding = state.seats.as_ref().and_then(|seats| {
                    seats
                        .session(&auth_site(site), request.headers())
                        .map(|session| session.person)
                });
                return through(state, &host, riding, request).await;
            }
            match held_file(site, &request) {
                // The files the pages load, from U1a's arms in the server
                // crate (#53): the chat and the landing answer any file their
                // pages load, a host site the files of the ticket page alone
                // (the design's 1). Files are open to all, so the gate does
                // not stand before them.
                Some(Hand::Pages) => h_asset(request).await,
                Some(Hand::Ticket) => h_ticket_asset(request).await,
                // Not a file of the site: the sign-in's own paths, then
                // the gate, and what neither answers waits for the site's
                // pages (N6a, the design's 3.2). Without a mounted
                // session table the whole of it is the 501, as it was
                // before N6a.
                None => match &state.seats {
                    Some(_) => gated(state, site, request).await,
                    None => pages_not_served(),
                },
            }
        }
        // No origin of the listener is this Host: not a site, no person's
        // page, nothing behind it (the design's 1). A file's path under a
        // stranger's `Host` is no file either: the `Host` is judged first.
        None => problem(
            StatusCode::NOT_FOUND,
            "no-site",
            "no site of this listener answers that Host",
        ),
    }
}

/// What the sessions answer of a path that is no public route and no
/// file of the site: the sign-in's own routes under `/auth`, as the
/// crate mounts them for this site, and the gate before everything else
/// that is not open to all (the design's 3.2, and the crate's rule that
/// the caller asks the gate first). A `GET` that the site's route table says
/// follows a factory's repository asks industry about that repository in the
/// gate's place ([`crate::reader`]), before anything is read for it and
/// before the 501 of a page that waits. What either lets through is the
/// site's pages (N3a, [`web`]): the site's own route table answers the
/// person. What no route of it takes is 404, and a route whose unit has not
/// landed yet waits with the 501.
async fn gated(state: &Arc<State>, site: &Site, request: Request) -> Response {
    // Asked only of a start that mounted the sessions; were it ever
    // asked without them, the answer is what a seatless start gives
    // every path of a known site anyway: the 501, not a panic.
    let Some(seats) = state.seats.as_ref() else {
        return pages_not_served();
    };
    let here = auth_site(site);
    if request.uri().path() == "/auth" || request.uri().path().starts_with("/auth/") {
        let mut router = seats.sign_in(here, nothing_else());
        // The crate's routers do not fail their own calls; a failure is
        // the one quiet line, like every word that cannot be spoken.
        return router.call(request).await.unwrap_or_else(|_| quiet_line());
    }
    let method = request.method().as_str();
    if let Some(page) = state.tables.follows(site, method, request.uri().path()) {
        // A live use of the session, as the gate's own look at it is.
        let session = seats.session(&here, request.headers());
        let may = if page.wants_person && session.is_none() {
            May::SignIn
        } else {
            may_read(state, session.as_ref(), &page.factory).await
        };
        // Nothing is read for a person who signed out during that question, and
        // they are not told what they may read.
        let over = session.as_ref();
        if let Some(nobodys) = over.and_then(|_| signed_out_since(state, site, &request)) {
            return nobodys;
        }
        return match may {
            May::Read => past(state, site, session, request).await,
            May::SignIn => seats
                .gate(&here, request.uri().path(), request.headers())
                .unwrap_or_else(quiet_line),
            May::NotReader => reader::not_a_reader(),
            May::Unsure => reader::unsure(),
        };
    }
    match seats.gate(&here, request.uri().path(), request.headers()) {
        // A page's script reads this, whatever the path: nothing was done.
        Some(_) if state.tables.takes_press(site, &request) => web::press::sign_in_first(),
        // Nobody, and the gate answers: the sign-in card, the hand-off,
        // the 401 of a data path (the crate's words, as before N3a).
        Some(answer) => answer,
        // The person is through the gate: the name the page shows beside
        // Sign out.
        None => match seats.session(&here, request.headers()) {
            Some(session) => past(state, site, Some(session), request).await,
            // It ended between the two looks: they are nobody now.
            None if state.tables.takes_press(site, &request) => web::press::sign_in_first(),
            None => seats
                .gate(&here, request.uri().path(), request.headers())
                .unwrap_or_else(quiet_line),
        },
    }
}

/// What is past the gate, for the person of `session` or for nobody: the
/// site's own route table answers ([`web`]).
async fn past(
    state: &Arc<State>,
    site: &Site,
    session: Option<Session>,
    request: Request,
) -> Response {
    web::dispatch(state, site, session, request).await
}

/// A read of a person's page found the credential is no longer taken: the
/// login's sessions up to `person`'s sign-in end on every site at once (the
/// design's 2.6), and what the person meets now is what nobody meets — the
/// gate asked again, whose words are the crate's.
pub(crate) fn ended(
    state: &Arc<State>,
    site: &Site,
    person: Option<&Person>,
    request: &Request,
) -> Response {
    let Some(seats) = &state.seats else {
        return quiet_line();
    };
    if let Some(person) = person {
        seats.end_login(person);
    }
    seats
        .gate(&auth_site(site), request.uri().path(), request.headers())
        .unwrap_or_else(quiet_line)
}

/// What nobody signed in gets for this read, when the session that `request`
/// came with has ended since: the gate asked again with the cookies as they
/// came. So it is for a browser that has signed in anew meanwhile, whose new
/// cookie the request does not have. None while the session lives.
///
/// It is asked of an answer that was made for a person, before it goes out: a
/// page, data, or the head of a stream. A write is not asked about, as it may
/// have been done, and the plain 401 would say that it was not.
pub(crate) fn signed_out_since(
    state: &Arc<State>,
    site: &Site,
    request: &Request,
) -> Option<Response> {
    if !matches!(*request.method(), Method::GET | Method::HEAD) {
        return None;
    }
    let seats = state.seats.as_ref()?;
    seats.gate(&auth_site(site), request.uri().path(), request.headers())
}

/// The site as the auth crate names it. A factory's own site is answered
/// before any session is asked for, and an annex view holds no session:
/// the gate's own 404 answers it, which is the crate's word, not the
/// program's.
fn auth_site(site: &Site) -> tehas_interface_auth::Site {
    match site {
        Site::Landing => tehas_interface_auth::Site::Industry,
        Site::Chat => tehas_interface_auth::Site::Chat,
        Site::Host { factory } => tehas_interface_auth::Site::Host(factory.clone()),
        Site::Factory { factory } => tehas_interface_auth::Site::Factory(factory.clone()),
        Site::AnnexView { annex } => tehas_interface_auth::Site::AnnexView(annex.clone()),
    }
}

/// The route is one of the site's, and nothing answers it yet
/// (tehas-app/tehas-interface#108): 501 and not 404, as the address is not
/// wrong. The files of [`web`] whose pages wait answer it, and `waiting.rs` of
/// the tests lists the routes. A start without sessions, which only tests
/// make, answers it on every path that is no file.
pub(crate) fn pages_not_served() -> Response {
    problem(
        StatusCode::NOT_IMPLEMENTED,
        "not-implemented",
        "the site's pages are not served yet",
    )
}

/// What a signed-in person meets under `/auth` where the sign-in has no
/// route: nothing is there.
fn nothing_else() -> axum::routing::MethodRouter {
    any(|request: Request| async move { web::not_found_of(request.uri().path()) })
}

/// Which of U1a's two arms answers this request: `Some` when it is a
/// `GET` of a path the site's own file table holds. A `POST` of a file's
/// path is no file — the server's table registers `GET` alone — so it
/// waits for the site's pages like any other path of it; and a path the
/// site's table does not hold is no file of this site, whatever another
/// site serves under it.
fn held_file(site: &Site, request: &Request) -> Option<Hand> {
    if request.method() != Method::GET {
        return None;
    }
    let path = request.uri().path();
    match site {
        Site::Landing | Site::Chat => pages::asset(path).map(|_| Hand::Pages),
        Site::Host { .. } => pages::ticket_asset(path).map(|_| Hand::Ticket),
        // An annex view's files are the views' own, and answered ahead
        // of here ([`crate::views`]): the copy holds them, not
        // the pages crate.
        Site::Factory { .. } | Site::AnnexView { .. } => None,
    }
}

/// The file arm of a site, picked by what the site is (the design's 1:
/// each site is one origin, and serves its own files).
enum Hand {
    /// Any file the pages load: the chat and the landing alike.
    Pages,
    /// The files of the ticket page alone: a host site.
    Ticket,
}

/// Whether this request asks one of the public routes industry keeps on
/// the people's sites: the senders' two routes — `POST` to
/// `/api/<factory>/messages` and the `GET` of a sender's own answer at
/// `/api/<factory>/messages/<id>` — and everything under `/host/` or
/// under `/annex/<name>/` on the landing site, the one industry answers
/// it on (the design's 2.5, industry's `docs/contract.md`). The prefixes
/// alone carry no route: what is under them is passed, and what is not
/// stands with the site's pages. A factory's own site and an annex's view
/// site are answered before this is asked.
fn public_route(site: &Site, request: &Request) -> bool {
    let path = request.uri().path();
    if under_host(path) || (*site == Site::Landing && under_annex(path)) {
        return true;
    }
    let parts: Vec<&str> = path
        .strip_prefix('/')
        .unwrap_or_default()
        .split('/')
        .collect();
    match (request.method(), parts.as_slice()) {
        (&Method::POST, ["api", factory, "messages"]) => !factory.is_empty(),
        (&Method::GET, ["api", factory, "messages", id]) => !factory.is_empty() && !id.is_empty(),
        _ => false,
    }
}

/// Whether `path` is one under `/host/`.
fn under_host(path: &str) -> bool {
    path.strip_prefix("/host/")
        .is_some_and(|rest| !rest.is_empty())
}

/// Whether `path` is one under `/annex/<name>/`, for any name of an annex's
/// shape. Which annexes there are, and whose key a call brings, industry says.
fn under_annex(path: &str) -> bool {
    path.strip_prefix("/annex/")
        .and_then(|rest| rest.split_once('/'))
        .is_some_and(|(name, rest)| Part::parse(name).is_ok() && !rest.is_empty())
}

/// Whether this path is a plain one: no hidden slash, dot or percent,
/// and no segment that climbs. The rule of industry's own site
/// (`crates/workshop/src/web.rs`, held by its files test at
/// `crates/server/tests/it/files.rs:548`), word for word: a path that
/// is not plain could pass one door as one route and reach another, so
/// it is refused before any routing, here as there.
fn plain_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    !["%2f", "%2e", "%25"]
        .iter()
        .any(|escape| lower.contains(escape))
        && !path
            .split('/')
            .any(|segment| segment == "." || segment == "..")
}

/// One public request, to endpoint 32 and back: the `Host`, the method,
/// the path with its query, the headers and the body go as they came, and
/// of the headers only the four the program owns are stripped — that is
/// the client's rule, with the framing ones (the design's 2.3). The
/// headers travel as their bytes: a header value is bytes on the wire,
/// the senders are webs third to this programme whose words it does not
/// read, and a value that is no UTF-8 goes on whole — like the answer's
/// unreadable values do on the way back (the design's 2.5). An industry
/// that cannot answer — no socket, silence, a 5xx — is the one quiet
/// line (the design's 2.6). The client answers two of the three itself,
/// the 5xx and the dead socket; it holds no clock, so a silent industry
/// hangs this call until the door's 15 s rule holds it with N3a — the
/// waiting is the door's to bring, and the tests beside endpoint 32 pin
/// the two the client answers. The one answer told apart from the rest
/// is the `signed-out` 401 (the design's 2.6): where a person was
/// riding, the call was theirs, and the problem of that type ends their
/// login everywhere at once, as industry's `end_login` does today. The
/// answer itself goes on as industry wrote it: the family is byte for
/// byte, and the ending is added beside it, not instead of it. Where no
/// session rode, nothing ends.
async fn through(state: &State, host: &str, riding: Option<Person>, request: Request) -> Response {
    let (parts, body) = request.into_parts();
    let path = match parts.uri.query() {
        Some(query) => format!("{}?{}", parts.uri.path(), query),
        None => parts.uri.path().to_owned(),
    };
    let mut headers = Vec::new();
    for (name, value) in &parts.headers {
        headers.push((name.as_str().to_owned(), value.as_bytes().to_vec()));
    }
    let call = PublicRequest {
        method: parts.method,
        host: host.to_owned(),
        path,
        headers,
        body: CallBody::new(body.map_err(box_it as fn(axum::Error) -> BoxError)),
    };
    match state.inside.public(call).await {
        Ok(answer) => match (&state.seats, riding) {
            // A 401 for a riding person is the one answer that speaks
            // of the session itself: its type is read, and the whole of
            // it rides on to the page as it came.
            (Some(seats), Some(person)) if answer.status == StatusCode::UNAUTHORIZED => {
                ended_or_carried(seats, &person, answer).await
            }
            _ => carried(answer),
        },
        // The quiet, whatever its shape: the client answers the 5xx and
        // the dead socket itself, and it holds no clock. No `signed-out`
        // error reaches here to end a session: the family's 4xx, that
        // 401 among them, arrive as answers (the client's rule), and
        // the ending reads them there, where the answer can ride on as
        // it came (the design's 2.6).
        // The words this program passes
        // here are the ones hyper already accepted, so a refusal to
        // assemble is made impossible by the accepted forms; what is
        // left besides industry's silence is a caller whose body broke
        // off mid-upload — and its socket is gone with it, so the line
        // is read by nobody but the record. The attribution of the
        // quiet gets its own words with N3's error line (pile).
        Err(_) => quiet_line(),
    }
}

/// How far of a 401's body is read to find its type: a problem is one
/// small document (the design's 2.6), and the crate's own body cap is
/// the same shape's measure. A 401 whose head is no problem within the
/// cap is no `signed-out`: it carries back as it came.
const PROBLEM_HEAD: usize = 64 << 10;

/// The 401 of a person's call, told apart from a route's own 401: the
/// problem of the type `signed-out` ends the riding login's sessions up to
/// the riding person's sign-in (the design's 2.6), and the answer says so
/// in its own words alone, so a word that says nothing of the credential
/// ends nothing. The whole of the answer carries back as industry wrote it:
/// the head the program read is chained before the rest of the body, and
/// what the person reads is the bytes that came.
async fn ended_or_carried(
    seats: &Arc<dyn Seats>,
    person: &Person,
    answer: PublicResponse,
) -> Response {
    let PublicResponse {
        status,
        headers,
        mut body,
    } = answer;
    let content_type = headers
        .iter()
        .find(|(name, _)| name == CONTENT_TYPE.as_str())
        .map(|(_, value)| value.clone());
    // Bytes that are no whole document yet say nothing: the read goes on.
    let ends = |head: &[u8]| is_signed_out(status, content_type.as_ref(), head);
    let mut head: Vec<u8> = Vec::new();
    while !ends(&head) && head.len() < PROBLEM_HEAD {
        match body.next_chunk().await {
            Ok(Some(chunk)) => head.extend_from_slice(&chunk),
            // The body ended, or it died on the way: what was read says
            // what it says, and the rest of the reading is the person's,
            // as it is for every answer that breaks off.
            Ok(None) | Err(_) => break,
        }
    }
    if ends(&head) {
        seats.end_login(person);
    }
    let mut builder = Response::builder().status(status);
    for (name, value) in headers {
        let Ok(name) = HeaderName::from_bytes(name.as_bytes()) else {
            return quiet_line();
        };
        builder = builder.header(name, value);
    }
    builder
        .body(Body::new(Chained {
            head: Bytes::from(head),
            handed: false,
            rest: body,
        }))
        .unwrap_or_else(|_| quiet_line())
}

/// The head of a 401 the program read for its type, handed on before the
/// rest of the answer's body: what the person reads are the bytes that
/// came, whether or not the program read the first of them (the design's
/// 2.5). A read of the head that reached no document within the cap ends
/// the read and not the answer: what was seen rides, and the person's
/// poll sees what the stream then says.
struct Chained {
    head: Bytes,
    /// Whether the head has been handed on: once whole, never again.
    handed: bool,
    rest: tehas_interface_inside::PublicBody,
}

impl hyper::body::Body for Chained {
    type Data = Bytes;
    type Error = tehas_interface_inside::Error;

    fn poll_frame(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<Frame<Bytes>, Self::Error>>> {
        let this = self.get_mut();
        if !this.handed {
            this.handed = true;
            if !this.head.is_empty() {
                return std::task::Poll::Ready(Some(Ok(Frame::data(std::mem::take(
                    &mut this.head,
                )))));
            }
        }
        std::pin::Pin::new(&mut this.rest).poll_frame(cx)
    }
}

/// The body's error, boxed for the client's transport.
fn box_it(e: axum::Error) -> BoxError {
    Box::new(e)
}

/// The answer of endpoint 32, carried back to the person as it stands:
/// the status industry answered, the headers as industry wrote them, and
/// the body handed on chunk by chunk (the design's 2.5). A header name
/// that cannot be a name is no answer at all: the quiet then, like every
/// word that cannot be spoken.
fn carried(answer: PublicResponse) -> Response {
    let mut builder = Response::builder().status(answer.status);
    for (name, value) in answer.headers {
        let Ok(name) = HeaderName::from_bytes(name.as_bytes()) else {
            return quiet_line();
        };
        builder = builder.header(name, value);
    }
    // The body of the answer is a body of the transport (the inside
    // crate forwards its frames as they are polled): the pass-through
    // buffers nothing on the people's side and holds no future of the
    // call across its polls (the design's 2.2) — a sender's whole
    // attachment may ride it while the program keeps no line of it.
    builder
        .body(Body::new(answer.body))
        .unwrap_or_else(|_| quiet_line())
}

/// The 503 line of a quiet industry: the page is drawn plain, and
/// sign-in is never blocked by it (the design's 2.6, rule 4). The unit's
/// pages keep this one line for a stream industry will not open; the
/// attribution of the quiet gets its own words with the door's error
/// line (pile), and they are not invented here.
pub(crate) fn quiet_line() -> Response {
    problem(
        StatusCode::SERVICE_UNAVAILABLE,
        "not-answering",
        "industry is not answering",
    )
}

/// One RFC 9457 problem, the shape of every error the program gives
/// (the design's 2.6).
fn problem(status: StatusCode, kind: &str, title: &str) -> Response {
    let body = serde_json::json!({
        "type": format!("https://interface.tehas/problems/{kind}"),
        "title": title,
        "status": status.as_u16(),
    });
    (
        status,
        [(CONTENT_TYPE, "application/problem+json")],
        body.to_string(),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sites that may frame a view, and the one tickets link to, are
    /// written as `hello` writes their origins: scheme, port and all.
    #[test]
    fn framing_and_ticket_links_go_by_the_whole_origin() {
        for (scheme, port) in [("http", ":8490"), ("https", "")] {
            let at = |name: &str| format!("{scheme}://{name}.example{port}");
            let origin = |name: &str, site: serde_json::Value| {
                let mut entry = site;
                entry["host"] = format!("{name}.example").into();
                entry["origin"] = at(name).into();
                entry
            };
            let hello: Hello = serde_json::from_value(serde_json::json!({
                "industry": "", "interface": "", "api": 1, "listen": "",
                "origins": [
                    origin("industry", serde_json::json!({"site": "landing"})),
                    origin("acme-host", serde_json::json!({"site": "host", "factory": "acme"})),
                    origin("acme", serde_json::json!({"site": "factory", "factory": "acme"})),
                ],
                "factories": ["acme"], "milestones": [],
                "adapter": {"label": "", "web_host": ""},
            }))
            .expect("a hello");
            let state = State::started(&hello, Path::new("/nowhere/ui.sock"));
            assert_eq!(state.view_ancestors, [at("industry"), at("acme")]);
            assert_eq!(state.landing, Some(at("industry")));
        }
    }
}
