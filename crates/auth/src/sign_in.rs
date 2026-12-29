//! The answers under `/auth`, and the gate's: tehas-industry's handlers,
//! copied, over the seams in place of its `App`.

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::{Request as AxumRequest, State};
use axum::http::header::{self, HeaderMap};
use axum::http::{Response, StatusCode};
use axum::middleware::map_response;
use axum::routing::{MethodRouter, any, get, post};
use interface_pages::pages;
use tehas_interface_routes::{Audience, Kind, Methods, Part, Prefix, Registration};
use tokio::runtime::Handle;
use tower_service::Service;

use crate::answers::{
    Out, busy, error, frame_page, kept_by_nobody, not_found, only, page, param, redirect, setting,
    sign_in_failed,
};
use crate::auth::{self, lock};
use crate::names;
use crate::places::{Full, Places, Rule, Size, Who};
use crate::sessions::Session;
use crate::{Auth, Exchange, Framed, Given, Person, Secret, Told};

/// Which of our sites a request is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Site {
    Chat,
    /// The landing site.
    Industry,
    /// A factory of `[workshop]`, by its name: `/host/` of its own name,
    /// which holds no session.
    Factory(String),
    /// A factory's host site, by the factory's name: `<factory><label>`.
    Host(String),
    /// An annex's view site, by the annex's name: `<annex>-view`, where its
    /// embedded plugin files are served read only from the vouched copy,
    /// with no session and no cookie.
    AnnexView(String),
}

/// The starts under way at once: each waits for the provider's address.
const STARTS: Rule = Rule::of(32, 4);
/// The trades under way at once. They have places of their own, so whoever only
/// starts sign-ins never stops one that comes back.
const TRADES: Rule = Rule::of(64, 8);
/// The connections that sign-ins under way hold at the most.
pub const SIGN_INS: usize = STARTS.all + TRADES.all;

/// The same in a program of `size`. Signing in is what everybody must be able to do,
/// so of a small program each of the two tables keeps an eighth.
#[must_use]
pub fn sign_ins(size: Size) -> usize {
    STARTS.at_an_eighth(size).all + TRADES.at_an_eighth(size).all
}

/// How many handles industry is told of at once that they are used no more.
const TELLING: usize = 4;
/// How many more wait to be told of. One more, and the oldest is left out.
const TO_TELL: usize = 1024;

/// The people whose handles are used no more, until industry is told.
#[derive(Default)]
struct ToTell {
    waiting: VecDeque<Person>,
    /// How many tasks tell of one after the other, [`TELLING`] at most.
    telling: usize,
}

/// The sign-in of all our sites.
pub struct SignIn<E: Exchange> {
    given: Given<E>,
    starts: Places,
    trades: Places,
    to_tell: Mutex<ToTell>,
}

/// Why [`SignIn::finish`] opened no session.
enum Failed {
    /// The sentence for the person. This way back is over.
    Over(String),
    /// Too many are under way. The state and its cookie are as good as before.
    Busy(Full),
}

impl<E: Exchange> fmt::Debug for SignIn<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("SignIn").field(&self.given).finish()
    }
}

/// The routes [`SignIn::router`] answers, for a table of the server crate:
/// two core routes of `part`, open to all and for every method.
pub fn auth_routes(part: &Part) -> Vec<Registration> {
    let route = |prefix| Registration {
        prefix: Prefix::parse(prefix).expect("a plain path"),
        part: part.clone(),
        kind: Kind::Core,
        methods: Methods::Any,
        audience: Audience::Public,
        stream: false,
    };
    vec![route("/auth"), route("/auth/")]
}

/// The sign-in on one site.
struct Here<E: Exchange> {
    sign_in: Arc<SignIn<E>>,
    site: Site,
    past: MethodRouter,
}

type On<E> = State<Arc<Here<E>>>;

/// On an answer of the tail ([`h_auth_other`]).
#[derive(Clone)]
struct OfTheTail;

