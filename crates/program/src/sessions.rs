//! The people's sessions and the gate, held by the program (N6a, the
//! design's 3.1 and 3.2), and the sign-in through industry (S1, the design's
//! 3.3). The sessions live in the program's memory: a random id in the
//! cookie, and nothing signed in it. A restart signs everyone out. The rules
//! of cookies, states and hand-offs are the auth crate's; the program adds
//! none. What the program owns is who holds them: its `State`, so every
//! site's listener reads one table of sessions and a `signed-out` answer ends
//! on every site at once what it ends (the design's 2.6).
//!
//! [`Industry`] is who signs a person in: the calls 25 to 29 on `ui.sock`.
//! It holds no provider's address, request, answer or credential, and no
//! token. A test may mount an exchange of its own through
//! [`crate::run_with`].

use std::path::Path;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::MethodRouter;

use tehas_interface_auth::{
    Auth, Bar, Exchange, Framed, Person, Readers, Reads, Secret, Session, SignIn, Site as People,
    Sites, Told,
};
use tehas_interface_inside::{
    Call, Inside, PeopleError, PersonHandle, Reads as Answered, ReadsSaid, Share,
};
use tehas_interface_model::hello::{Hello, OriginSite};
use tehas_interface_model::people::Secret as Sent;
use tehas_interface_pages::pages::{MenuEntry, Shell};
use tehas_interface_server::Clock;

use crate::Error;
use crate::log::Lines;

/// What a person reads when industry does not answer the start of a sign-in.
const NO_INDUSTRY: &str = "industry is not answering, so nobody can sign in just now";
/// The same at its end. The code is spent by then, so another has to begin.
const LOST: &str = "industry did not answer, so the sign-in did not come through";
/// What a person reads of a refusal that says nothing itself.
const REFUSED: &str = "industry refused the sign-in";

/// The sign-in through industry, over the calls 25 to 29 of the internal API.
/// Each question is one call. Nothing of an answer is kept here: industry
/// keeps what a person may read for as long as it may be kept.
#[derive(Clone)]
pub struct Industry {
    inside: Arc<Inside>,
    web_host: String,
    lines: Lines,
}

impl Industry {
    /// The industry that answers on `ui_sock`, whose `hello` names the code
    /// host's `web_host`. Nobody is sent to another host to sign in.
    pub fn at(ui_sock: &Path, web_host: &str) -> Industry {
        Industry {
            inside: Arc::new(Inside::new(ui_sock)),
            web_host: web_host.to_owned(),
            lines: Lines::default(),
        }
    }

    /// The sentence for the person, and a line in the log, which has none of
    /// what was sent or answered. Industry's own title goes to the page alone,
    /// and only when the client finds it fit to show ([`Refusal::title`]).
    ///
    /// [`Refusal::title`]: tehas_interface_inside::Refusal::title
    fn sentence(&self, error: &PeopleError, quiet: &str) -> String {
        self.lines.say(&error.to_string());
        match error {
            PeopleError::Refused(r) => r.title().unwrap_or(REFUSED).to_owned(),
            _ => quiet.to_owned(),
        }
    }
}

/// Call 27 over `inside`: whether `person`, or anybody where it is `None`, may
/// read the repository of `factory`.
pub(crate) async fn may_read(inside: &Inside, person: Option<&Person>, factory: &str) -> Reads {
    let said = reads_said(inside, person, factory).await;
    said.map_or(Reads::Unsure, |said| said.reads())
}

/// What industry says of a person and a factory (27).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Said {
    Word(Reads),
    /// It has no word on the person, and asking again tells no more: the status and
    /// the sentence that its own page refuses them with, or None where it has none.
    Shut(Option<(StatusCode, String)>),
}

impl Said {
    /// The word on the person. A refusal of the question is a doubt.
    pub(crate) fn reads(&self) -> Reads {
        match self {
            Said::Word(reads) => *reads,
            Said::Shut(_) => Reads::Unsure,
        }
    }
}

