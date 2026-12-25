//! Signing in with GitHub (spec `docs/specs/2026-11-05-ticket-state.md`,
//! "Sign-in"): nothing of the workshop is served without it.
//!
//! The caller signs a person in and names them by a login and the random
//! handle industry keeps their token under. Both are held in memory only,
//! under a random session id that their browser holds as a cookie. A restart
//! signs everyone out.
//!
//! Each site, the landing site and the chat's, holds its own host-only
//! cookie. A cookie with a `Domain` is refused by browsers on a one-label
//! name such as `tehas`, and where it is taken it would reach every factory's
//! dashboard under the same name. So a person signs in once, on the landing
//! site, and the chat takes its session from there: the chat sends the
//! browser to the landing site's `/auth/pass` with a state, and the landing
//! site, if the person is signed in, sends it back with a one-use code that
//! the chat trades for a cookie of its own. Both sites are this one process,
//! so the code never leaves it, and the chat's nonce cookie ties the code to
//! the browser that asked, as it does a GitHub sign-in. What a sign-in under
//! way needs is in its state and in that cookie (`marks`): nothing is kept
//! here for it.
//!
//! Each factory's ticket pages and their session are on a host site of
//! their own, `<factory>-host.<suffix>` (spec
//! `docs/specs/2026-11-08-host-bridge.md`, "The host site"), a sibling of
//! the factory's site and not a name under it. The same hand-off fills its
//! cookie at its `/auth/take`. A factory's own site, `<factory>.<suffix>`, holds no
//! session at all: a script of the factory's could read it there (#816).
//!
//! An annex's page may be shown in a frame on a name of its own, where neither
//! site's cookie reaches. It signs a person in through the landing site's
//! `/auth/frame` in a pop-up. The code that page hands over is industry's, and
//! so is the session the annex gets for it: nothing of either is kept here.
//!
//! The rules about cookies, states and where a person may be sent back to
//! are pure, here, so they are tested without a browser. GitHub's side of
//! the web flow, its sign-in page and the code's exchange, is the caller's:
//! [`Auth::start`] gives the state the caller makes the link of, and
//! [`Auth::finish`] hands back the checked code for the caller to trade
//! (the workshop does both through tehas's identity port, I4 slice 20a), so
//! this crate holds no GitHub client and no forge settings.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;
use std::sync::{Arc, Mutex};

use base64::Engine;

use crate::marks::{Kind, Marks};
use crate::names;
use crate::secret::Secret;
use crate::secrets::random_id;

/// The cookie that holds a session id, on a site over http.
pub const COOKIE: &str = "industry_session";
/// The cookie that ties a sign-in to the browser that started it, so no one
/// can hand a person a callback that signs them in as someone else. On a site
/// over http.
pub const NONCE: &str = "industry_signin";
/// [`COOKIE`] on an https site. A browser takes a `__Host-` cookie only
/// from that origin itself, over https, at `Path=/` and with no `Domain`, so
/// no other name under the suffix can set one the site reads.
pub const HOST_COOKIE: &str = "__Host-industry_session";
/// [`NONCE`] on an https site, for the same reason.
pub const HOST_NONCE: &str = "__Host-industry_signin";
/// How long a sign-in may take, from the button to GitHub's answer, in seconds.
pub const STATE_TTL: i64 = 600;
/// How long the chat has to take a code the landing site handed it, in seconds.
pub const HANDOFF_TTL: i64 = 60;
/// How long a session lives without a request, in seconds.
pub const IDLE: i64 = 12 * 3600;
/// How long a session lives after its sign-in at the most, whatever is asked
/// of it, in seconds. It ends before when the sign-in does at the provider.
/// One handed to another site counts from the same sign-in. A browser keeps the
/// session's cookie as long, so it does not lose the cookie of a session that
/// lives.
pub const SESSION_MAX: i64 = 2 * IDLE;
/// How long before the end of a sign-in at the provider, in seconds, a
/// `signed-out` is taken for that end: two clocks differ a little, and a call is
/// under way for a while.
const OWN_END: i64 = 5 * 60;
/// The most codes kept at once, and the most used states.
pub const STATES_MAX: usize = 1024;

/// The most sign-ins of one person at once, as their shares are counted
/// ([`Person::counted_as`]). One more ends the one that was used longest ago.
pub const SIGN_INS_MAX: usize = 16;

/// A signed-in person: their login, the random handle industry knows them by,
/// which every call for them names, and when their sign-in ends at the
/// provider, with their account there when it is known. Industry keeps their token
/// at the provider; there is no place for one here. `Debug` shows the handle as
/// `Secret(..)`.
#[derive(Clone, Debug)]
pub struct Person {
    pub login: String,
    handle: Secret,
    ends_at: Option<i64>,
    account: Option<String>,
    /// Which sign-in the handle is of, counted from one, and 0 before it is
    /// counted ([`Auth::counted`]). No clock has a part in it.
    sign_in: u64,
}

impl Person {
    /// `ends_at` is in seconds since 1970, and None when the provider names no
    /// end. Every session of the person's ends then at the latest.
    pub fn new(login: String, handle: Secret, ends_at: Option<i64>) -> Person {
        Person {
            login,
            handle,
            ends_at,
            account: None,
            sign_in: 0,
        }
    }