/// What the finished table answers. Whatever a route of it says has a code, a state,
/// a nonce or a session in it, or may have one in the address it was asked by, so
/// nobody keeps it ([`kept_by_nobody`]), by whichever way the route came into the
/// table. The tail answers what is no route of the sign-in's, and says itself what
/// may be kept.
async fn sent(mut r: Response<Out>) -> Response<Out> {
    match r.extensions_mut().remove::<OfTheTail>() {
        Some(OfTheTail) => r,
        None => kept_by_nobody(r),
    }
}

/// The sign-in's table: each of the six routes once, with the method it ever
/// answered, and every other `/auth` spelling and method to the tail: a
/// registered path asked with another method reaches `h_auth_other` and the
/// tail, not a 405. The bare `/auth/` matches no pattern (matchit's
/// `{*rest}` does not take an empty rest), so the fallback has it.
fn auth_router<E: Exchange>() -> Router<Arc<Here<E>>> {
    let other = h_auth_other::<E>;
    Router::new()
        .route("/auth/take", get(h_take::<E>).head(other).fallback(other))
        .route("/auth/signout", post(h_signout::<E>).fallback(other))
        .route("/auth/frame", get(h_frame::<E>).head(other).fallback(other))
        .route("/auth/pass", get(h_pass::<E>).head(other).fallback(other))
        .route(
            "/auth/signin",
            get(h_signin::<E>).head(other).fallback(other),
        )
        .route(
            "/auth/callback",
            get(h_callback::<E>).head(other).fallback(other),
        )
        .route("/auth", any(other))
        .route("/auth/{*rest}", any(other))
        .fallback(other)
}

/// The request's cookies, as the one `Cookie` header a browser sends. Each pair
/// is read by itself: one that is not ASCII is left out, and none is mended
/// into another.
fn cookies_in(headers: &HeaderMap) -> Option<String> {
    let mut pairs = headers
        .get_all(header::COOKIE)
        .iter()
        .flat_map(|line| line.as_bytes().split(|b| *b == b';'))
        .filter(|pair| pair.is_ascii())
        .filter_map(|pair| std::str::from_utf8(pair).ok())
        .peekable();
    pairs.peek()?;
    Some(pairs.collect::<Vec<_>>().join(";"))
}

/// Whom the sign-in of `req` is counted against, as the caller of the router
/// says among the request's extensions.
fn who_of(req: &AxumRequest) -> Who {
    req.extensions().get().cloned().unwrap_or(Who::Unnamed)
}

fn query_of(req: &AxumRequest) -> &str {
    req.uri().query().unwrap_or("")
}

/// `/auth/take`: the landing site's code traded for the site's session, on
/// the chat site and on a host site, each with its own cookie. Another sign-in
/// that the site's cookie names ends, and industry is told, whose answer nobody
/// waits for. Another site falls to the tail.
async fn h_take<E: Exchange>(State(on): On<E>, req: AxumRequest) -> Response<Out> {
    if !matches!(on.site, Site::Chat | Site::Host(_)) {
        return on.gate_after_arms(req).await;
    }
    let Some(here) = on.sign_in.here(&on.site) else {
        return on.gate_after_arms(req).await;
    };
    let cookie = cookies_in(req.headers());
    let cookie = cookie.as_deref();
    let code = param(query_of(&req), "code").unwrap_or("");
    let auth = on.sign_in.auth();
    let state = auth.state_of(code);
    match auth.take(&here, code, cookie, on.sign_in.now()) {
        Ok((id, back)) => {
            on.sign_in.tell();
            let spent = if matches!(on.site, Site::Host(_)) {
                auth::clear_host_site_nonce(&here)
            } else {
                auth::clear_nonce(&here)
            };
            let cookies = [auth::set_cookie(&here, &id), spent];
            redirect(&format!("{here}{back}"), &cookies)
        }
        Err(e) => {
            // A page of the chat asks for a hand-off by itself. A host site
            // has no front page, so its people begin on the landing site.
            let (again, spent) = if matches!(on.site, Site::Host(_)) {
                let landing = auth.sites.site(false);
                (format!("{landing}/"), auth::clear_host_site_nonce(&here))
            } else {
                ("/".to_owned(), auth::clear_nonce(&here))
            };
            let r = sign_in_failed(req.headers(), StatusCode::BAD_REQUEST, &e, &again);
            on.sign_in
                .refused("the hand-off, taken on the site that asked");
            on.way_back_over(r, &here, state.as_deref(), cookie, &spent)
        }
    }
}

