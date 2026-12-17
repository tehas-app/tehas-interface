//! The people's sessions and the gate, held by the program (N6a, the
//! design's 3.1 and 3.2). The sessions live in the program's memory, as
//! they live in industry's today: a random id in the cookie, nothing
//! signed, no cookie key (the design's 3.1), and a restart signs everyone
//! out, as it does today. The rules of cookies, states and hand-offs are
//! the auth crate's, copied from industry; the program adds none (rule 1,
//! AGENTS.md). What the program owns is who holds them: its `State`, so
//! every site's listener reads one table of sessions and a `signed-out`
//! answer ends a login everywhere at once (the design's 2.6).
//!
//! The real provider of sign-in is industry's people family (endpoints
//! 25 to 28), and that client is N6b's work: it waits on RipHub. Until
//! then the binary mounts [`Refusing`], whose every word says there is no
//! provider yet, and the tests mount one of their own through
//! [`crate::run_with`]. Nothing here holds a provider's address, request,
//! answer or credential (the design's 3.3).

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::Router;
use axum::body::Body;
use axum::http::HeaderMap;
use axum::response::Response;
use axum::routing::MethodRouter;

use tehas_interface_auth::{Auth, Bar, Exchange, Person, Secret, SignIn, Site as People, Sites};
use tehas_interface_model::hello::{Hello, OriginSite};
use tehas_interface_pages::pages::{MenuEntry, Shell};
use tehas_interface_server::Clock;

use crate::Error;

/// What the refusing provider answers everywhere, until the people's
/// endpoints land with N6b. The words are shown as they are, so they say
/// who is missing and what brings it.
const NO_PROVIDER: &str = "there is no sign-in provider yet: it arrives with N6b";

/// The provider the binary mounts until N6b brings the real one: every
/// word is the same refusal. Sign-in pages, gate hand-offs and cookies
/// all work without a provider, so the refusal is heard only where a
/// person would reach one: the sign-in button and the callback.
pub struct Refusing;

impl Exchange for Refusing {
    fn link(&self, _site: &str, _state: &str) -> Result<String, String> {
        Err(NO_PROVIDER.to_owned())
    }

    async fn person(&self, _site: &str, _code: &Secret) -> Result<Person, String> {
        Err(NO_PROVIDER.to_owned())
    }
}

/// What a start of the mounted program hands in besides the socket and
/// the stop: the provider, the landing site's bar, the clock, and Obeya's
/// origin if there is one to frame. The sessions themselves are made
/// from `hello`, which is the only source of the origins and the
/// factories (the design's 4.1: no setting names anything).
pub struct Mount<E> {
    /// Who signs a person in: the test's own until N6b, [`Refusing`] in
    /// the binary.
    pub exchange: E,
    /// The shell's bar of the landing site's page at a path, for nobody
    /// signed in.
    pub bar: Bar,
    /// The time now, in seconds since 1970.
    pub clock: Clock,
    /// Obeya's origin, as a browser writes it. Without it nothing signs
    /// in inside a frame, and the frame half of the crate stays dark
    /// (the design's 3.4: the program does not mount it).
    pub obeya: Option<String>,
}

/// The parts the binary mounts: no provider but the refusal, no Obeya,
/// the system's clock, and the bar the pages draw themselves.
pub fn refusing() -> Mount<Refusing> {
    Mount {
        exchange: Refusing,
        bar: default_bar(),
        clock: system_clock(),
        obeya: None,
    }
}

/// The sessions `hello` makes: the landing site's origin, the factories
/// as `hello` names them, and their host sites. The chat's origin and
/// each host site's are derived from the landing one by the crate's own
/// rule for names, the same rule industry's settings follow.
pub fn auth_from(hello: &Hello) -> Result<Arc<Auth>, Error> {
    let landing = hello
        .origins
        .iter()
        .find(|origin| origin.site == OriginSite::Landing)
        .ok_or_else(|| Error::Hello("ui.sock: hello names no landing site".to_owned()))?;
    let origin = landing_origin(&landing.host);
    let host_sites = hello
        .origins
        .iter()
        .any(|origin| matches!(&origin.site, OriginSite::Host { .. }));
    Ok(Arc::new(
        Auth::new(Sites { origin })
            .with_factories(hello.factories.clone())
            .with_host_sites(host_sites),
    ))
}

