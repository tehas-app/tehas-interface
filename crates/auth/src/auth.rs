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
//! Obeya is shown in a frame on each factory's dashboard, on a name of its
//! own, where neither site's cookie reaches (tehas-obeya's spec
//! `2026-11-18-obeya.md`, "Sign-in"). The frame opens the landing site's
//! `/auth/frame` in a pop-up with the challenge of a verifier it made and
//! keeps, as PKCE does. The pop-up, signed in, hands the frame a one-use
//! code by `postMessage` to Obeya's origin alone. Obeya trades the code and
//! the verifier, with its key, for a frame session, which the frame sends
//! as a header, never as a cookie. A frame session lives in memory beside
//! the others and ends when its person signs out. Each code and frame
//! session belongs to the program it was made for, its [`Seat`], and only
//! that program's routes take it.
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
use sha2::{Digest, Sha256};

use crate::marks::{Kind, Marks};
use crate::names;
use crate::secret::Secret;
use crate::secrets::{random_id, same};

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
/// The most codes kept at once, and the most used states.
pub const STATES_MAX: usize = 1024;

/// A signed-in person: their login, the random handle industry knows them by,
/// which every call for them names, and when their sign-in ends at the
/// provider. Industry keeps their token at the provider; there is no place for
/// one here. `Debug` shows the handle as `Secret(..)`.
#[derive(Clone, Debug)]
pub struct Person {
    pub login: String,
    handle: Secret,
    ends_at: Option<i64>,
}

impl Person {
    /// `ends_at` is in seconds since 1970, and None when the provider names no
    /// end. Every session of the person's ends then at the latest.
    pub fn new(login: String, handle: Secret, ends_at: Option<i64>) -> Person {
        Person {
            login,
            handle,
            ends_at,
        }
    }