    /// The same person, with their account at the provider: the text that stays the
    /// same when their login changes. An empty one is none.
    pub fn with_account(self, account: Option<String>) -> Person {
        Person {
            account: account.filter(|a| !a.is_empty()),
            ..self
        }
    }

    /// Whether this is a sign-in of `who`: of their account, as a login may be
    /// another account's by now. Where one of the two names none, the login says it.
    fn is(&self, who: &Person) -> bool {
        match (&self.account, &who.account) {
            (Some(ours), Some(theirs)) => ours == theirs,
            _ => self.login.eq_ignore_ascii_case(&who.login),
        }
    }

    /// Whether their sign-in is over at the provider.
    pub(crate) fn is_over(&self, now: i64) -> bool {
        self.ends_at.is_some_and(|end| end <= now)
    }

    /// Whether their sign-in is over at the provider, or so soon that a
    /// `signed-out` heard at `now` says no more than that ([`OWN_END`]).
    fn runs_out(&self, now: i64) -> bool {
        self.ends_at
            .is_some_and(|end| end.saturating_sub(now) <= OWN_END)
    }

    /// Their account at the provider, when the sign-in named one.
    pub fn account(&self) -> Option<&str> {
        self.account.as_deref()
    }

    /// The text by which shares of what there is are counted for this person: one for
    /// all the sign-ins of their account, by its number, which a change of the login
    /// leaves as it is, and by the login, in lower case, where the number is not known.
    pub fn counted_as(&self) -> String {
        self.account.as_ref().map_or_else(
            || format!("login {}", self.login.to_ascii_lowercase()),
            |account| format!("account {account}"),
        )
    }

    /// The handle, for a call to industry made for this person.
    pub fn handle(&self) -> &Secret {
        &self.handle
    }
}

/// The workshop's sites as a browser reaches them, from the settings.
#[derive(Debug, Clone)]
pub struct Sites {
    /// The landing site's origin as a browser reaches it (`[workshop] url`).
    /// The chat's site is the same with `chat` for `industry`.
    pub origin: String,
}

impl Sites {
    /// The origin of the landing site, or of the chat's.
    pub fn site(&self, chat: bool) -> String {
        let landing = self.origin.trim_end_matches('/').to_owned();
        if chat {
            names::dashboard_origin(&landing, names::CHAT_NAME).unwrap_or(landing)
        } else {
            landing
        }
    }
}

/// The sessions by their ids, and the count of the sign-ins, under one lock.
#[derive(Default)]
struct Sessions {
    kept: HashMap<String, Kept>,
    sign_ins: u64,
    /// The sessions another one took the place of in their browser, by their
    /// ids: the family of that other one, and when. For [`STATE_TTL`] seconds.
    replaced: HashMap<String, (String, i64)>,
}

impl Sessions {
    /// A use of one session of `family` at `now` is a use of each: the idle time
    /// is the sign-in's, not a site's, and so they run out together.
    fn used(&mut self, family: &str, now: i64) {
        let ours = self.kept.values_mut().filter(|k| k.family == family);
        ours.for_each(|k| k.last = now);
    }

    /// Notes that a session of `family` took the place of the session `id`.
    fn replace(&mut self, id: String, family: &str, now: i64) {
        self.replaced.retain(|_, (_, at)| now - *at <= STATE_TTL);
        if self.replaced.len() >= STATES_MAX {
            let oldest = self.replaced.iter().min_by_key(|(_, (_, at))| *at);
            if let Some(oldest) = oldest.map(|(id, _)| id.clone()) {
                self.replaced.remove(&oldest);
            }
        }
        self.replaced.insert(id, (family.to_owned(), now));
    }

    /// The family of the session a browser was given last, when it still brings
    /// the cookie of `id`: of that session, or of the one in its place.
    fn family_now(&self, id: &str, now: i64) -> Option<String> {
        if let Some(kept) = self.kept.get(id) {
            return Some(kept.family.clone());
        }
        let (family, at) = self.replaced.get(id)?;
        (now - at <= STATE_TTL).then(|| family.clone())
    }

    /// Of the sign-ins of `person`, those over [`SIGN_INS_MAX`] that were used
    /// longest ago, and never `newest`.
    fn over_the_most(&self, person: &Person, newest: &str) -> Vec<String> {
        let whose = person.counted_as();
        let mut of: HashMap<&str, (i64, u64)> = HashMap::new();
        for k in self.kept.values() {
            if k.family != newest && k.person.counted_as() == whose {
                of.insert(&k.family, (k.last, k.person.sign_in));
            }
        }
        let mut of: Vec<_> = of.into_iter().collect();
        of.sort_unstable_by_key(|(_, used)| *used);
        let over = (of.len() + 1).saturating_sub(SIGN_INS_MAX);
        of[..over].iter().map(|(f, _)| (*f).to_owned()).collect()
    }