/// `/auth/signout`: the site's session ends and its cookie is cleared,
/// from the site itself alone, and industry is told, whose answer nobody waits
/// for; a host site ends at the factory's own front page. A factory site falls
/// to the tail, which has none of this.
async fn h_signout<E: Exchange>(State(on): On<E>, req: AxumRequest) -> Response<Out> {
    if matches!(on.site, Site::Factory(_)) {
        return on.gate_after_arms(req).await;
    }
    let Some(here) = on.sign_in.here(&on.site) else {
        return on.gate_after_arms(req).await;
    };
    if !auth::same_origin(origin_of(req.headers()), &here) {
        return error(StatusCode::FORBIDDEN, "sign out from the site itself");
    }
    let cookie = cookies_in(req.headers());
    let cookie = cookie.as_deref();
    let auth = on.sign_in.auth();
    auth.sign_out_at(&here, cookie);
    on.sign_in.tell();
    if let Site::Host(f) = &on.site {
        // The factory's own front page, which is not ours: the host
        // site has no front page.
        let to = auth.factory_site(f).unwrap_or_else(|| here.clone());
        return redirect(&format!("{to}/"), &[auth::clear_cookie(&here)]);
    }
    redirect(&format!("{here}/"), &[auth::clear_cookie(&here)])
}

/// `/auth/frame`: the one-use code for an annex's page, on the landing site
/// alone; the tail answers another site. This arm waits on industry.
async fn h_frame<E: Exchange>(State(on): On<E>, req: AxumRequest) -> Response<Out> {
    if on.site != Site::Industry {
        return on.gate_after_arms(req).await;
    }
    let (query, headers) = (query_of(&req).to_owned(), req.headers().clone());
    drop(req);
    on.sign_in.frame(&query, &headers).await
}

/// `/auth/pass`: the hand-off's state traded for a code, on the landing site
/// alone.
async fn h_pass<E: Exchange>(State(on): On<E>, req: AxumRequest) -> Response<Out> {
    if on.site != Site::Industry {
        return on.gate_after_arms(req).await;
    }
    let cookie = cookies_in(req.headers());
    let cookie = cookie.as_deref();
    let state = param(query_of(&req), "state").unwrap_or("");
    match on.sign_in.auth().pass(state, cookie, on.sign_in.now()) {
        Ok(Some(to)) => redirect(&to, &[]),
        Ok(None) => {
            let back = format!("/auth/pass?state={}", auth::form(state));
            page(pages::signin(
                &format!("/auth/signin?back={}", auth::form(&back)),
                None,
            ))
        }
        Err(e) => {
            on.sign_in
                .refused("the hand-off, asked of the landing site");
            sign_in_failed(req.headers(), StatusCode::BAD_REQUEST, &e, "/")
        }
    }
}

/// `/auth/signin`: the provider's sign-in starts, on the landing site and the
/// chat site, each signing in through its own site; a host site signs in
/// by the hand-off alone, so the tail answers it. The nonce is set with the
/// address alone. This arm waits on industry, and has a place for as long:
/// it goes with the request.
///
/// Led here by another website, a person gets the sign-in page first, whose
/// button starts it with the same way back. That page takes no place.
async fn h_signin<E: Exchange>(State(on): On<E>, req: AxumRequest) -> Response<Out> {
    if !matches!(on.site, Site::Industry | Site::Chat) {
        return on.gate_after_arms(req).await;
    }
    let Some(here) = on.sign_in.here(&on.site) else {
        return on.gate_after_arms(req).await;
    };
    let back_path = param(query_of(&req), "back").and_then(auth::unform);
    let back = auth::back_of(back_path.as_deref());
    let again = format!("/auth/signin?back={}", auth::form(&back));
    if from_another_website(req.headers()) {
        return page(pages::signin(&again, None));
    }
    let given = &on.sign_in.given;
    let headers = req.headers().clone();
    let _place = match on.sign_in.starts.take(&who_of(&req)) {
        Ok(place) => place,
        Err(full) => {
            on.sign_in.refused("the start, with too many under way");
            return busy(&headers, full);
        }
    };
    drop(req);
    let cannot = |why: &str| sign_in_failed(&headers, StatusCode::SERVICE_UNAVAILABLE, why, &again);
    let start = match given.auth.start(&here, &back, on.sign_in.now()) {
        Ok(s) => s,
        Err(e) => {
            on.sign_in.refused("the start");
            return cannot(&e);
        }
    };
    match given.exchange.link(&here, &start.state).await {
        Ok(url) => redirect(&url, &[auth::nonce_cookie(&here, &start.nonce)]),
        Err(e) => cannot(&e),
    }
}