/// The landing site's origin as a browser writes it. https, except under
/// a suffix of one label, where the settings allow http and a browser
/// would refuse the `__Host-` prefix anyway (the rule the auth crate
/// holds its caller to). The pages link a ticket's shell page from this
/// one origin too (N3a, the pages crate's `TicketLinks`).
pub(crate) fn landing_origin(host: &str) -> String {
    let suffix_of_one_label = host
        .split_once('.')
        .is_none_or(|(_, suffix)| !suffix.contains('.'));
    let scheme = if suffix_of_one_label { "http" } else { "https" };
    format!("{scheme}://{host}")
}

/// The clock the binary hands the sign-in: the system's, in seconds
/// since 1970, as the crate asks for it.
pub fn system_clock() -> Clock {
    Arc::new(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs() as i64)
    })
}

/// The bar of the landing site's sign-in page: the names of the pages
/// that answer now (N3a brought the listener's pages: the landing page
/// and the room), and no person in the bar, since the bar is only drawn
/// for nobody signed in. A name the menu would lead to but no page
/// answers yet — the shell's sign-in page, the chat — is not named: a
/// bar leads to pages, not to the 404 of a page not landed yet.
pub fn default_bar() -> Bar {
    Box::new(|path: &str| {
        let menu = [("Industry", "/"), ("Room", "/room")];
        Shell::bar(
            None,
            menu.map(|(label, href)| MenuEntry {
                label: label.to_owned(),
                href: href.to_owned(),
                current: path == href,
                view: None,
            })
            .to_vec(),
        )
    })
}

/// The sessions as the listener asks for them: the gate's answer, the
/// sign-in's own routes, who a request comes from, and the ending of a
/// login. Object-safe, so one concrete `State` can hold the sessions of
/// whichever provider the run mounted; the async of the provider stays
/// inside the crate's [`SignIn`] and never crosses here.
pub trait Seats: Send + Sync + 'static {
    /// Whether the person reaching `path` on `site` has a live session,
    /// and the answer when they have none (the crate's words). `None`
    /// lets the request on, to the site's pages.
    fn gate(&self, site: &People, path: &str, headers: &HeaderMap) -> Option<Response<Body>>;

    /// The answers under `/auth` on `site`, with `past` as the rest of
    /// the site: what a signed-in person meets where no sign-in arm and
    /// no page of the site answers.
    fn sign_in(&self, site: People, past: MethodRouter) -> Router;

    /// Who signed in on `site` with the request's cookie, if anyone. A
    /// use of the session: its clock starts again.
    fn person(&self, site: &People, headers: &HeaderMap) -> Option<Person>;

    /// Ends every session of `login`, on every site, as the crate's
    /// `end_login` does: the answer a person's call gets from a provider
    /// that no longer takes their credential (the design's 2.6).
    fn end_login(&self, login: &str);
}

/// The sign-in of one mounted run, ready for the listener's `State`.
pub struct Mounted<E: Exchange>(Arc<SignIn<E>>);

impl<E: Exchange> Mounted<E> {
    pub fn new(sign_in: Arc<SignIn<E>>) -> Mounted<E> {
        Mounted(sign_in)
    }
}

impl<E: Exchange> Seats for Mounted<E> {
    fn gate(&self, site: &People, path: &str, headers: &HeaderMap) -> Option<Response<Body>> {
        self.0.gate(site, path, headers)
    }

    fn sign_in(&self, site: People, past: MethodRouter) -> Router {
        self.0.router(site, past)
    }

    fn person(&self, site: &People, headers: &HeaderMap) -> Option<Person> {
        self.0.person(site, headers)
    }

    fn end_login(&self, login: &str) {
        self.0.auth().end_login(login);
    }
}