    /// Counts the sign-in of `person`, unless it is counted already.
    fn count(&mut self, person: &mut Person) {
        if person.sign_in == 0 {
            self.sign_ins += 1;
            person.sign_in = self.sign_ins;
        }
    }
}

struct Kept {
    person: Person,
    /// The site whose cookie holds it. A sign-in has one session on each.
    site: String,
    /// When the person signed in.
    opened: i64,
    /// When a session of the family was used last.
    last: i64,
    /// The session this one was handed from, or its own id: sign-out ends
    /// every session of a family, so signing out on one site signs out on both.
    family: String,
}

impl Kept {
    fn live(&self, now: i64) -> bool {
        is_live(&self.person, self.opened, self.last, now)
    }
}

/// Whether a session of `person`, opened and last used at these times, still
/// lives. The one place that says when a session is past its time.
fn is_live(person: &Person, opened: i64, last: i64, now: i64) -> bool {
    now - last <= IDLE && now - opened <= SESSION_MAX && !person.is_over(now)
}

/// A landing session handed to an asking site, until that site takes it.
struct Handoff {
    at: i64,
    /// The site that asked, the only one that may take it.
    site: String,
    /// The state it asked with, whose cookie its browser holds.
    state: String,
    family: String,
}

/// The sessions, in memory, and what the sign-ins under way are checked by.
pub struct Auth {
    pub sites: Sites,
    marks: Marks,
    sessions: Mutex<Sessions>,
    /// Who has no session left under their handle, until the caller has told
    /// industry ([`Auth::dropped`]).
    dropped: Mutex<Vec<Person>>,
    /// Locked after `sessions` where both are held.
    handoffs: Mutex<HashMap<String, Handoff>>,
    /// The factories of `[workshop]`, whose sites may ask for a hand-off.
    factories: BTreeSet<String>,
    /// Whether each factory's ticket pages are on its host site, and its
    /// factory site holds no session.
    host_sites: bool,
    /// Where the rules take their ids.
    ids: Arc<dyn IdSource>,
}

impl fmt::Debug for Auth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Auth")
            .field("sites", &self.sites)
            .finish_non_exhaustive()
    }
}

/// A sign-in GitHub sent back that this server started: the code to trade
/// for the person, and the path to go back to.
pub struct Finished {
    pub code: String,
    pub path: String,
}

// The code is left out: it is a credential until it is traded. So is the
// path, which may hold a hand-off's state.
impl fmt::Debug for Finished {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Finished").finish_non_exhaustive()
    }
}

/// A sign-in that starts: the state for the provider's address, and the value
/// of the nonce cookie, to set once there is an address.
pub struct Start {
    pub state: Secret,
    pub nonce: String,
}

/// A hand-off under way: where to send the browser, and the value of the
/// nonce cookie to set on it.
pub struct Started {
    pub url: String,
    pub nonce: String,
}

// The two finish a sign-in, so neither is printed.
impl fmt::Debug for Start {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Start").finish_non_exhaustive()
    }
}

impl fmt::Debug for Started {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Started").finish_non_exhaustive()
    }
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Where the rules take their ids: what each state is made from, the session
/// ids and the codes. [`Auth::new`] gives the system's, from
/// [`crate::secrets::random_id`]; a test passes one of its own, so a
/// flow can be tested without real randomness.
pub trait IdSource: Send + Sync {
    /// The next id, in the shape the rules keep: 64 lowercase hex
    /// characters, so a cookie holding one reads back. In production an id
    /// must be unguessable and never repeat: whoever holds a session's id is
    /// its person, and a repeated id would replace another's session. The
    /// rules check neither.
    fn next_id(&self) -> Result<String, String>;
}

/// The system's source, what [`Auth::new`] gives the rules. The only one
/// production uses.
struct SystemIds;

impl IdSource for SystemIds {
    fn next_id(&self) -> Result<String, String> {
        random_id()
    }
}

impl Auth {
    pub fn new(sites: Sites) -> Auth {
        Auth {
            sites,
            marks: Marks::default(),
            sessions: Mutex::default(),
            dropped: Mutex::new(Vec::new()),
            handoffs: Mutex::new(HashMap::new()),
            factories: BTreeSet::new(),
            host_sites: false,
            ids: Arc::new(SystemIds),
        }
    }

    /// The same sign-in, with `ids` handing out its ids instead of the
    /// system's. For a test that wants to know them; the workshop keeps
    /// what [`Auth::new`] gave.
    pub fn with_ids(mut self, ids: impl IdSource + 'static) -> Auth {
        self.ids = Arc::new(ids);
        self
    }

    /// The same sign-in, with each factory's ticket pages on its host site,
    /// `<factory>-host.<suffix>` ([`names::HOST_LABEL`]), when `on`.
    pub fn with_host_sites(mut self, on: bool) -> Auth {
        self.host_sites = on;
        self
    }

    /// The origin of `factory`'s host site, when there are host sites and it
    /// is a factory of `[workshop]`.
    pub fn host_site(&self, factory: &str) -> Option<String> {
        if !self.host_sites || !self.factories.contains(factory) {
            return None;
        }
        names::host_origin(&self.sites.site(false), factory)
    }