/// `/auth/callback`: the provider's answer, the person's session opened, on
/// the two sites that sign in through it. This arm waits on the provider.
async fn h_callback<E: Exchange>(State(on): On<E>, req: AxumRequest) -> Response<Out> {
    if !matches!(on.site, Site::Industry | Site::Chat) {
        return on.gate_after_arms(req).await;
    }
    let Some(here) = on.sign_in.here(&on.site) else {
        return on.gate_after_arms(req).await;
    };
    // Taken out of the request before the wait, which its body may not cross.
    let cookie = cookies_in(req.headers());
    let query = query_of(&req).to_owned();
    let headers = req.headers().clone();
    let who = who_of(&req);
    drop(req);
    let code = param(&query, "code").unwrap_or("");
    let state = param(&query, "state").unwrap_or("");
    let finished = on
        .sign_in
        .finish(&here, code, state, cookie.as_deref(), &who)
        .await;
    match finished {
        Ok((id, back)) => redirect(
            &format!("{here}{back}"),
            &[auth::set_cookie(&here, &id), auth::clear_nonce(&here)],
        ),
        // Nothing is used up and no cookie is cleared, so the same address
        // finishes the sign-in a little later.
        Err(Failed::Busy(full)) => busy(&headers, full),
        Err(Failed::Over(e)) => {
            let again = "/auth/signin?back=%2F";
            let r = sign_in_failed(&headers, StatusCode::BAD_REQUEST, &e, again);
            let spent = auth::clear_nonce(&here);
            on.way_back_over(r, &here, Some(state), cookie.as_deref(), &spent)
        }
    }
}

/// The tail's own handler: every `/auth` spelling a registered path is
/// not, and every method another path's arm refuses. The gate's tail
/// answers; a signed-in person goes on to what is past the sign-in.
async fn h_auth_other<E: Exchange>(State(on): On<E>, req: AxumRequest) -> Response<Out> {
    let mut r = on.gate_after_arms(req).await;
    r.extensions_mut().insert(OfTheTail);
    r
}

impl<E: Exchange> Here<E> {
    /// The answer `r` to a way back with `state` that failed. The nonce goes
    /// with it when it is that state's, so each is good for one way back. One of
    /// another sign-in stays: the browser holds the latest of those it began in
    /// all its tabs, and an earlier one that comes back leaves it as it was.
    fn way_back_over(
        &self,
        r: Response<Out>,
        here: &str,
        state: Option<&str>,
        cookie: Option<&str>,
        spent: &str,
    ) -> Response<Out> {
        let auth = self.sign_in.auth();
        if state.is_some_and(|s| auth.is_nonce_of(here, s, cookie)) {
            setting(r, spent)
        } else {
            r
        }
    }

    /// A refused sign-in arm: the tail's answer, or that of what is past the
    /// sign-in when the person is signed in.
    async fn gate_after_arms(&self, req: AxumRequest) -> Response<Out> {
        match self
            .sign_in
            .gate(&self.site, req.uri().path(), req.headers())
        {
            Some(r) => r,
            None => {
                let Ok(r) = self.past.clone().call(req).await;
                r
            }
        }
    }
}

fn origin_of(headers: &HeaderMap) -> Option<&str> {
    headers.get(header::ORIGIN).and_then(|o| o.to_str().ok())
}

