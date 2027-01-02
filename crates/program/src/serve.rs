//! The people's listener: what the program answers of its own, and where
//! the rest goes. N1 is the shape of it: `/health` the program answers
//! itself while `hello` answers (the design's 2.5), the `Host` of every
//! other request picks its site (the design's 1), and the site answers
//! its pages. N3a lands the unit's seven of them — the landing page, the
//! room, `usage.json`, the live streams and the factory's three — behind
//! the gate, over the route table of the pages crate ([`web`]); what the
//! table holds and its unit has not landed yet is still the 501. A file
//! the site serves answers already, from U1a's arms in the server crate
//! (N4, #53); what is under `/host/` of a factory's own site is carried to
//! endpoint 32 and back as it stands, and the calls that programs make with
//! a key of their own are refused (N8, the design's 2.5).
//! The sessions and the gate are the program's since N6a (the design's
//! 3.1 and 3.2): the sign-in family under `/auth` answers on each site,
//! the gate of the crate answers what is not open to all before it reaches
//! the pages, and a `signed-out` answer of a person's call ends that
//! sign-in on every site at once, and the person's earlier ones unless it had
//! run out (the design's 2.6). An unknown `Host` is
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
use axum::extract::{self, Request};
use axum::http::Method;
use axum::http::header::{
    ALLOW, CACHE_CONTROL, CONTENT_TYPE, HOST, HeaderName, RETRY_AFTER, X_CONTENT_TYPE_OPTIONS,
};
use axum::http::{HeaderValue, StatusCode, Uri};
use axum::middleware::map_request_with_state;
use axum::response::{IntoResponse, Response};
use axum::routing::any;
use hyper::body::Body as _;
use tower_service::Service;

use tehas_interface_auth::Session;
use tehas_interface_auth::places::{Full, Place, Places, Size, Who};
use tehas_interface_auth::wants_data;
use tehas_interface_inside::{
    Error as InsideError, Inside, PublicRequest, PublicResponse, is_host,
};
use tehas_interface_model::hello::{Hello, OriginSite, Proxy};
use tehas_interface_model::usage::Book;
use tehas_interface_pages::pages;
use tehas_interface_server::{Clock, h_asset, h_ticket_asset};

use tehas_interface_auth::Person;