    /// The factory whose host site's first label is `first`, if any.
    pub fn host_factory(&self, first: &str) -> Option<&str> {
        let f = first
            .strip_suffix(names::HOST_LABEL)
            .filter(|_| self.host_sites)?;
        self.factories.get(f).map(String::as_str)
    }

    /// Whether `site` is a host site of ours.
    fn is_host_site(&self, site: &str) -> bool {
        site.split_once("://")
            .and_then(|(_, rest)| rest.split(['.', ':']).next())
            .and_then(|first| self.host_factory(first))
            .and_then(|f| self.host_site(f))
            .is_some_and(|h| h == site)
    }

    /// The same sign-in, with a site of its own for each of `factories`,
    /// the factories of `[workshop]`. None given, no factory site signs in.
    pub fn with_factories(mut self, factories: impl IntoIterator<Item = String>) -> Auth {
        self.factories = factories.into_iter().collect();
        self
    }

    /// The origin of `factory`'s site, `<factory>.<suffix>` as the landing
    /// site's origin names the suffix, when it is a factory of `[workshop]`
    /// and the landing site's origin has the shape that names one.
    pub fn factory_site(&self, factory: &str) -> Option<String> {
        if !self.factories.contains(factory) {
            return None;
        }
        names::dashboard_origin(&self.sites.site(false), factory)
    }