/// Whether the browser says that another website led it here. The sites of one
/// industry are one website to it (`same-site`), and a typed address is of none
/// (`none`). An older browser says nothing, nor does any browser over plain
/// http, and that counts as no.
fn from_another_website(headers: &HeaderMap) -> bool {
    let said = headers.get_all("sec-fetch-site");
    said.iter().any(|site| site == "cross-site")
}

impl<E: Exchange> SignIn<E> {
    /// The sign-in of a program of `size`.
    pub fn new(given: Given<E>, size: Size) -> Arc<SignIn<E>> {
        Arc::new(SignIn {
            given,
            starts: Places::new(STARTS.at_an_eighth(size)),
            trades: Places::new(TRADES.at_an_eighth(size)),
            to_tell: Mutex::default(),
        })
    }

    /// The sessions themselves. To end a login, ask [`SignIn::end_login`],
    /// which tells industry too.
    pub fn auth(&self) -> &Arc<Auth> {
        &self.given.auth
    }

    fn now(&self) -> i64 {
        (self.given.clock)()
    }

    /// Says in the caller's log that a sign-in was refused at `step`.
    fn refused(&self, step: &'static str) {
        (self.given.log)(step);
    }

    /// Industry was asked with the handle of `person` and answered that the
    /// provider no longer takes their credential: ends the sessions of that
    /// person up to that sign-in, on every site, and tells industry of each
    /// handle they had. A later sign-in stays. When the credential has run out,
    /// that sign-in ends alone. When no session with that handle lives any more,
    /// the answer ends nothing ([`Auth::end_login_in`]).
    pub fn end_login(self: &Arc<Self>, person: &Person) {
        self.auth().end_login_in(person, self.now());
        self.tell();
    }

    /// Ends every session past its time and tells industry, also when nobody
    /// asks for one. For the program to call now and then.
    pub fn sweep(self: &Arc<Self>) {
        self.auth().sweep(self.now());
        self.tell();
    }

    /// Tells industry of each handle that has no session left.
    fn tell(self: &Arc<Self>) {
        for person in self.auth().dropped() {
            self.give_back(person);
        }
    }

    /// Tells industry that the person's handle is used no more, beside
    /// whatever goes on here, a few at a time. A runtime that is going down
    /// tells nobody.
    fn give_back(self: &Arc<Self>, person: Person) {
        if Handle::try_current().is_err() {
            return;
        }
        let left_out = {
            let mut to_tell = lock(&self.to_tell);
            to_tell.waiting.push_back(person);
            let over = to_tell.waiting.len() > TO_TELL;
            over.then(|| to_tell.waiting.pop_front())
        };
        if left_out.is_some() {
            self.given.exchange.not_told();
        }
        self.telling();
    }

    /// Begins to tell of those who wait, unless enough tasks do.
    fn telling(self: &Arc<Self>) {
        let Ok(runtime) = Handle::try_current() else {
            return;
        };
        {
            let mut to_tell = lock(&self.to_tell);
            if to_tell.telling >= TELLING || to_tell.waiting.is_empty() {
                return;
            }
            to_tell.telling += 1;
        }
        let telling = Telling {
            sign_in: Arc::clone(self),
            begun: false,
            counted: true,
        };
        runtime.spawn(async move {
            // The task has the whole of it, so that its end is the task's.
            let mut telling = telling;
            telling.begun = true;
            let me = Arc::clone(&telling.sign_in);
            loop {
                let next = {
                    let mut to_tell = lock(&me.to_tell);
                    let next = to_tell.waiting.pop_front();
                    if next.is_none() {
                        // At once with the look: who comes after it finds a
                        // task less, and begins one.
                        to_tell.telling -= 1;
                        telling.counted = false;
                    }
                    next
                };
                let Some(person) = next else { break };
                if me.given.exchange.sign_out(&person).await == Told::SignedOut {
                    me.auth().end_login(&person, me.now());
                    me.tell();
                }
            }
        });
    }

    /// The answers under `/auth` on `site`. `past` is the rest of the site,
    /// asked for what is no route of the sign-in and only for a person signed
    /// in there. Asked for another path, the router does the same.
    pub fn router(self: &Arc<Self>, site: Site, past: MethodRouter) -> Router {
        let here = Here {
            sign_in: Arc::clone(self),
            site,
            past,
        };
        // Last of all, so that no route of the table is without it.
        let table = auth_router().layer(map_response(sent));
        table.with_state(Arc::new(here))
    }