/// The same, with None where industry did not answer.
pub(crate) async fn reads_said(
    inside: &Inside,
    person: Option<&Person>,
    factory: &str,
) -> Option<Said> {
    let call = person.map_or_else(Call::none, call_for);
    let said = match inside.reads_said(factory, &call).await? {
        ReadsSaid::Word(said) => said,
        ReadsSaid::Shut(own) => {
            let own = own.and_then(|own| Some((own.status(), own.title()?.to_owned())));
            return Some(Said::Shut(own));
        }
    };
    Some(Said::Word(match said {
        Answered::Yes => Reads::Yes,
        Answered::No => Reads::No,
        Answered::NoFactory => Reads::NoFactory,
        Answered::Unsure => Reads::Unsure,
        Answered::SignedOut => Reads::SignedOut,
    }))
}

/// The call for the person of `session`, or for nobody.
pub(crate) fn call_of(session: Option<&Session>) -> Call {
    session.map_or_else(Call::none, |session| call_for(&session.person))
}

/// A call to industry for `person`, named by their handle.
pub fn call_for(person: &Person) -> Call {
    Call::none()
        .person(PersonHandle::new(person.handle().expose()))
        .share(Share::Person(person.counted_as()))
}

impl Exchange for Industry {
    async fn link(&self, site: &str, state: &Secret) -> Result<String, String> {
        let state = Sent::new(state.expose());
        let (host, call) = (&self.web_host, Call::none());
        let link = self.inside.sign_in_link(host, site, &state, &call).await;
        link.map(|url| url.expose().to_owned())
            .map_err(|e| self.sentence(&e, NO_INDUSTRY))
    }

    async fn person(&self, site: &str, code: &Secret) -> Result<Person, String> {
        let code = Sent::new(code.expose());
        let who = self.inside.exchange(site, &code, &Call::none()).await;
        let who = who.map_err(|e| self.sentence(&e, LOST))?;
        let handle = Secret::new(who.handle.expose());
        Ok(Person::new(who.login, handle, who.ends_at).with_account(who.account))
    }

    async fn sign_out(&self, person: &Person) -> Told {
        match self.inside.sign_out(&call_for(person)).await {
            Ok(()) => Told::Done,
            Err(PeopleError::SignedOut { .. }) => Told::SignedOut,
            Err(e) => {
                self.lines.say(&e.to_string());
                Told::Done
            }
        }
    }

    fn not_told(&self) {
        self.lines
            .say("28 people sign-out: not sent: too many wait to be sent");
    }

    fn left_at_stop(&self, left: usize) {
        self.lines.say(&format!(
            "28 people sign-out: {left} not sent: the program stopped"
        ));
    }

    /// Call 29. Industry's refusal keeps its status, and an industry that does
    /// not answer in the call's time is the 503 of a sign-in that cannot start.
    async fn frame(&self, person: &Person, origin: &str, challenge: &str) -> Framed {
        let (challenge, call) = (Sent::new(challenge), call_for(person));
        let e = match self.inside.frame_code(origin, &challenge, &call).await {
            Ok(code) => return Framed::Code(Secret::new(code.expose())),
            Err(PeopleError::SignedOut { .. }) => return Framed::SignedOut,
            Err(e) => e,
        };
        let status = match &e {
            PeopleError::Refused(refusal) => refusal.status(),
            _ => StatusCode::SERVICE_UNAVAILABLE,
        };
        let why = self.sentence(&e, NO_INDUSTRY);
        Framed::Refused { status, why }
    }
}

impl Readers for Industry {
    async fn reads(&self, person: &Person, factory: &str) -> Reads {
        may_read(&self.inside, Some(person), factory).await
    }
}

/// What a start of the mounted program hands in besides the socket and
/// the stop: who signs people in, the landing site's bar and the clock. The
/// sessions themselves are made from `hello`, which is the only source of the
/// origins and the factories (the design's 4.1: no setting names anything).
pub struct Mount<E> {
    /// Makes who signs a person in, [`Industry`] in the binary, for the
    /// `hello` this start has read.
    pub exchange: Box<dyn FnOnce(&Hello) -> E + Send>,
    /// The shell's bar of the landing site's page at a path, for nobody
    /// signed in.
    pub bar: Bar,
    /// The time now, in seconds since 1970.
    pub clock: Clock,
    /// How large the program is: by the files it may open, or as a test says.
    pub size: tehas_interface_auth::places::Size,
}