    /// Where a site that may ask for a hand-off takes its code: the chat
    /// site's or a host site's `/auth/take`. None for any other origin, a
    /// factory's own site among them, which holds no session.
    fn take_path(&self, site: &str) -> Option<&'static str> {
        (site == self.sites.site(true) || self.is_host_site(site)).then_some("/auth/take")
    }

    /// The person a request's `Cookie` header names on the landing site, if
    /// their session is live; its idle time starts again, on every site it was
    /// handed to.
    pub fn person(&self, cookie_header: Option<&str>, now: i64) -> Option<Person> {
        self.person_at(&self.sites.site(false), cookie_header, now)
    }

    /// [`Auth::person`] on `site`, by the cookie of its session's name: on
    /// an https site the `__Host-` one alone.
    pub fn person_at(&self, site: &str, cookie_header: Option<&str>, now: i64) -> Option<Person> {
        let id = session_of(site, cookie_header?)?;
        let mut sessions = lock(&self.sessions);
        let kept = sessions.kept.get(id)?;
        if !kept.live(now) {
            self.end(&mut sessions, |k| !k.live(now));
            return None;
        }
        let (person, family) = (kept.person.clone(), kept.family.clone());
        sessions.used(&family, now);
        Some(person)
    }

    /// Ends the sessions `gone` names. Whoever has no session left under
    /// their handle is among [`Auth::dropped`] from then on.
    fn end(&self, sessions: &mut Sessions, gone: impl Fn(&Kept) -> bool) {
        let ended: Vec<Kept> = sessions
            .kept
            .extract_if(|_, k| gone(k))
            .map(|(_, k)| k)
            .collect();
        if ended.is_empty() {
            return;
        }
        let mut held: HashSet<&str> = sessions
            .kept
            .values()
            .map(|k| k.person.handle.expose())
            .collect();
        let mut dropped = lock(&self.dropped);
        for k in &ended {
            if held.insert(k.person.handle.expose()) {
                dropped.push(k.person.clone());
            }
        }
    }

    /// Who has no session left under their handle since the last call: the
    /// caller tells industry that each handle is used no more.
    pub fn dropped(&self) -> Vec<Person> {
        std::mem::take(&mut *lock(&self.dropped))
    }

    /// `person`, whom industry has just signed in, with their sign-in counted:
    /// it is later than every one before, whether it gets a session or not.
    pub(crate) fn counted(&self, mut person: Person) -> Person {
        lock(&self.sessions).count(&mut person);
        person
    }

    /// GitHub's sign-in for someone on `site` who will come back to `path`
    /// there. The state goes to GitHub, in the link the caller makes of it
    /// for `site`'s callback; the nonce only to this browser, and only when
    /// there is a link. Nothing is kept here, so a sign-in that gets no
    /// further leaves nothing behind.
    pub fn start(&self, site: &str, path: &str, now: i64) -> Result<Start, String> {
        let (state, nonce) = self.pend(Kind::Provider, site, path, now)?;
        Ok(Start {
            state: Secret::new(state),
            nonce,
        })
    }

    /// A sign-in under way on `site`, back to `path`: its state and nonce.
    fn pend(
        &self,
        kind: Kind,
        site: &str,
        path: &str,
        now: i64,
    ) -> Result<(String, String), String> {
        let state = self.marks.state(kind, site, &self.ids.next_id()?, now)?;
        let nonce = self.marks.cookie(site, &state, path)?;
        Ok((state, nonce))
    }

    /// The path the browser of `cookie_header` goes back to, when it is the
    /// one `state` was made for on `site`. It is held to [`back_of`] again,
    /// whatever was marked.
    fn path_back(&self, site: &str, state: &str, cookie_header: Option<&str>) -> Option<String> {
        let nonce = cookie_of(cookie_header?, cookie_names(site).1)?;
        let path = self.marks.path(site, state, nonce)?;
        Some(back_of(Some(&path)))
    }

    /// The sites that may ask for a hand-off.
    fn asking_sites(&self) -> impl Iterator<Item = String> {
        let hosts = self.factories.iter().filter_map(|f| self.host_site(f));
        std::iter::once(self.sites.site(true)).chain(hosts)
    }

    /// The asking site's side of a hand-off, for someone on `site` without
    /// a session who will come back to `path` there: the landing site's
    /// `/auth/pass` for a new state, and the nonce cookie to set on `site`.
    /// `site` is the chat site's origin or a host site's; any other is
    /// refused.
    pub fn ask(&self, site: &str, path: &str, now: i64) -> Result<Started, String> {
        if self.take_path(site).is_none() {
            return Err(format!("{site} may not ask for a hand-off"));
        }
        let (state, nonce) = self.pend(Kind::HandOff, site, path, now)?;
        Ok(Started {
            url: format!("{}/auth/pass?state={state}", self.sites.site(false)),
            nonce,
        })
    }

    /// The landing site's side: `state` is one an asking site gave out, and
    /// the request's cookie is the landing session to hand over. Without a
    /// live session it is `Ok(None)`, and the state is good for after the
    /// person signs in. With one, the state is used up and the answer is
    /// where to send the browser: the asking site's take with a one-use
    /// code.
    pub fn pass(
        &self,
        state: &str,
        cookie_header: Option<&str>,
        now: i64,
    ) -> Result<Option<String>, String> {
        let refused =
            || "the hand-off is not one a site of ours started, or it took too long".to_owned();
        // A GitHub sign-in's state is of another kind and hands nothing over.
        let ours = |site: &String| self.marks.is_ours(Kind::HandOff, site, state, now);
        let site = self.asking_sites().find(ours).ok_or_else(refused)?;
        let take = self.take_path(&site).ok_or_else(refused)?;
        if self.marks.is_used(state) {
            return Err(refused());
        }
        let landing = self.sites.site(false);
        let Some(id) = cookie_header.and_then(|h| session_of(&landing, h)) else {
            return Ok(None);
        };
        if self.person(cookie_header, now).is_none() {
            return Ok(None);
        }
        let family = lock(&self.sessions)
            .kept
            .get(id)
            .map(|k| k.family.clone())
            .ok_or_else(refused)?;
        if !self.marks.use_up(state, now) {
            return Err(refused());
        }
        let handoff_site = site.clone();
        let code = self.ids.next_id()?;
        let mut handoffs = lock(&self.handoffs);
        handoffs.retain(|_, h| now - h.at <= HANDOFF_TTL);
        make_room(&mut handoffs);
        handoffs.insert(
            code.clone(),
            Handoff {
                at: now,
                site,
                state: state.to_owned(),
                family,
            },
        );
        Ok(Some(format!("{}{take}?code={code}", handoff_site)))
    }

    /// `site`, the chat site or a host site, takes a code the landing
    /// site handed it: once, within [`HANDOFF_TTL`] seconds, only on the
    /// site that asked, and only in the browser holding the nonce of the
    /// hand-off it asked for, and only while a session of the landing one's
    /// family lives. Opens that site's session, of the same family and for
    /// what is left of its time, in place of the one the sign-in had on that
    /// site already: it is one browser's, which holds the new cookie from now on.
    /// Another sign-in of that browser ends, as with [`Auth::open`]. Returns the
    /// session id and the path to go back to.
    pub fn take(
        &self,
        site: &str,
        code: &str,
        cookie_header: Option<&str>,
        now: i64,
    ) -> Result<(String, String), String> {
        let refused =
            || "the hand-off is not one this browser asked for, or it took too long".to_owned();
        let handoff = lock(&self.handoffs).remove(code).ok_or_else(refused)?;
        if now - handoff.at > HANDOFF_TTL || handoff.site != site {
            return Err(refused());
        }
        let path = self
            .path_back(site, &handoff.state, cookie_header)
            .ok_or_else(refused)?;
        let id = self.ids.next_id()?;
        // One hold of the lock: a sign-out comes before all of this, and there
        // is no family, or after it, and ends the new session too.
        let mut sessions = lock(&self.sessions);
        let from = sessions
            .kept
            .values()
            .find(|k| k.family == handoff.family && k.live(now))
            .ok_or_else(refused)?;
        let kept = Kept {
            person: from.person.clone(),
            site: site.to_owned(),
            opened: from.opened,
            last: now,
            family: handoff.family,
        };
        let but = Some(kept.family.as_str());
        let brought = self.end_brought(&mut sessions, site, cookie_header, but, now);
        sessions.used(&kept.family, now);
        // Their handle lives on in the new session, so nobody is told.
        let same = |k: &Kept| k.family == kept.family && k.site == kept.site;
        let old: Vec<String> = sessions
            .kept
            .extract_if(|_, k| same(k))
            .map(|(id, _)| id)
            .collect();
        for id in old.into_iter().chain(brought) {
            sessions.replace(id, &kept.family, now);
        }
        sessions.kept.insert(id.clone(), kept);
        Ok((id, path))
    }

    /// A session for `person`: what the caller opens once the code
    /// [`Auth::finish`] gave was traded for them, or a test with a person
    /// had some other way. Returns the session id the cookie carries.
    pub fn open_session(&self, person: Person, now: i64) -> Result<String, String> {
        self.open(person, now, &self.sites.site(false), None)
    }

    /// [`Auth::open_session`] on `site` in a browser that brought this `Cookie`
    /// header: the new session's cookie takes the place of the one there, so
    /// what that one names ends as with [`Auth::sign_out_at`]. Where another
    /// sign-in of that browser took its place while this one was under way, that
    /// one ends too. Of more than [`SIGN_INS_MAX`] sign-ins of the person the one
    /// used longest ago ends. All is done under one hold of the lock, and only
    /// once nothing can go wrong.
    pub(crate) fn open(
        &self,
        mut person: Person,
        now: i64,
        site: &str,
        cookie_header: Option<&str>,
    ) -> Result<String, String> {
        let id = self.ids.next_id()?;
        let mut sessions = lock(&self.sessions);
        let brought = self.end_brought(&mut sessions, site, cookie_header, None, now);
        self.end(&mut sessions, |k| !k.live(now));
        for old in brought {
            sessions.replace(old, &id, now);
        }
        sessions.count(&mut person);
        for family in sessions.over_the_most(&person, &id) {
            self.end_family(&mut sessions, &family);
        }
        let kept = Kept {
            person,
            site: site.to_owned(),
            opened: now,
            last: now,
            family: id.clone(),
        };
        sessions.kept.insert(id.clone(), kept);
        Ok(id)
    }

    /// Whether [`Auth::finish`] would take `state` in this browser now. Nothing
    /// is used up by asking.
    pub(crate) fn may_finish(
        &self,
        site: &str,
        state: &str,
        cookie_header: Option<&str>,
        now: i64,
    ) -> Result<String, String> {
        let ours = self.marks.is_ours(Kind::Provider, site, state, now);
        let path = self.path_back(site, state, cookie_header);
        path.filter(|_| ours && !self.marks.is_used(state))
            .ok_or_else(|| {
                "the sign-in is not one this browser started, or it took too long".to_owned()
            })
    }

    /// GitHub's answer on `site`. The state must be one this server gave
    /// out, once, in the last [`STATE_TTL`] seconds, for this site, and the
    /// browser must hold its nonce. Returns the code, for the caller to
    /// trade for the person and open their session with
    /// [`Auth::open_session`], and the path to go back to. Nothing is
    /// traded for a code of another shape.
    pub fn finish(
        &self,
        site: &str,
        code: &str,
        state: &str,
        cookie_header: Option<&str>,
        now: i64,
    ) -> Result<Finished, String> {
        let path = self.may_finish(site, state, cookie_header, now)?;
        if !self.marks.use_up(state, now) {
            return Err("the sign-in was finished already".to_owned());
        }
        if code.is_empty()
            || !code
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            return Err("the sign-in's answer holds no code".into());
        }
        Ok(Finished {
            code: code.to_owned(),
            path,
        })
    }

    /// Forgets the session the cookie names on the landing site, and every
    /// session of its family: the landing one and those handed from it to the
    /// other sites, and the hand-offs none of them has taken yet.
    pub fn sign_out(&self, cookie_header: Option<&str>) {
        self.sign_out_at(&self.sites.site(false), cookie_header);
    }

    /// [`Auth::sign_out`] on `site`, by its session cookie's name. Of two
    /// cookies with that name, which sign nobody in, each one's session ends:
    /// whoever is told that they are signed out is.
    pub fn sign_out_at(&self, site: &str, cookie_header: Option<&str>) {
        self.end_named(&mut lock(&self.sessions), site, cookie_header);
    }

    /// Ends what the session cookies of `site` name: [`Auth::sign_out_at`].
    fn end_named(&self, sessions: &mut Sessions, site: &str, cookie_header: Option<&str>) {
        let name = cookie_names(site).0;
        for id in cookie_header.iter().flat_map(|h| cookies_of(h, name)) {
            let Some(family) = sessions.kept.get(id).map(|k| k.family.clone()) else {
                continue;
            };
            self.end_family(sessions, &family);
        }
    }

    /// Ends the sign-ins whose sessions the browser of this `Cookie` header had on
    /// `site`, also one that took the place of the session it still brings, but not
    /// that of the family `but`. Returns the ids it brought of those that ended, for
    /// the caller to [`Sessions::replace`].
    fn end_brought(
        &self,
        sessions: &mut Sessions,
        site: &str,
        cookie_header: Option<&str>,
        but: Option<&str>,
        now: i64,
    ) -> Vec<String> {
        let name = cookie_names(site).0;
        let mut brought = Vec::new();
        for old in cookie_header.iter().flat_map(|h| cookies_of(h, name)) {
            let family = sessions.family_now(old, now);
            if let Some(family) = family.filter(|f| but != Some(f.as_str())) {
                self.end_family(sessions, &family);
                brought.push(old.to_owned());
            }
        }
        brought
    }

    /// Ends every session of `family`, with the hand-offs none has taken yet.
    fn end_family(&self, sessions: &mut Sessions, family: &str) {
        self.end(sessions, |k| k.family == family);
        lock(&self.handoffs).retain(|_, h| h.family != family);
    }

    /// Industry was asked with the handle of `person`, and GitHub no longer
    /// takes its token: ends the sessions of that person up to that sign-in,
    /// with the hand-offs of those sessions, so the next press has to go
    /// through the sign-in again. Whose a session is goes by the account, whatever
    /// its login is, and by the login only where one of the two names no
    /// account. A later sign-in has a newer token,
    /// and stays until it is said of its own handle. A token that has run out by
    /// `now`, or does within [`OWN_END`], ends its own sign-in alone: it says
    /// nothing of the others, which have ends of their own.
    ///
    /// This is for the answer to a sign-out, which is asked when the handle has
    /// no session left. For any other question it is [`Auth::end_login_in`].
    pub fn end_login(&self, person: &Person, now: i64) {
        self.end_login_of(&mut lock(&self.sessions), person, now);
    }

    /// [`Auth::end_login`], when a session with the handle of `person` still
    /// lives at `now`, and nothing else. A handle whose sessions have ended was
    /// given back, and industry says `signed-out` of one it does not know too:
    /// that tells nothing of the person's other sign-ins. The look and the end
    /// are under one hold of the lock.
    pub fn end_login_in(&self, person: &Person, now: i64) {
        let mut sessions = lock(&self.sessions);
        let mut kept = sessions.kept.values();
        if kept.any(|k| k.person.handle == person.handle && k.live(now)) {
            self.end_login_of(&mut sessions, person, now);
        }
    }

    fn end_login_of(&self, sessions: &mut Sessions, person: &Person, now: i64) {
        let alone = person.runs_out(now);
        self.end(sessions, |k| {
            if alone {
                return k.person.handle == person.handle;
            }
            k.person.sign_in <= person.sign_in && k.person.is(person)
        });
        let left: HashSet<&str> = sessions.kept.values().map(|k| k.family.as_str()).collect();
        lock(&self.handoffs).retain(|_, h| left.contains(h.family.as_str()));
    }

    /// Whether the session `id` is live, without starting its clock again: an
    /// open stream is not a request. One past its
    /// time ends here.
    pub(crate) fn alive(&self, id: &str, now: i64) -> bool {
        let mut sessions = lock(&self.sessions);
        let live = sessions.kept.get(id).is_some_and(|k| k.live(now));
        if !live {
            self.end(&mut sessions, |k| !k.live(now));
        }
        live
    }

    /// Ends every session that is past its time.
    pub fn sweep(&self, now: i64) {
        self.end(&mut lock(&self.sessions), |k| !k.live(now));
    }

    /// Whether the nonce the request brings to `site` is the one made with
    /// `state`, and not another sign-in's of the same browser.
    pub(crate) fn is_nonce_of(&self, site: &str, state: &str, cookie_header: Option<&str>) -> bool {
        self.path_back(site, state, cookie_header).is_some()
    }

    /// The state of the hand-off that `code` is for, if one waits for it.
    pub(crate) fn state_of(&self, code: &str) -> Option<String> {
        lock(&self.handoffs).get(code).map(|h| h.state.clone())
    }

    /// A landing session for `person` without GitHub's web flow: for a test.
    pub fn session_for(&self, person: Person, now: i64) -> Result<String, String> {
        self.open_session(person, now)
    }
}