    /// Whether the person reaching `path` on `site` has a live session, and
    /// the answer when they have none: a 401 for data, the hand-off on the
    /// chat and the host sites, the sign-in page on the landing site. `None`
    /// lets the request on. A live session's clock starts again.
    ///
    /// A site that holds no session answers a plain 404, so what it serves
    /// to all is not asked here.
    pub fn gate(
        self: &Arc<Self>,
        site: &Site,
        path: &str,
        headers: &HeaderMap,
    ) -> Option<Response<Out>> {
        self.gate_back(site, path, path, headers)
    }

    /// [`SignIn::gate`], where the person comes back to `back` after the
    /// sign-in: `path` with its query, as it was asked. One that
    /// [`back_of`](auth::back_of) refuses is refused whole, and they come back
    /// to `path` alone.
    pub fn gate_back(
        self: &Arc<Self>,
        site: &Site,
        path: &str,
        back: &str,
        headers: &HeaderMap,
    ) -> Option<Response<Out>> {
        let is_back = auth::back_of(Some(back)) == back;
        let back = if is_back { back } else { path };
        let auth = self.auth();
        let cookie = cookies_in(headers);
        let cookie = cookie.as_deref();
        let here = match self.here(site) {
            Some(h) => h,
            None => return Some(not_found()),
        };
        let host = matches!(site, Site::Host(_));
        let person = auth.person_at(&here, cookie, self.now());
        self.tell();
        if person.is_some() {
            return None;
        }
        if auth::wants_data(path) {
            return Some(error(StatusCode::UNAUTHORIZED, "sign in first"));
        }
        if *site == Site::Chat || host {
            // Signed in on the landing site is signed in here.
            let asked = auth.ask(&here, &auth::back_of(Some(back)), self.now());
            return Some(kept_by_nobody(match asked {
                Ok(s) if host => redirect(&s.url, &[auth::host_site_nonce_cookie(&here, &s.nonce)]),
                Ok(s) => redirect(&s.url, &[auth::nonce_cookie(&here, &s.nonce)]),
                Err(e) => error(StatusCode::SERVICE_UNAVAILABLE, &e),
            }));
        }
        let href = format!("/auth/signin?back={}", auth::form(back));
        let shell = (self.given.bar)(path);
        Some(page(pages::signin(&href, Some(&shell))))
    }

    /// The site's own origin, that holds its cookie. `None` where the site
    /// holds no session.
    pub(crate) fn here(&self, site: &Site) -> Option<String> {
        // Each site holds a cookie of its own; the chat's and each host
        // site's come from the landing site's session (auth.rs).
        match site {
            Site::Factory(_) | Site::AnnexView(_) => None,
            Site::Host(f) => self.auth().host_site(f),
            _ => Some(self.auth().sites.site(*site == Site::Chat)),
        }
    }

    /// Who signed in on `site` with the request's cookie. A host site reads
    /// its own cookie; a factory site has none. A use of the session: its
    /// clock starts again.
    pub fn person(self: &Arc<Self>, site: &Site, headers: &HeaderMap) -> Option<Person> {
        self.session(site, headers).map(|s| s.person)
    }

    /// [`SignIn::person`] with the id of their session, to ask later whether
    /// it lives ([`SignIn::alive`]).
    pub fn session(self: &Arc<Self>, site: &Site, headers: &HeaderMap) -> Option<Session> {
        let cookie = cookies_in(headers)?;
        let cookie = cookie.as_str();
        let here = self.here(site)?;
        let person = self.auth().person_at(&here, Some(cookie), self.now());
        self.tell();
        let person = person?;
        let id = auth::session_of(&here, cookie)?;
        Some(Session {
            person,
            id: Secret::new(id),
        })
    }

    /// Whether the session is live. Not a use of it. An open stream asks this
    /// at each of its checks, and ends with the session.
    pub fn alive(self: &Arc<Self>, session: &Session) -> bool {
        let live = self.auth().alive(session.id.expose(), self.now());
        self.tell();
        live
    }