use crate::door::{self, Door};
use crate::leaving::{self, Stays, Until};
use crate::log::{Lines, Names};
use crate::looks::Looks;
use crate::named;
use crate::passed::{self, Held};
use crate::reader::{self, May, may_read};
use crate::relay;
use crate::sessions::{Seats, system_clock};
use crate::sites::{self, Origin, Site};
use crate::views::{OneCopy, OneRead};
use crate::visitor::{self, Way};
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
    /// The door to the internal API: what is under `/host/` of a factory's
    /// site is carried through it to endpoint 32 (N8, the design's 2.5). The path is the compiled one, or the fake's in the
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
    /// the pages that draw the token panel keep it there. It is for an
    /// industry that sends no colours with its numbers.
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
    /// not every round. The annexes' own lists are industry's to ask for
    /// ([`crate::views::Read::menu`]).
    pub(crate) views: tehas_interface_views::view_lists::Kept,
    /// What the log last said of the read of the annexes.
    pub(crate) annexes_said: crate::views::Said,
    /// What the log last said of the relay's calls.
    pub(crate) relay_said: crate::views::Said,
    /// The factories with a chat, in `hello`'s order: the ones the menu and
    /// the chat links name.
    pub(crate) factories: Vec<String>,
    /// The factories with a Milestones view.
    pub(crate) milestones: BTreeSet<String>,
    /// The people's proxy, as `hello` names it.
    proxy: Option<Proxy>,
    /// What the log says of the requests as they come in.
    arrivals: Lines,
    /// The names under another suffix that the log has named.
    strange: Names,
    /// The places of the calls that are passed on.
    passing: Places,
    /// The places of the pages and of the live streams.
    pub(crate) door: Door,
    /// The files of the views' sites that are on their way.
    pub(crate) one_copy: OneCopy,
    /// What the open live streams ask again and again.
    pub(crate) looks: Looks,
    /// The read of the annexes that the files of the views share.
    pub(crate) one_read: OneRead,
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
            Size::WHOLE,
        )
    }

    /// [`State::started`] with the people's sessions mounted beside it
    /// (N6a): the sign-in family answers, the gate answers before the
    /// pages do, and a `signed-out` answer of a person's call ends what the
    /// design's 2.6 says, on every site. With the sessions mounted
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
        size: Size,
    ) -> Arc<State> {
        State::make(hello, ui_sock, Some(seats), now, copies, size)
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
        size: Size,
    ) -> Arc<State> {
        let origins = sites::from_hello(hello);
        let landing = hello
            .origins
            .iter()
            .find(|origin| origin.site == OriginSite::Landing)
            .map(|origin| origin.origin.clone());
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
            annexes_said: crate::views::Said::of_annexes(),
            relay_said: crate::views::Said::of_relay(),
            factories: hello.factories.clone(),
            milestones: hello.milestones.iter().cloned().collect(),
            proxy: hello.proxy.proxy().cloned(),
            arrivals: Lines::default(),
            strange: Names::default(),
            passing: Places::new(passed::PLACES.at(size)),
            door: Door::of(size),
            one_copy: OneCopy::default(),
            looks: Looks::default(),
            one_read: OneRead::default(),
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
            Size::WHOLE,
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
    let arrives = map_request_with_state(Arc::clone(&state), arrives);
    Router::new()
        .route(
            "/health",
            any(move |request: Request| {
                let state = Arc::clone(&health_state);
                async move {
                    // A factory's own site has `/host/` and nothing else.
                    let host = host_of(&request);
                    let site = host.and_then(|host| sites::pick(&state.origins, &host));
                    if matches!(site, Some(Site::Factory { .. })) {
                        answer(&state, request).await
                    } else if !matches!(*request.method(), Method::GET | Method::HEAD) {
                        (StatusCode::METHOD_NOT_ALLOWED, [(ALLOW, "GET,HEAD")]).into_response()
                    } else if state.healthy() {
                        (
                            StatusCode::OK,
                            [
                                (CONTENT_TYPE, "text/plain; charset=utf-8"),
                                (CACHE_CONTROL, "no-cache"),
                                (X_CONTENT_TYPE_OPTIONS, "nosniff"),
                            ],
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
            async move {
                let stays = signed_in(&state, &request);
                let mut answer = answer(&state, request).await;
                if stays {
                    answer.extensions_mut().insert(Stays);
                }
                answer
            }
        })
        // Before all of them, so none sees what the proxy says of a request.
        .layer(arrives)
}

/// On a request that asked for its site by another name than the site's own, and
/// was not sent on for it yet.
#[derive(Clone, Copy)]
struct OtherName;

/// The last of the query of an address that a request by another name is sent on
/// to ([`to_its_own_name`]). A proxy in front of the people's one may write another
/// name into each request, also where the browser stands on the own one. Such a
/// request comes back with the mark under the other name, and is answered where it
/// is and not sent on for ever. It says nothing else, whoever writes it.
const SENT_ON: &str = "industry-sent-on=1";

/// `uri` without the mark, where it has it.
fn unmarked(uri: &Uri) -> Option<Uri> {
    let rest = uri.query()?.strip_suffix(SENT_ON)?;
    let at = match rest.strip_suffix('&') {
        Some(rest) => format!("{}?{rest}", uri.path()),
        None if rest.is_empty() => uri.path().to_owned(),
        None => return None,
    };
    let mut parts = uri.clone().into_parts();
    parts.path_and_query = Some(at.parse().ok()?);
    Uri::from_parts(parts).ok()
}

/// `request`, sent on to the same path and query of the own address of `site`, with
/// the mark.
fn to_its_own_name(state: &State, site: &Site, request: &Request) -> Response {
    let uri = request.uri();
    let at = match uri.query() {
        Some(query) if !query.is_empty() => format!("{}?{query}&{SENT_ON}", uri.path()),
        _ => format!("{}?{SENT_ON}", uri.path()),
    };
    let mut answer = web::front::sent_on(state, site, &at);
    let headers = answer.headers_mut();
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    answer
}

/// A request before anything reads it. What the people's proxy says of it is
/// taken off, whoever wrote it ([`visitor::of`]). What is left of that is whom
/// its places are counted against and, where it came through the proxy, the
/// site: the proxy serves whole names of its own list alone, under a suffix the
/// program does not know, so the first label says the site, and the `Host`
/// is the site's own name from here on. [`OtherName`] says that it was another.
async fn arrives(
    extract::State(state): extract::State<Arc<State>>,
    mut request: Request,
) -> Request {
    let peer = request.extensions().get().copied();
    let (who, way) = visitor::of(peer, request.headers_mut(), state.proxy.as_ref());
    request.extensions_mut().insert(who);
    if let Some(line) = way.line() {
        state.arrivals.say(line);
    }
    let Some(host) = host_of(&request) else {
        return request;
    };
    let Some(own) = sites::by_first_label(&state.origins, &host) else {
        return request;
    };
    let is_own = sites::pick(&state.origins, &host).is_some();
    let unmarked = unmarked(request.uri());
    let is_marked = unmarked.is_some();
    if let Some(uri) = unmarked {
        *request.uri_mut() = uri;
    }
    if way == Way::Proxy {
        if !is_own && !is_marked {
            request.extensions_mut().insert(OtherName);
        }
        if let Ok(own) = HeaderValue::from_str(own) {
            request.headers_mut().insert(HOST, own);
        }
    } else if !is_own && let Some(name) = state.strange.new_one(&host) {
        state.arrivals.say(&format!(
            "a request asked for {name}, which is not {own}, and did not come through a proxy \
             this program knows: its pages are answered 404"
        ));
    }
    request
}

/// Whether `request` brings a live session of the site it is for.
fn signed_in(state: &State, request: &Request) -> bool {
    let (Some(host), Some(seats)) = (host_of(request), &state.seats) else {
        return false;
    };
    sites::pick(&state.origins, &host)
        .and_then(|site| seats.session(&auth_site(site), request.headers()))
        .is_some()
}

/// The `Host` of `request`: the one it has, and only one that names a host.
fn host_of(request: &Request) -> Option<String> {
    let mut hosts = request.headers().get_all(HOST).iter();
    let (Some(host), None) = (hosts.next(), hosts.next()) else {
        return None;
    };
    let host = host.to_str().ok()?;
    is_host(host).then(|| host.to_owned())
}

/// One request. A press that names an id is told what became of that id, also
/// where a check refuses the request that brings it now.
async fn answer(state: &Arc<State>, request: Request) -> Response {
    let host = host_of(&request);
    let site = host.and_then(|host| sites::pick(&state.origins, &host));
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
/// what is under `/host/` of a factory's site is carried to endpoint 32; a
/// file the site serves answers from U1a's arms; and the rest of the site's
/// paths wait for its pages.
async fn answer_of(state: &Arc<State>, request: Request) -> Response {
    let Some(host) = host_of(&request) else {
        return problem(
            StatusCode::BAD_REQUEST,
            "bad-request",
            "the request needs one Host: a name, with a port or without",
        );
    };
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
            let relays = matches!(site, Site::Landing) && relay::is_route(request.uri().path());
            if !plain_path(request.uri().path()) {
                if relays {
                    return relay::refused_path();
                }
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
                    through(state, &host, request).await
                } else {
                    web::not_found_of(request.uri().path())
                };
            }
            // An annex's own view site is the views' (N5, #2528): it
            // reads no session and sets no cookie, so it is answered before
            // the person a press names, the refusal of programs, the gate,
            // the sign-in and every table. The files come from the
            // copy in the folder of the copies through the program's
            // `Vouched`, at the tag endpoint 30 pins now; every other
            // answer of the site is the views crate's one 404, but for a
            // path that is not plain, which is refused above.
            //
            // Each of its files is a read of industry's for nobody.
            if let Site::AnnexView { annex } = site {
                let who = visitor::noted(&request);
                // One that waits is let go when its browser goes, which is seen on a
                // plain `GET` alone: of a request with a body the connection is not
                // read on. The site answers no other than `GET`.
                let plain = *request.method() == Method::GET && request.body().is_end_stream();
                let place = if plain {
                    state.door.file(&who).await
                } else {
                    state.door.file_now(&who)
                };
                let until = match place {
                    Ok(place) => Until::new(place, request.extensions()),
                    Err(full) => return door::no_file(full, false),
                };
                let answer = crate::views::answer_site(state, annex, request).await;
                return leaving::held(answer, until);
            }
            // A call that a program makes with a key of its own is not for
            // this address, whoever sends it and whatever it names.
            if let Some(by) = programs_call(request.uri().path()) {
                return not_for_programs(&by);
            }
            // A press that names another person than the one signed in now
            // does nothing, whatever route it is for, nor does one that names
            // nobody ([`named`]).
            let presses = relays && *request.method() == Method::POST
                || state.tables.takes_press(site, &request);
            let now = || {
                let seats = state.seats.as_ref()?;
                let session = seats.session(&auth_site(site), request.headers())?;
                Some(session.person)
            };
            if let Some(answer) = named::refused(&request, presses, now) {
                return answer;
            }
            // The calls of a framed annex view. The relay checks the page and
            // the session itself, and answers a view in its own words.
            if relays {
                return relay::answer(state, request).await;
            }
            match held_file(site, &request) {
                // The files the pages load, from U1a's arms in the server
                // crate (#53): the chat and the landing answer any file their
                // pages load, a host site the files of the ticket page alone
                // (the design's 1). Files are open to all, so the gate does
                // not stand before them.
                // A visitor's large one has a place until it has left.
                Some(hand) => open_file(state, site, hand, request).await,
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

/// The file that `hand` answers. One that is larger than what the system keeps holds
/// a place of the visitors' files until it has left. It waits for one as a view's
/// file does, and as there one whose request has a body does not. Somebody signed in at
/// `site` has places of their own for it: a browser does not ask again for a script
/// that it was refused, so no visitor may hold up the files of their page.
async fn open_file(state: &Arc<State>, site: &Site, hand: Hand, request: Request) -> Response {
    let who = visitor::noted(&request);
    let headers = request.headers().clone();
    let waits = request.body().is_end_stream();
    let extensions = request.extensions().clone();
    let answer = match hand {
        Hand::Pages => h_asset(request).await,
        Hand::Ticket => h_ticket_asset(request).await,
    };
    if !leaving::is_large(&answer) {
        return answer;
    }
    let seats = state.seats.as_ref();
    let session = seats.and_then(|s| s.session(&auth_site(site), &headers));
    let place = match &session {
        Some(session) => state.door.persons_file(&session.person, waits).await,
        None => large_place(state, &who, waits).await,
    };
    match place {
        Ok(place) => leaving::held(answer, Until::new(place, &extensions)),
        Err(full) => door::no_file(full, session.is_some()),
    }
}

/// A place for a large answer that is ready. Whether a client has gone is seen of a
/// request without a body alone, so no other `waits` for one.
async fn large_place(state: &Arc<State>, who: &Who, waits: bool) -> Result<Place, Full> {
    if waits {
        state.door.file(who).await
    } else {
        state.door.file_now(who)
    }
}

/// What the sessions answer of a path that is no call of a program and no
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
///
/// A page that industry is asked for has a place first ([`crate::door`]). So
/// whoever finds none meets one answer, whatever the page
/// is and whether there is such a factory. A press waits for none: it has a place of
/// its own, or is refused, where its body is read ([`web`]).
///
/// A sign-in goes by the site's own name from its first step: a browser keeps the
/// cookie it begins with for the name it asked, and comes back to the own one. So
/// one that is asked for by another name is sent on to the same address there,
/// before anything is kept or asked for it.
async fn gated(state: &Arc<State>, site: &Site, request: Request) -> Response {
    // Asked only of a start that mounted the sessions; were it ever
    // asked without them, the answer is what a seatless start gives
    // every path of a known site anyway: the 501, not a panic.
    let Some(seats) = state.seats.as_ref() else {
        return pages_not_served();
    };
    let here = auth_site(site);
    let begins = request.method() == Method::GET && request.uri().path() == "/auth/signin";
    if begins && request.extensions().get::<OtherName>().is_some() {
        return to_its_own_name(state, site, &request);
    }
    if request.uri().path() == "/auth" || request.uri().path().starts_with("/auth/") {
        let session = seats.session(&here, request.headers());
        let person = web::person_of(session.as_ref());
        let _place = match request.uri().path() {
            // A signed-in person's code for an annex is asked of industry.
            "/auth/frame" if person.is_some() => {
                match state.door.page(person, &visitor::noted(&request)).await {
                    Ok(place) => Some(place),
                    Err(full) => {
                        return door::no_page(state, full, person.is_some(), request.uri().path());
                    }
                }
            }
            _ => None,
        };
        let mut router = seats.sign_in(here, nothing_else());
        // The crate's routers do not fail their own calls; a failure is
        // the one quiet line, like every word that cannot be spoken.
        return router.call(request).await.unwrap_or_else(|_| quiet_line());
    }
    let method = request.method().as_str();
    let follows = state.tables.follows(site, method, request.uri().path());
    let who = visitor::noted(&request);
    let mut until = None;
    if matches!(*request.method(), Method::GET | Method::HEAD) {
        let session = seats.session(&here, request.headers());
        // For nobody signed in the gate answers all the rest by itself.
        let asks = session.is_some() || follows.as_ref().is_some_and(|p| !p.wants_person);
        let person = web::person_of(session.as_ref());
        if asks {
            match state.door.page(person, &who).await {
                Ok(place) => {
                    until = Some((person.is_some(), Until::new(place, request.extensions())))
                }
                Err(full) => {
                    return door::no_page(state, full, person.is_some(), request.uri().path());
                }
            }
        }
    }
    let page = reader::wants_page(&request);
    let path = request.uri().path().to_owned();
    let waits = request.body().is_end_stream();
    let extensions = request.extensions().clone();
    let mut answer = gate_and_page(state, site, seats, follows, request).await;
    if page {
        answer = reader::checked_again(state, answer);
    }
    match until {
        // A stream has a place of its own.
        Some((true, until)) if !web::is_stream(&answer) => leaving::held(answer, until),
        // A visitor who reads slowly keeps no page from the next one: a large page
        // leaves in a place of the visitors' files.
        Some((false, until)) if !web::is_stream(&answer) && leaving::is_large(&answer) => {
            until.free();
            match large_place(state, &who, waits).await {
                Ok(place) => leaving::held(answer, Until::new(place, &extensions)),
                Err(full) => door::no_page(state, full, false, &path),
            }
        }
        Some((_, until)) => {
            until.free();
            answer
        }
        None => answer,
    }
}

/// What the gate says of `request`, and none where the person may go on. The gate
/// of the chat's and of a host's site hands a page's visitor off to the landing site
/// and takes them back with a cookie, which a browser keeps for the name it asked.
/// So by another name than the site's own they are first sent on to the same page
/// there ([`to_its_own_name`]). Only a `GET` is, and never a press.
fn gate(state: &State, site: &Site, seats: &Arc<dyn Seats>, request: &Request) -> Option<Response> {
    let here = auth_site(site);
    let path = request.uri().path();
    let is_page = request.method() == Method::GET && path.starts_with('/') && !wants_data(path);
    let hands_off = is_page && matches!(site, Site::Chat | Site::Host { .. });
    if hands_off
        && request.extensions().get::<OtherName>().is_some()
        && seats.session(&here, request.headers()).is_none()
    {
        return Some(to_its_own_name(state, site, request));
    }
    let back = state.tables.way_back(site, request);
    seats.gate(&here, path, &back, request.headers())
}

/// [`gated`], past the places: the gate, or what the page's repository asks for
/// in its place, and the page.
async fn gate_and_page(
    state: &Arc<State>,
    site: &Site,
    seats: &Arc<dyn Seats>,
    follows: Option<web::Follows>,
    request: Request,
) -> Response {
    let here = auth_site(site);
    if let Some(page) = follows {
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
            May::SignIn => gate(state, site, seats, &request).unwrap_or_else(quiet_line),
            May::NotReader => reader::not_a_reader(),
            May::Unsure => reader::unsure(),
            May::Shut(own) => reader::shut(own),
            May::Awaited => reader::awaited(),
        };
    }
    match gate(state, site, seats, &request) {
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
            None => gate(state, site, seats, &request).unwrap_or_else(quiet_line),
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
/// sessions of that person up to that sign-in end on every site at once, or those
/// of that one alone when its end was near (the design's 2.6), and what the person meets now is what nobody meets — the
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
    gate(state, site, seats, request).unwrap_or_else(quiet_line)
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
    gate(state, site, seats, request)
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

/// A program that asks with a key of its own.
enum Program {
    Annex,
    Sender,
}

/// The program that asks `path`, if it is one's: what is under `/annex/`, and the
/// senders' `/api/<factory>/messages` and what is under it. It is known in any
/// case of letters, with empty parts anywhere, and for any method, since the key
/// has come with it either way.
fn programs_call(path: &str) -> Option<Program> {
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    let is = |part: &str, word: &str| part.eq_ignore_ascii_case(word);
    match parts.as_slice() {
        [first, ..] if is(first, "annex") => Some(Program::Annex),
        [api, _, messages, ..] if is(api, "api") && is(messages, "messages") => {
            Some(Program::Sender)
        }
        _ => None,
    }
}

/// The answer to a [`programs_call`]: 404, as nothing is here, with a sentence
/// for whoever has set up such a program by hand. It is the same for every name,
/// factory and key, industry is not asked, and the body stays unread. It names no
/// address, as it is said to anybody.
fn not_for_programs(by: &Program) -> Response {
    let sentence = match by {
        Program::Annex => {
            "Annexes are not answered here. \
             The proxy in front has to send their calls to industry itself. Nothing was done."
        }
        Program::Sender => {
            "This address takes no messages from programs. \
             Who runs this industry can say which one does. Nothing was done."
        }
    };
    problem(StatusCode::NOT_FOUND, "not-for-programs", sentence)
}

/// Whether `path` is one under `/host/`.
fn under_host(path: &str) -> bool {
    path.strip_prefix("/host/")
        .is_some_and(|rest| !rest.is_empty())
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

/// One `GET` under `/host/`, to endpoint 32 and back. The `Host` is the
/// site's own name ([`arrives`]). The path
/// with its query and the headers go as they came, and of the headers only
/// those the program owns are stripped — that is the client's rule, with the
/// framing ones (the design's 2.3). The headers travel as their bytes, and a
/// value that is no UTF-8 goes on whole. A `GET` has no body that says
/// anything, so none goes on. It is for nobody: no session is looked for. An
/// answer of any status goes on whole, a 5xx with its words; an industry that
/// gives none is the one quiet line (the design's 2.6).
///
/// The call has one of a few places until its answer has ended, and the head
/// of the answer a time ([`passed`]).
async fn through(state: &State, host: &str, request: Request) -> Response {
    let (parts, _) = request.into_parts();
    let who = parts.extensions.get().cloned().unwrap_or(Who::Unnamed);
    let place = match state.passing.take(&who) {
        Ok(place) => place,
        Err(full) => return too_many(full),
    };
    let path = match parts.uri.query() {
        Some(query) => format!("{}?{}", parts.uri.path(), query),
        None => parts.uri.path().to_owned(),
    };
    let mut headers = Vec::new();
    for (name, value) in &parts.headers {
        headers.push((name.as_str().to_owned(), value.as_bytes().to_vec()));
    }
    let call = PublicRequest::new(parts.method, host, path).headers(headers);
    match passed::answered(state.inside.public(call)).await {
        Some(Ok(answer)) => carried(answer, Until::new(place, &parts.extensions)),
        Some(Err(InsideError::Broken(_))) => problem(
            StatusCode::BAD_GATEWAY,
            "no-answer",
            "industry broke off before it answered",
        ),
        // The words this program passes here are the ones hyper already
        // accepted, so what is left is industry's silence.
        Some(Err(_)) => quiet_line(),
        None => problem(
            StatusCode::GATEWAY_TIMEOUT,
            "no-answer",
            "industry did not answer in 45 seconds",
        ),
    }
}

/// A passed-on call that has no place.
fn too_many(full: Full) -> Response {
    let (status, title) = match full {
        Full::Share => (
            StatusCode::TOO_MANY_REQUESTS,
            "Many calls are under way, some of them from your network. Nothing was done. Try again in a few seconds.",
        ),
        Full::All => (
            StatusCode::SERVICE_UNAVAILABLE,
            "Many calls are under way. Nothing was done. Try again in a few seconds.",
        ),
    };
    let mut answer = problem(status, "too-many", title);
    let headers = answer.headers_mut();
    headers.insert(RETRY_AFTER, HeaderValue::from_static("2"));
    answer
}

/// The answer of endpoint 32, carried back to the person as it stands:
/// the status industry answered, the headers as industry wrote them, and
/// the body handed on chunk by chunk (the design's 2.5). A header name
/// that cannot be a name is no answer at all: the quiet then, like every
/// word that cannot be spoken.
fn carried(answer: PublicResponse, until: Until) -> Response {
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
    // call across its polls (the design's 2.2).
    builder
        .body(Body::new(Held::new(answer.body, until)))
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
        [
            (CONTENT_TYPE, "application/problem+json"),
            (CACHE_CONTROL, "no-cache"),
            (X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        body.to_string(),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The landing site, which alone may frame a view and which tickets link
    /// to, is written as `hello` writes its origin: scheme, port and all.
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
                    origin("beta", serde_json::json!({"site": "factory", "factory": "beta"})),
                ],
                "factories": ["acme", "beta"], "milestones": [],
                "adapter": {"label": "", "web_host": ""},
            }))
            .expect("a hello");
            let state = State::started(&hello, Path::new("/nowhere/ui.sock"));
            assert_eq!(state.landing, Some(at("industry")));
        }
    }

    /// Every file that is open to all, as the program serves it to a visitor: a large
    /// one has a place until its connection has written it, and a small one none.
    #[tokio::test]
    async fn each_large_file_that_is_open_to_all_has_a_place() {
        let hello = serde_json::json!({
            "industry": "", "interface": "", "api": 1, "listen": "", "origins": [],
            "factories": [], "milestones": [], "adapter": {"label": "", "web_host": ""},
        });
        let hello: Hello = serde_json::from_value(hello).expect("a hello");
        let state = State::started(&hello, Path::new("/nowhere/ui.sock"));
        let paths = tehas_interface_pages::assets::FILES
            .iter()
            .map(|file| file.path);
        let paths: BTreeSet<&str> = paths
            .chain(
                tehas_interface_pages::assets::PLAIN
                    .iter()
                    .map(|(at, _)| *at),
            )
            .collect();
        let mut large = 0;
        for path in paths {
            let factory = "acme".into();
            for (site, hand) in [
                (Site::Landing, Hand::Pages),
                (Site::Host { factory }, Hand::Ticket),
            ] {
                let request = Request::builder().uri(path).body(Body::empty());
                let mut request = request.expect("a request");
                let connection = leaving::Leaving::default();
                request.extensions_mut().insert(connection.clone());
                let answer = open_file(&state, &site, hand, request).await;
                let bytes = answer.body().size_hint().exact().expect("a length");
                let held = usize::from(bytes > 65_536);
                assert_eq!(
                    state.door.large_ones(),
                    held,
                    "places held by {path} of {bytes} bytes on its way"
                );
                large += held;
                drop(answer);
                assert_eq!(
                    state.door.large_ones(),
                    held,
                    "places held by {path} that is not written yet"
                );
                connection.clear();
                assert_eq!(
                    state.door.large_ones(),
                    0,
                    "{path} has left and holds a place"
                );
            }
        }
        assert!(large >= 2, "{large}");
    }
}