/// The parts the binary mounts: the sign-in through the industry of
/// `ui_sock`, the system's clock, and the bar the pages draw themselves.
pub fn through_industry(ui_sock: &Path) -> Mount<Industry> {
    let ui_sock = ui_sock.to_owned();
    Mount {
        size: crate::listen::size(),
        exchange: Box::new(move |hello| Industry::at(&ui_sock, &hello.adapter.web_host)),
        bar: default_bar(),
        clock: system_clock(),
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
    // Its scheme is what marks the cookies `Secure` and gives the host
    // sites' the `__Host-` prefix, in the crate as in industry.
    let origin = landing.origin.clone();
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

/// The clock the binary hands the sign-in: the system's, in seconds
/// since 1970, as the crate asks for it.
pub fn system_clock() -> Clock {
    Arc::new(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs() as i64)
    })
}

/// The bar of the landing site's sign-in page, as the program draws it
/// before N3 lands the pages: the names the page table will hold, and no
/// person in the bar, since the bar is only drawn for nobody signed in.
pub fn default_bar() -> Bar {
    Box::new(|path: &str| {
        let menu = [
            ("Industry", "/"),
            ("Sign in", "/signin"),
            ("Chat", "/chat"),
            ("Room", "/room"),
        ];
        Shell::bar(
            None,
            menu.map(|(label, href)| MenuEntry {
                label: label.to_owned(),
                href: href.to_owned(),
                // Chat is so for a factory's chat too, as in the pages' menu.
                current: path == href || (href == "/chat" && path.starts_with("/chat/")),
                view: None,
                annex: None,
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
    /// Who has to sign in first comes back to `back` ([`SignIn::gate_back`]).
    fn gate(
        &self,
        site: &People,
        path: &str,
        back: &str,
        headers: &HeaderMap,
    ) -> Option<Response<Body>>;

    /// The answers under `/auth` on `site`, with `past` as the rest of
    /// the site: what a signed-in person meets where no sign-in arm and
    /// no page of the site answers.
    fn sign_in(&self, site: People, past: MethodRouter) -> Router;

    /// The session on `site` of the request's cookie, with its person, if
    /// anyone signed in. A use of the session: its idle time starts again.
    fn session(&self, site: &People, headers: &HeaderMap) -> Option<Session>;

    /// Whether the session still lives, for an open stream to ask. Not a use
    /// of it.
    fn alive(&self, session: &Session) -> bool;

    /// Ends the sessions of `person` up to their sign-in, also those under another
    /// login of the same account, or those of that one alone when its end was near,
    /// on every site, and tells industry of each handle, as the crate's `end_login`
    /// does. It is for the `signed-out` answer to a call of that person's (the
    /// design's 2.6).
    fn end_login(&self, person: &Person);
}

/// The sign-in of one mounted run, ready for the listener's `State`.
pub struct Mounted<E: Exchange>(Arc<SignIn<E>>);

impl<E: Exchange> Mounted<E> {
    pub fn new(sign_in: Arc<SignIn<E>>) -> Mounted<E> {
        Mounted(sign_in)
    }
}

impl<E: Exchange> Seats for Mounted<E> {
    fn gate(
        &self,
        site: &People,
        path: &str,
        back: &str,
        headers: &HeaderMap,
    ) -> Option<Response<Body>> {
        self.0.gate_back(site, path, back, headers)
    }

    fn sign_in(&self, site: People, past: MethodRouter) -> Router {
        self.0.router(site, past)
    }

    fn session(&self, site: &People, headers: &HeaderMap) -> Option<Session> {
        self.0.session(site, headers)
    }

    fn alive(&self, session: &Session) -> bool {
        self.0.alive(session)
    }

    fn end_login(&self, person: &Person) {
        self.0.end_login(person);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    #[test]
    fn a_person_s_reads_are_counted_by_their_account() {
        let person = Person::new("person-1".to_owned(), Secret::new("a"), None);
        let person = person.with_account(Some("7".to_owned()));
        let share = Share::Person("account 7".to_owned());
        assert_eq!(call_for(&person).share, share);
        assert_eq!(call_of(None).share, Share::Visitors);
    }

    #[test]
    fn the_log_says_what_a_stop_left() {
        let written = Arc::new(Mutex::new(Vec::new()));
        let mut industry = Industry::at(Path::new("/nowhere"), "code.example");
        industry.lines = Lines::to({
            let written = Arc::clone(&written);
            move |line| written.lock().unwrap().push(line.to_owned())
        });
        industry.left_at_stop(3);
        let line = "28 people sign-out: 3 not sent: the program stopped";
        assert_eq!(*written.lock().unwrap(), [line]);
    }
}