    /// Refuses a write that does not come from the site it was sent to, the
    /// chat site, the landing site or a host site, itself. The session cookie
    /// is SameSite=Lax, so a form on a sibling site would carry it: only the
    /// Origin header tells the two apart.
    pub fn check_origin(&self, site: &Site, headers: &HeaderMap) -> Result<(), Box<Response<Out>>> {
        let here = self.here(site);
        if here.is_some_and(|s| auth::same_origin(origin_of(headers), &s)) {
            Ok(())
        } else {
            let why = "press from the site itself";
            Err(Box::new(error(StatusCode::FORBIDDEN, why)))
        }
    }

    /// The provider's answer on `here`: the state checked, then the code
    /// traded for the person and their session opened. Returns the session id
    /// and the path back.
    ///
    /// The trade is a task of its own. When the browser goes, the server drops
    /// this call and not the task, and the [`Fresh`] nobody takes gives its
    /// handle back. The task has the trade's place, until it ends, also when it
    /// breaks. The place is taken once the state and its browser are known to be
    /// good, so junk takes none, and before the state is used up.
    ///
    /// The browser gets the new session's cookie in place of the one it
    /// brought, so the session it brought ends, on every site it was handed to.
    /// A sign-in that fails ends nothing.
    async fn finish(
        self: &Arc<Self>,
        here: &str,
        code: &str,
        state: &str,
        cookie: Option<&str>,
        who: &Who,
    ) -> Result<(String, String), Failed> {
        let odd = |why| {
            self.refused("the way back from the provider");
            Failed::Over(why)
        };
        let (auth, now) = (self.auth(), self.now());
        auth.may_finish(here, state, cookie, now).map_err(odd)?;
        let place = self.trades.take(who).map_err(|full| {
            self.refused("the way back, with too many under way");
            Failed::Busy(full)
        })?;
        let finished = auth.finish(here, code, state, cookie, now).map_err(odd)?;
        let code = Secret::new(finished.code);
        let (me, site) = (Arc::clone(self), here.to_owned());
        let trade = tokio::spawn(async move {
            let _place = place;
            let person = me.given.exchange.person(&site, &code).await?;
            let person = Some(me.auth().counted(person));
            Ok::<_, String>(Fresh {
                sign_in: me,
                person,
            })
        });
        let fresh = trade
            .await
            .inspect_err(|_| self.refused("the trade of the code, which ended by itself"))
            .map_err(|_| "the sign-in did not come through".to_owned())
            .flatten()
            .map_err(Failed::Over)?;
        let id = fresh.open(here, cookie).map_err(Failed::Over)?;
        Ok((id, finished.path))
    }

    /// The landing site's `/auth/frame`: a one-use code for the page of an
    /// annex, which industry gives, posted to the origin it was asked for and
    /// to no other. Whose origin that is, industry says. Here only its shape
    /// and the challenge's are looked at, before the session is.
    ///
    /// Nobody signed in, or no more when industry has answered, meets the
    /// sign-in, whose way back leads here with the same two values. So nobody
    /// gets a code whose session has ended meanwhile.
    async fn frame(self: &Arc<Self>, query: &str, headers: &HeaderMap) -> Response<Out> {
        let odd = |why| sign_in_failed(headers, StatusCode::BAD_REQUEST, why, "/");
        let origin = only(query, "origin").and_then(auth::unform);
        let Some(origin) = origin.filter(|o| names::is_origin(o)) else {
            return odd("the origin is not one");
        };
        let challenge = only(query, "challenge").filter(|c| auth::is_challenge(c));
        let Some(challenge) = challenge else {
            return odd("the challenge is not one");
        };
        let here = format!(
            "/auth/frame?origin={}&challenge={challenge}",
            auth::form(&origin)
        );
        let sign_in = || {
            let href = format!("/auth/signin?back={}", auth::form(&here));
            page(pages::signin(&href, None))
        };
        let Some(session) = self.session(&Site::Industry, headers) else {
            return sign_in();
        };
        let exchange = &self.given.exchange;
        match exchange.frame(&session.person, &origin, challenge).await {
            Framed::Code(code) if self.alive(&session) => frame_page(&origin, code.expose()),
            Framed::Code(_) => sign_in(),
            Framed::Refused { status, why } => sign_in_failed(headers, status, &why, &here),
            Framed::SignedOut => {
                self.end_login(&session.person);
                sign_in()
            }
        }
    }
}