/// Makes room for one more hand-off. Of a full table it drops the oldest of
/// the family that has the most, so nobody's many drop another's one.
fn make_room(handoffs: &mut HashMap<String, Handoff>) {
    while handoffs.len() >= STATES_MAX {
        let mut of: HashMap<&str, usize> = HashMap::new();
        for h in handoffs.values() {
            *of.entry(&h.family).or_default() += 1;
        }
        let first = handoffs
            .iter()
            .max_by_key(|(_, h)| (of[h.family.as_str()], std::cmp::Reverse(h.at)))
            .map(|(code, _)| code.clone());
        let Some(first) = first else { break };
        handoffs.remove(&first);
    }
}

/// Where GitHub sends a person back to on `site`.
pub fn callback(site: &str) -> String {
    format!("{}/auth/callback", site.trim_end_matches('/'))
}

/// A cookie's value in a `Cookie` header. Of two with one name and different
/// values neither counts: only one of them can be ours, and the header does
/// not say which.
fn cookie_of<'a>(header: &'a str, name: &str) -> Option<&'a str> {
    let mut ours = cookies_of(header, name);
    let first = ours.next()?;
    ours.all(|v| v == first).then_some(first)
}

/// The value of each cookie `name` in a `Cookie` header. Around a pair only a
/// space and a tab are left out, as a browser does when it sets one: with
/// anything else before it a name is another name.
fn cookies_of<'a>(header: &'a str, name: &str) -> impl Iterator<Item = &'a str> {
    header
        .split(';')
        .filter_map(|p| p.trim_matches([' ', '\t']).split_once('='))
        .filter(move |(k, _)| *k == name)
        .map(|(_, v)| v)
}