    /// Whether their sign-in is over at the provider.
    pub(crate) fn is_over(&self, now: i64) -> bool {
        self.ends_at.is_some_and(|end| end <= now)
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

/// How many sign-ins there had been when a call to industry went out. An
/// answer `signed-out` speaks of the provider's credentials as they were then,
/// so it ends the sessions of those sign-ins and of none after them
/// ([`Auth::end_login`]). It is counted here, and no clock has a part in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Asked(u64);

/// The sessions by their ids, and the count of the sign-ins, under one lock.
#[derive(Default)]
struct Sessions {
    kept: HashMap<String, Kept>,
    sign_ins: u64,
}

impl Sessions {
    /// A use of one session of `family` at `now` is a use of each: the idle time
    /// is the sign-in's, not a site's, and so they run out together.
    fn used(&mut self, family: &str, now: i64) {
        let ours = self.kept.values_mut().filter(|k| k.family == family);
        ours.for_each(|k| k.last = now);
    }

    fn asked(&self) -> Asked {
        Asked(self.sign_ins)
    }
}

struct Kept {
    person: Person,
    /// Which sign-in it comes from, counted from one. One handed to another
    /// site has the number of the one it was handed from.
    sign_in: u64,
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

/// The program a frame's code and session are for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seat {
    Obeya,
}

/// A code handed to a program's frame, until the program takes it.
struct FrameCode {
    at: i64,
    seat: Seat,
    challenge: String,
    person: Person,
    /// The sign-in it comes from ([`Kept`]), and when that was.
    sign_in: u64,
    opened: i64,
}

/// A session a program's frame holds, sent as a header.
struct Frame {
    seat: Seat,
    person: Person,
    sign_in: u64,
    opened: i64,
    last: i64,
}

/// The sessions, in memory, and what the sign-ins under way are checked by.
pub struct Auth {
    pub sites: Sites,
    marks: Marks,
    sessions: Mutex<Sessions>,
    /// Who has no session left under their handle, until the caller has told
    /// industry ([`Auth::dropped`]).
    dropped: Mutex<Vec<(Person, Asked)>>,
    /// Locked after `sessions` where both are held.
    handoffs: Mutex<HashMap<String, Handoff>>,
    frame_codes: Mutex<HashMap<String, FrameCode>>,
    frames: Mutex<HashMap<String, Frame>>,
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
            frame_codes: Mutex::new(HashMap::new()),
            frames: Mutex::new(HashMap::new()),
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
        let asked = sessions.asked();
        self.end_as_of(sessions, asked, gone);
    }

    /// [`Auth::end`], for an answer to what was asked at `asked`: what industry
    /// then says of these handles reaches no later sign-in either.
    fn end_as_of(&self, sessions: &mut Sessions, asked: Asked, gone: impl Fn(&Kept) -> bool) {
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
                dropped.push((k.person.clone(), asked));
            }
        }
    }

    /// Who has no session left under their handle since the last call: the
    /// caller tells industry that each handle is used no more. With each is what
    /// had been signed in when it lost its last session, or before the question
    /// whose answer ended that, for an answer `signed-out` to that call.
    pub fn dropped(&self) -> Vec<(Person, Asked)> {
        std::mem::take(&mut *lock(&self.dropped))
    }

    /// What has been signed in by now: to note before a call to industry goes
    /// out, for [`Auth::end_login`].
    pub fn asked(&self) -> Asked {
        lock(&self.sessions).asked()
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
    /// what is left of its time. Returns the session id and the path to go
    /// back to.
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
            sign_in: from.sign_in,
            opened: from.opened,
            last: now,
            family: handoff.family,
        };
        sessions.used(&kept.family, now);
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
    /// what that one names ends as with [`Auth::sign_out_at`]. Both are done
    /// under one hold of the lock, and only once nothing can go wrong. The old
    /// session is of an earlier sign-in, so what industry says of its handle
    /// does not reach the new one.
    pub(crate) fn open(
        &self,
        person: Person,
        now: i64,
        site: &str,
        cookie_header: Option<&str>,
    ) -> Result<String, String> {
        let id = self.ids.next_id()?;
        let mut sessions = lock(&self.sessions);
        self.end_named(&mut sessions, site, cookie_header);
        self.end(&mut sessions, |k| !k.live(now));
        sessions.sign_ins += 1;
        let kept = Kept {
            person,
            sign_in: sessions.sign_ins,
            opened: now,
            last: now,
            family: id.clone(),
        };
        sessions.kept.insert(id.clone(), kept);
        Ok(id)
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
        let refused =
            || "the sign-in is not one this browser started, or it took too long".to_owned();
        if !self.marks.is_ours(Kind::Provider, site, state, now) {
            return Err(refused());
        }
        let path = self
            .path_back(site, state, cookie_header)
            .ok_or_else(refused)?;
        if !self.marks.use_up(state, now) {
            return Err(refused());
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
    /// other sites, and the hand-offs none of them has taken yet. Every
    /// frame session of its person ends too: a frame's session is not tied
    /// to one browser's cookie, so it goes with the person.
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
            let Some((family, login)) = sessions
                .kept
                .get(id)
                .map(|k| (k.family.clone(), k.person.login.clone()))
            else {
                continue;
            };
            self.end(sessions, |k| k.family == family);
            lock(&self.handoffs).retain(|_, h| h.family != family);
            self.end_frames(&login, sessions.asked());
        }
    }

    /// Ends the sessions of `login`, with the hand-offs of those sessions and
    /// its frames: GitHub no longer takes its token, so the next press has to
    /// go through the sign-in again. `asked` is from before the call that said
    /// so ([`Auth::asked`]): whoever signed in after it has a newer token, and
    /// stays.
    pub fn end_login(&self, login: &str, asked: Asked) {
        let mut sessions = lock(&self.sessions);
        self.end_as_of(&mut sessions, asked, |k| {
            k.sign_in <= asked.0 && k.person.login.eq_ignore_ascii_case(login)
        });
        let left: HashSet<&str> = sessions.kept.values().map(|k| k.family.as_str()).collect();
        lock(&self.handoffs).retain(|_, h| left.contains(h.family.as_str()));
        self.end_frames(login, asked);
    }

    /// Ends `login`'s frame sessions of the sign-ins until `asked`, and the
    /// frame codes made for them.
    fn end_frames(&self, login: &str, asked: Asked) {
        let ends = |p: &Person, sign_in| sign_in <= asked.0 && p.login.eq_ignore_ascii_case(login);
        lock(&self.frame_codes).retain(|_, c| !ends(&c.person, c.sign_in));
        lock(&self.frames).retain(|_, f| !ends(&f.person, f.sign_in));
    }

    /// A one-use code for `seat`'s frame, for `person`, bound to the
    /// `challenge` the frame sent: good for [`HANDOFF_TTL`] seconds.
    pub fn frame_code(
        &self,
        seat: Seat,
        person: &Person,
        challenge: &str,
        now: i64,
    ) -> Result<String, String> {
        let code = self.ids.next_id()?;
        // The frame ends with the sign-in it comes from.
        let (sign_in, opened) = {
            let sessions = lock(&self.sessions);
            let from = sessions
                .kept
                .values()
                .find(|k| k.person.handle == person.handle);
            from.map_or((sessions.sign_ins, now), |k| (k.sign_in, k.opened))
        };
        let mut codes = lock(&self.frame_codes);
        codes.retain(|_, c| now - c.at <= HANDOFF_TTL);
        while codes.len() >= STATES_MAX {
            let Some(oldest) = codes
                .iter()
                .min_by_key(|(_, c)| c.at)
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            codes.remove(&oldest);
        }
        codes.insert(
            code.clone(),
            FrameCode {
                at: now,
                seat,
                challenge: challenge.to_owned(),
                person: person.clone(),
                sign_in,
                opened,
            },
        );
        Ok(code)
    }

    /// `seat` takes a frame's code with the verifier the frame kept: once,
    /// right or wrong, within [`HANDOFF_TTL`] seconds, and only when the code
    /// was made for `seat` and the verifier's [`challenge`] is the one it was
    /// made for. The answer is a new frame session of the same person.
    pub fn frame_take(&self, seat: Seat, code: &str, verifier: &str, now: i64) -> Option<String> {
        let c = lock(&self.frame_codes).remove(code)?;
        if c.seat != seat
            || now - c.at > HANDOFF_TTL
            || !is_verifier(verifier)
            || !same(challenge(verifier).as_bytes(), c.challenge.as_bytes())
        {
            return None;
        }
        let id = self.ids.next_id().ok()?;
        let mut frames = lock(&self.frames);
        frames.retain(|_, f| is_live(&f.person, f.opened, f.last, now));
        frames.insert(
            id.clone(),
            Frame {
                seat,
                person: c.person,
                sign_in: c.sign_in,
                opened: c.opened,
                last: now,
            },
        );
        Some(id)
    }

    /// The person a frame session of `seat` belongs to, if it is live; a
    /// live session's clock starts again.
    pub fn frame_person(&self, seat: Seat, id: &str, now: i64) -> Option<Person> {
        let mut frames = lock(&self.frames);
        let f = frames.get_mut(id).filter(|f| f.seat == seat)?;
        if !is_live(&f.person, f.opened, f.last, now) {
            frames.remove(id);
            return None;
        }
        f.last = now;
        Some(f.person.clone())
    }

    /// Whether a frame session is live, without starting its clock again:
    /// an open stream is not a request.
    pub fn frame_alive(&self, seat: Seat, id: &str, now: i64) -> bool {
        lock(&self.frames)
            .get(id)
            .is_some_and(|f| f.seat == seat && is_live(&f.person, f.opened, f.last, now))
    }

    /// Whether the session `id` is live, without starting its clock again, as
    /// [`Auth::frame_alive`]: an open stream is not a request. One past its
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

    /// Ends one frame session of `seat`, as its program signs the person
    /// out. Whether it was there.
    pub fn frame_end(&self, seat: Seat, id: &str) -> bool {
        let mut frames = lock(&self.frames);
        if frames.get(id).is_some_and(|f| f.seat == seat) {
            frames.remove(id);
            return true;
        }
        false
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

/// What a frame's verifier must be (RFC 7636, 4.1): 43 to 128 of its
/// unreserved characters, so it holds at least 256 bits a guess must find.
fn is_verifier(v: &str) -> bool {
    (43..=128).contains(&v.len())
        && v.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~'))
}

/// The challenge of a verifier: its SHA-256 in base64url, unpadded, as
/// PKCE's S256 makes it.
pub fn challenge(verifier: &str) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// Whether `v` could be a challenge: 32 bytes in base64url, unpadded.
pub fn is_challenge(v: &str) -> bool {
    v.len() == 43
        && base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(v)
            .is_ok_and(|b| b.len() == 32)
}

/// What a program's access tells the routes it shares with the workshop.
pub trait Served: Send + Sync {
    /// Whether the program is on for `factory`.
    fn serves(&self, factory: &str) -> bool;
    /// The sentence that says it is not.
    fn not_on(&self) -> &'static str;
}