/// A task that tells industry of one handle after the other. When it breaks,
/// another begins if somebody still waits.
/// One that a stopping runtime drops is the last: such a runtime drops a new
/// one before it begins, also while its thread is breaking.
struct Telling<E: Exchange> {
    sign_in: Arc<SignIn<E>>,
    begun: bool,
    /// Whether it is one of [`ToTell::telling`] still.
    counted: bool,
}

impl<E: Exchange> Drop for Telling<E> {
    fn drop(&mut self) {
        if !self.counted {
            return;
        }
        lock(&self.sign_in.to_tell).telling -= 1;
        if self.begun && std::thread::panicking() {
            self.sign_in.telling();
        }
    }
}

impl<E: Exchange> Drop for SignIn<E> {
    /// The program stops: nobody tells industry of those who still wait.
    fn drop(&mut self) {
        let left = lock(&self.to_tell).waiting.len();
        if left > 0 {
            self.given.exchange.left_at_stop(left);
        }
    }
}

/// Somebody industry has just made a handle for, who has no session yet.
/// Dropped as it is, it gives the handle back.
struct Fresh<E: Exchange> {
    sign_in: Arc<SignIn<E>>,
    person: Option<Person>,
}

impl<E: Exchange> Fresh<E> {
    /// Opens the person's session on `here` in place of the one that `cookie`
    /// names, or refuses them. Returns its id.
    fn open(mut self, here: &str, cookie: Option<&str>) -> Result<String, String> {
        let nobody = || "the sign-in's answer of who signed in has no login".to_owned();
        let person = self.person.as_ref().ok_or_else(nobody)?;
        // The provider's rule for a name is industry's to hold (`Exchange`).
        let odd = |c: char| c.is_whitespace() || c.is_control();
        if person.login.is_empty() || person.login.contains(odd) {
            self.sign_in.refused("the person, who has no login");
            return Err(nobody());
        }
        let now = self.sign_in.now();
        if person.is_over(now) {
            self.sign_in.refused("the person, whose sign-in is over");
            return Err("the sign-in is over at the provider already".to_owned());
        }
        let id = self.sign_in.auth().open(person.clone(), now, here, cookie);
        let id = id.inspect_err(|_| self.sign_in.refused("the session"))?;
        self.person = None;
        self.sign_in.tell();
        Ok(id)
    }
}

impl<E: Exchange> Drop for Fresh<E> {
    fn drop(&mut self) {
        if let Some(person) = self.person.take() {
            self.sign_in.give_back(person);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How many addresses it takes to fill the table of `rule`, each with all that
    /// it can have.
    fn addresses(rule: Rule) -> usize {
        let places = Places::new(rule);
        let mut held = Vec::new();
        for n in 0..rule.all {
            let who = Who::at(std::net::Ipv4Addr::from(0xc612_0000 + n as u32).into());
            held.extend((0..rule.all).map_while(|_| places.take(&who).ok()));
            if held.len() == rule.all {
                return n + 1;
            }
        }
        panic!("{rule:?} is never full");
    }

    /// Whatever number of connections the program serves, no one address has every
    /// start or every way back, and from 232 on it takes eleven, as in a whole one.
    #[test]
    fn it_takes_many_addresses_to_keep_everybody_from_signing_in() {
        let least = |connections| match connections {
            ..40 => 2,
            40..56 => 3,
            56..104 => 4,
            104..152 => 6,
            152..232 => 8,
            _ => 11,
        };
        for connections in 16..=1536 {
            let size = Size::of(connections, 1536);
            for rule in [STARTS, TRADES].map(|rule| rule.at_an_eighth(size)) {
                let takes = addresses(rule);
                assert!(takes >= least(connections), "{connections}: {takes}");
            }
        }
        assert_eq!([STARTS, TRADES].map(addresses), [11, 19]);
    }
}