fn is_id(v: &str) -> bool {
    v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The session id in a `Cookie` header sent to `site`, if it holds one that
/// could be ours.
pub fn session_of<'a>(site: &str, header: &'a str) -> Option<&'a str> {
    cookie_of(header, cookie_names(site).0).filter(|v| is_id(v))
}

/// The names of the session's and the nonce's cookies on `site`: with the
/// `__Host-` prefix on https, where a browser keeps it to that origin. Over
/// http a browser refuses the prefix, and the settings allow http only under
/// a suffix of one label, where no other name can set a cookie this one is
/// sent (`settings::host_sites_apart`).
pub fn cookie_names(site: &str) -> (&'static str, &'static str) {
    if site.starts_with("https://") {
        (HOST_COOKIE, HOST_NONCE)
    } else {
        (COOKIE, NONCE)
    }
}

/// The `Set-Cookie` value of a new session on `site`: host-only, so it goes
/// to that site alone; `Secure` when the site is https. The browser keeps it as
/// long as a session can live.
pub fn set_cookie(site: &str, id: &str) -> String {
    let pair = format!("{}={id}", cookie_names(site).0);
    cookie(site, &pair, "/", SESSION_MAX)
}

/// The `Set-Cookie` value that forgets the session in the browser.
pub fn clear_cookie(site: &str) -> String {
    cookie(site, &format!("{}=", cookie_names(site).0), "/", 0)
}

/// Where a browser sends the nonce of `site`: over http to the sign-in's own
/// paths, over https everywhere, as the `__Host-` prefix asks.
fn nonce_path(site: &str) -> &'static str {
    if site.starts_with("https://") {
        "/"
    } else {
        "/auth"
    }
}

/// The `Set-Cookie` value of a sign-in's nonce.
pub fn nonce_cookie(site: &str, nonce: &str) -> String {
    let pair = format!("{}={nonce}", cookie_names(site).1);
    cookie(site, &pair, nonce_path(site), STATE_TTL)
}

/// The `Set-Cookie` value that forgets the nonce once it is used.
pub fn clear_nonce(site: &str) -> String {
    let pair = format!("{}=", cookie_names(site).1);
    cookie(site, &pair, nonce_path(site), 0)
}

/// [`nonce_cookie`] on a host site: at `Path=/` over http too.
pub fn host_site_nonce_cookie(site: &str, nonce: &str) -> String {
    let pair = format!("{}={nonce}", cookie_names(site).1);
    cookie(site, &pair, "/", STATE_TTL)
}

/// [`clear_nonce`] on a host site.
pub fn clear_host_site_nonce(site: &str) -> String {
    cookie(site, &format!("{}=", cookie_names(site).1), "/", 0)
}

fn cookie(site: &str, pair: &str, path: &str, max_age: i64) -> String {
    let mut c = format!("{pair}; Path={path}; HttpOnly; SameSite=Lax; Max-Age={max_age}");
    if site.starts_with("https://") {
        c.push_str("; Secure");
    }
    c
}

/// Whether a POST's `Origin` header is the site's own. A browser sends one
/// with every POST; none, or another site's, is refused.
pub fn same_origin(origin_header: Option<&str>, site: &str) -> bool {
    origin_header.is_some_and(|o| o.trim_end_matches('/') == site.trim_end_matches('/'))
}

/// The path a sign-in link carries: a path on the site the person was on.
/// Anything else is the site's front page, so no link can send a person
/// signing in to another site.
pub fn back_of(path: Option<&str>) -> String {
    let ok = |p: &&str| {
        p.starts_with('/')
            && !p.starts_with("//")
            && p.len() <= 512
            && p.bytes().all(|b| b.is_ascii_graphic() && b != b'\\')
    };
    path.filter(ok).unwrap_or("/").to_owned()
}

/// Whether a request for `path` wants data, which answers 401 without a
/// session, rather than a page, which answers with the sign-in page.
pub fn wants_data(path: &str) -> bool {
    path.starts_with("/api/")
        || path.ends_with(".json")
        || path == "/live"
        || path.ends_with("/live")
}

/// `s` as a URL query value.
pub fn form(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// A query value back from the URL form.
pub fn unform(s: &str) -> Option<String> {
    let mut out = Vec::new();
    let mut bytes = s.bytes();
    while let Some(b) = bytes.next() {
        match b {
            b'%' => {
                let hi = (bytes.next()? as char).to_digit(16)?;
                let lo = (bytes.next()? as char).to_digit(16)?;
                out.push((hi * 16 + lo) as u8);
            }
            b'+' => out.push(b' '),
            b => out.push(b),
        }
    }
    String::from_utf8(out).ok()
}

/// Whether `v` could be the challenge of a verifier an annex's page keeps, its
/// SHA-256 as PKCE's S256 makes it (RFC 7636, 4.2): 32 bytes in base64url, unpadded.
pub fn is_challenge(v: &str) -> bool {
    v.len() == 43
        && base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(v)
            .is_ok_and(|b| b.len() == 32)
}
