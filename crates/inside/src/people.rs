//! The calls that sign a person in and out, 25 to 29 (the design's 2.4 and
//! 3). The program gets a login and a random handle. The person's token stays
//! with industry.
//!
//! Three things set these calls apart from the others here:
//!
//! - each goes out once, on a connection of its own. No failure is tried
//!   again: a code is good once, and a lost answer is a failed sign-in;
//! - each has a time limit, and its body and its answer a size limit;
//! - an error says what went wrong in words of this file alone, never in
//!   those of the answer, of serde or of the transport, so nothing secret
//!   gets into a log through one.

use std::fmt;
use std::path::Path;
use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt, Full, LengthLimitError, Limited};
use hyper::body::Incoming;
use hyper::header::{CONTENT_TYPE, HeaderValue};
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::client::legacy::Client;
use hyper_util::rt::TokioExecutor;
use serde::Serialize;
use serde::de::DeserializeOwned;
use tehas_interface_model::people::{
    ExchangeAsk, Exchanged, FrameAsk, FrameCode, Link, LinkAsk, ReadsAnswer, ReadsWord, Secret,
};

use crate::call::{self, Call, PersonHandle};
use crate::calls::listed;
use crate::client::{Inside, X_REQUEST_ID, carried, is_name, person};
use crate::connect::UiConnector;
use crate::error;

/// One of these calls, and how long it may take from the connection to the
/// last byte of the answer.
struct Endpoint {
    name: &'static str,
    limit: Duration,
}

const fn endpoint(name: &'static str, seconds: u64) -> Endpoint {
    Endpoint {
        name,
        limit: Duration::from_secs(seconds),
    }
}

// Every time limit of these calls. A sign-in has one of a few places while it
// waits for 25 or 26, so neither may wait for long. 26 has the time of a trade
// with the provider, 5 seconds to connect and 29 for the answer, and some to
// spare. A trade that takes longer is a failed sign-in, and another begins.
const LINK: Endpoint = endpoint("25 people link", 5);
const EXCHANGE: Endpoint = endpoint("26 people exchange", 45);
const READS: Endpoint = endpoint("27 people reads", 10);
// Nobody waits for 28, but the next ones wait for it.
const SIGN_OUT: Endpoint = endpoint("28 people sign-out", 5);
const FRAME: Endpoint = endpoint("29 people frame", 10);

/// The largest body one of these calls sends.
const ASK_MAX: usize = 8 << 10;
/// The largest answer one of these calls reads.
const ANSWER_MAX: usize = 16 << 10;
/// The longest sentence of a refusal that is handed on, in characters.
const TITLE_MAX: usize = 200;

/// Who signed in, as industry answers it.
#[derive(Clone, Debug)]
pub struct SignedIn {
    pub login: String,
    /// What the program names the person by in every later call.
    pub handle: PersonHandle,
    /// When their sign-in ends at the provider, in seconds since 1970. None
    /// when the provider names no end.
    pub ends_at: Option<i64>,
    /// Their account at the provider, whatever its login is by now. None when the
    /// answer names none.
    pub account: Option<String>,
}

/// Whether a person, or anybody at all, may read a factory's repository.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reads {
    Yes,
    No,
    /// There is no factory of this name, so there is nothing to read.
    NoFactory,
    /// It could not be found out, whatever the reason. The caller refuses.
    Unsure,
    /// The provider no longer takes the person's credential. The caller
    /// refuses, and ends the sessions that the design's 2.6 says.
    SignedOut,
}

/// What industry said to call 27.
#[derive(Clone, Debug)]
pub enum ReadsSaid {
    Word(Reads),
    /// It has no word, and asking again tells no more: its own page refuses the
    /// person with this, which has a title. None where it has no such page, or its
    /// sentence is none to show.
    Shut(Option<Refusal>),
}

/// The kinds of the refusals of call 27 that are a [`ReadsSaid::Shut`], each with
/// its status. The last has no page of its own.
const FORBIDDEN: (StatusCode, &str) = (StatusCode::FORBIDDEN, "forbidden");
const NOT_REACHED: (StatusCode, &str) = (StatusCode::SERVICE_UNAVAILABLE, "unavailable");
const NO_WAY_TO_TELL: (StatusCode, &str) = (StatusCode::SERVICE_UNAVAILABLE, "no-way-to-tell");

/// Why one of these calls gave nothing. Neither `Display` nor `Debug` shows
/// anything that was sent or answered but a status.
#[derive(Clone, Debug)]
pub enum PeopleError {
    /// Industry refused.
    Refused(Refusal),
    /// The provider no longer takes the person's credential
    /// (`is_signed_out`). Only a call that named a
    /// person ends so.
    SignedOut { endpoint: &'static str },
    /// Industry did not answer: no socket, a 5xx that says nothing to a
    /// person, an answer that broke off, or the time limit.
    Quiet {
        endpoint: &'static str,
        why: &'static str,
    },
    /// Industry answered with what this call never answers.
    Answer {
        endpoint: &'static str,
        why: &'static str,
    },
    /// The call was not sent.
    NotSent {
        endpoint: &'static str,
        why: &'static str,
    },
}

/// A refusal of industry's.
#[derive(Clone)]
pub struct Refusal {
    endpoint: &'static str,
    status: StatusCode,
    kind: Option<String>,
    title: Option<String>,
}

impl Refusal {
    fn is(&self, (status, kind): (StatusCode, &str)) -> bool {
        self.status == status && self.kind.as_deref() == Some(kind)
    }

    /// What the refusal of a call 27 says, or None where it is a doubt that may
    /// pass.
    fn shut(self) -> Option<ReadsSaid> {
        if self.is(NO_WAY_TO_TELL) {
            return Some(ReadsSaid::Shut(None));
        }
        let own = self.is(FORBIDDEN) || self.is(NOT_REACHED);
        own.then(|| ReadsSaid::Shut(Some(self).filter(|own| own.title.is_some())))
    }

    pub fn status(&self) -> StatusCode {
        self.status
    }

    /// The sentence for the person, as industry wrote it: the title of its
    /// problem. None when the refusal had none, or one that is no sentence to
    /// show: too long, with a control character, or with something in it that
    /// the call sent and that is never shown.
    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }
}

impl fmt::Debug for Refusal {
    /// The title is for the person. A log gets the status.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Refusal")
            .field("endpoint", &self.endpoint)
            .field("status", &self.status)
            .finish_non_exhaustive()
    }
}

impl fmt::Display for PeopleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PeopleError::Refused(r) => write!(f, "{}: industry refused, {}", r.endpoint, r.status),
            PeopleError::SignedOut { endpoint } => {
                write!(
                    f,
                    "{endpoint}: the provider no longer takes this credential"
                )
            }
            PeopleError::Quiet { endpoint, why } => {
                write!(f, "{endpoint}: industry is not answering: {why}")
            }
            PeopleError::Answer { endpoint, why } => write!(f, "{endpoint}: {why}"),
            PeopleError::NotSent { endpoint, why } => write!(f, "{endpoint}: not sent: {why}"),
        }
    }
}

impl std::error::Error for PeopleError {}

/// The way these calls go: a connection for each, and no second try. The
/// pooled client of the other calls sends a call again when a kept connection
/// turns out to be closed.
#[derive(Clone)]
pub(crate) struct Once(Client<UiConnector, Full<Bytes>>);

impl Once {
    pub(crate) fn new(ui_sock: &Path) -> Once {
        Once(
            Client::builder(TokioExecutor::new())
                .pool_max_idle_per_host(0)
                .retry_canceled_requests(false)
                .build(UiConnector::new(ui_sock)),
        )
    }

    /// One request as it stands. The presses go this way too, and the relay's
    /// (33).
    pub(crate) async fn request(
        &self,
        request: Request<Full<Bytes>>,
    ) -> Result<Response<Incoming>, hyper_util::client::legacy::Error> {
        listed(&request);
        self.0.request(request).await
    }

    async fn sign_out(&self, call: &Call) -> Result<(), PeopleError> {
        let who = Some(SIGN_OUT.person(call)?);
        let sent = Sent::default();
        let answer = self
            .send(&SIGN_OUT, Method::DELETE, "", who, sent, call)
            .await?;
        if answer.status == StatusCode::NO_CONTENT {
            Ok(())
        } else {
            Err(SIGN_OUT.answered("the status is not 204"))
        }
    }

    /// Sends one call, once, and reads its answer within the call's time
    /// limit. A refusal is an error. `who` is the person it names, if any.
    async fn send(
        &self,
        endpoint: &Endpoint,
        method: Method,
        rest: &str,
        who: Option<&PersonHandle>,
        sent: Sent<'_>,
        call: &Call,
    ) -> Result<Answer, PeopleError> {
        let slash = if rest.is_empty() { "" } else { "/" };
        let mut request = Request::builder()
            .method(method)
            .uri(format!("http://ui.sock/v1/people{slash}{rest}"))
            .header(X_REQUEST_ID, call::request_id(call));
        if sent.body.is_some() {
            request = request.header(CONTENT_TYPE, "application/json");
        }
        let mut request = request
            .body(Full::new(sent.body.unwrap_or_default()))
            .map_err(|_| endpoint.unsent("the request id is none a header can carry"))?;
        let with = carried(endpoint.name, who.map(person))
            .map_err(|_| endpoint.unsent("the handle is none a header can carry"))?;
        request.headers_mut().extend(with);

        let answered = async {
            let answer = self.request(request).await.map_err(|e| {
                endpoint.quiet(if e.is_connect() {
                    "ui.sock took no connection"
                } else {
                    "the connection ended with no answer"
                })
            })?;
            let (head, body) = answer.into_parts();
            let body = Limited::new(body, ANSWER_MAX).collect().await;
            let body = body.map_err(|e| {
                if e.is::<LengthLimitError>() {
                    endpoint.answered("the answer is too long")
                } else {
                    endpoint.quiet("the answer broke off")
                }
            })?;
            Ok((head, body.to_bytes()))
        };
        let (head, body) = tokio::time::timeout(endpoint.limit, answered)
            .await
            .map_err(|_| endpoint.quiet("the time limit passed"))??;
        let answer = Answer {
            status: head.status,
            content_type: head.headers.get(CONTENT_TYPE).cloned(),
            body,
        };
        let mut hush = sent.hush.to_vec();
        hush.extend(who.map(PersonHandle::expose));
        match endpoint.refusal(&answer, who.is_some(), &hush) {
            Some(refusal) => Err(refusal),
            None => Ok(answer),
        }
    }
}

impl Inside {
    /// Endpoint 25, `POST people/link`: the provider's address that signs a
    /// person in who is on `site`, a whole origin, and sends them back there
    /// with `state`. The state is in the address, which is an https one of
    /// `web_host`, the code host of `hello`, with no user part and no port.
    pub async fn sign_in_link(
        &self,
        web_host: &str,
        site: &str,
        state: &Secret,
        call: &Call,
    ) -> Result<Secret, PeopleError> {
        let ask = LinkAsk {
            site: site.to_owned(),
            state: state.clone(),
        };
        let link: Link = self
            .post(&LINK, "link", None, &ask, &[state.expose()], call)
            .await?;
        if !is_on(link.url.expose(), web_host) {
            return Err(LINK.answered("the address is none of the code host"));
        }
        Ok(link.url)
    }

    /// Endpoint 26, `POST people/exchange`: the person, for the code the
    /// provider sent to `site`. Whatever goes wrong, the code is spent and the
    /// sign-in has failed. The handle of an answer whose login is none is given
    /// back (28) beside this, which does not wait for it.
    pub async fn exchange(
        &self,
        site: &str,
        code: &Secret,
        call: &Call,
    ) -> Result<SignedIn, PeopleError> {
        let ask = ExchangeAsk {
            site: site.to_owned(),
            code: code.clone(),
        };
        let who: Exchanged = self
            .post(&EXCHANGE, "exchange", None, &ask, &[code.expose()], call)
            .await?;
        if !is_random_id(&who.handle) {
            return Err(EXCHANGE.answered("the handle is none"));
        }
        let handle = PersonHandle::new(who.handle.expose());
        let odd = if !is_login(&who.login) {
            Some("the login is none")
        } else if !who.account.as_deref().is_none_or(is_account) {
            Some("the account is none")
        } else {
            None
        };
        if let Some(odd) = odd {
            let once = self.once.clone();
            tokio::spawn(async move { once.sign_out(&Call::none().person(handle)).await });
            return Err(EXCHANGE.answered(odd));
        }
        Ok(SignedIn {
            login: who.login,
            handle,
            ends_at: who.ends_at,
            account: who.account,
        })
    }

    /// Endpoint 27, `GET people/reads/{f}`: whether the person of `call` may
    /// read the repository of `factory`. For nobody it asks whether the
    /// repository is open to all. Nothing is kept here.
    pub async fn reads(&self, factory: &str, call: &Call) -> Reads {
        match self.reads_said(factory, call).await {
            Some(ReadsSaid::Word(reads)) => reads,
            Some(ReadsSaid::Shut(_)) | None => Reads::Unsure,
        }
    }

    /// The same, with None where industry did not answer, which is another doubt
    /// than the [`Reads::Unsure`] that it says itself, and with what it refuses the
    /// person with where asking again tells no more.
    pub async fn reads_said(&self, factory: &str, call: &Call) -> Option<ReadsSaid> {
        // Industry is not asked about what no factory can be called.
        if !is_name(factory) {
            return Some(ReadsSaid::Word(Reads::NoFactory));
        }
        let path = format!("reads/{factory}");
        let who = call.person.as_ref();
        let sent = Sent::default();
        let answer = self
            .once
            .send(&READS, Method::GET, &path, who, sent, call)
            .await;
        let answer = answer.and_then(|answer| READS.read::<ReadsAnswer>(&answer));
        match answer {
            Ok(ReadsAnswer { reads }) => Some(ReadsSaid::Word(match reads {
                ReadsWord::Yes => Reads::Yes,
                ReadsWord::No => Reads::No,
                ReadsWord::NoFactory => Reads::NoFactory,
                ReadsWord::Unsure => Reads::Unsure,
            })),
            Err(PeopleError::SignedOut { .. }) => Some(ReadsSaid::Word(Reads::SignedOut)),
            // For nobody there is nothing to say but the sign-in.
            Err(PeopleError::Refused(refusal)) if who.is_some() => refusal.shut(),
            Err(_) => None,
        }
    }

    /// Endpoint 28, `DELETE people`: industry drops the handle of `call` and
    /// what it holds under it. A handle it no longer has is no error.
    pub async fn sign_out(&self, call: &Call) -> Result<(), PeopleError> {
        self.once.sign_out(call).await
    }

    /// Endpoint 29, `POST people/frame`: a one-use code for the person of
    /// `call`, for the annex at `origin`, bound to `challenge`: the SHA-256 of
    /// the verifier in base64url with no padding, 43 characters.
    pub async fn frame_code(
        &self,
        origin: &str,
        challenge: &Secret,
        call: &Call,
    ) -> Result<Secret, PeopleError> {
        let who = Some(FRAME.person(call)?);
        let ask = FrameAsk {
            origin: origin.to_owned(),
            challenge: challenge.clone(),
        };
        let hush = [challenge.expose(), origin];
        let answer: FrameCode = self.post(&FRAME, "frame", who, &ask, &hush, call).await?;
        if !is_random_id(&answer.code) {
            return Err(FRAME.answered("the code is none"));
        }
        Ok(answer.code)
    }

    /// One `POST` of JSON that a 200 of JSON answers. `hush` is
    /// what `ask` holds that no sentence may repeat.
    async fn post<T: DeserializeOwned>(
        &self,
        endpoint: &Endpoint,
        rest: &str,
        who: Option<&PersonHandle>,
        ask: &impl Serialize,
        hush: &[&str],
        call: &Call,
    ) -> Result<T, PeopleError> {
        let body = serde_json::to_vec(ask).map_err(|_| endpoint.unsent("the body is no JSON"))?;
        if body.len() > ASK_MAX {
            return Err(endpoint.unsent("the body is too long"));
        }
        let sent = Sent {
            body: Some(Bytes::from(body)),
            hush,
        };
        let answer = self
            .once
            .send(endpoint, Method::POST, rest, who, sent, call)
            .await?;
        endpoint.read(&answer)
    }
}

/// What a call sends: its body, and what in it no sentence of the answer may
/// repeat: a secret, and an origin that anybody may have written.
#[derive(Default)]
struct Sent<'a> {
    body: Option<Bytes>,
    hush: &'a [&'a str],
}

/// An answer as it came.
struct Answer {
    status: StatusCode,
    content_type: Option<HeaderValue>,
    body: Bytes,
}

impl Endpoint {
    fn quiet(&self, why: &'static str) -> PeopleError {
        let endpoint = self.name;
        PeopleError::Quiet { endpoint, why }
    }

    fn answered(&self, why: &'static str) -> PeopleError {
        let endpoint = self.name;
        PeopleError::Answer { endpoint, why }
    }

    fn unsent(&self, why: &'static str) -> PeopleError {
        let endpoint = self.name;
        PeopleError::NotSent { endpoint, why }
    }

    /// The person of `call`, for a call that is for nobody else.
    fn person<'a>(&self, call: &'a Call) -> Result<&'a PersonHandle, PeopleError> {
        call.person
            .as_ref()
            .ok_or_else(|| self.unsent("it names no person"))
    }

    /// The refusal an answer is: any 4xx, and a 503 that has a sentence for
    /// the person. Every other 5xx is industry not answering. `hush` is what
    /// the sentence may not hold.
    fn refusal(&self, answer: &Answer, named: bool, hush: &[&str]) -> Option<PeopleError> {
        let status = answer.status;
        let content_type = answer.content_type.as_ref();
        if !status.is_client_error() && !status.is_server_error() {
            return None;
        }
        if named && error::is_signed_out(status, content_type, &answer.body) {
            let endpoint = self.name;
            return Some(PeopleError::SignedOut { endpoint });
        }
        let title = error::problem_title(content_type, &answer.body);
        let title = title.filter(|title| is_shown(title, TITLE_MAX, hush));
        let speaks = status == StatusCode::SERVICE_UNAVAILABLE && title.is_some();
        if status.is_server_error() && !speaks {
            return Some(self.quiet("it answered with a server error"));
        }
        Some(PeopleError::Refused(Refusal {
            endpoint: self.name,
            status,
            kind: error::problem_kind(content_type, &answer.body),
            title,
        }))
    }

    /// A 200 of `application/json` as its type. serde would take an array of
    /// the fields for the object too.
    fn read<T: DeserializeOwned>(&self, answer: &Answer) -> Result<T, PeopleError> {
        if answer.status != StatusCode::OK {
            return Err(self.answered("the status is not 200"));
        }
        if !error::is_type(answer.content_type.as_ref(), "application/json") {
            return Err(self.answered("the answer is no JSON"));
        }
        Some(&answer.body)
            .filter(|b| b.trim_ascii_start().starts_with(b"{"))
            .and_then(|b| serde_json::from_slice(b).ok())
            .ok_or_else(|| self.answered("the answer does not read"))
    }
}

/// Whether a refusal's title is a sentence to show: of `max` characters at the
/// most, with no control character, and with none of `hush` in it.
pub(crate) fn is_shown(title: &str, max: usize, hush: &[&str]) -> bool {
    let mut hush = hush.iter().filter(|h| !h.is_empty());
    title.chars().count() <= max
        && !title.contains(char::is_control)
        && !hush.any(|h| title.contains(*h))
}

/// Whether `url` is an https address of `host` itself, with no user part and
/// no port, in characters a header can carry.
fn is_on(url: &str, host: &str) -> bool {
    let rest = url
        .strip_prefix("https://")
        .filter(|_| !host.is_empty())
        .and_then(|rest| rest.strip_prefix(host));
    rest.is_some_and(|r| r.starts_with(['/', '?'])) && url.bytes().all(|b| b.is_ascii_graphic())
}

/// Whether `login` may be carried as one, by industry's own rule: up to 39
/// letters, digits, hyphens and underscores, a letter or a digit first. A
/// managed user's is `<handle>_<shortcode>`, and an old account's may have a
/// hyphen last or two together.
fn is_login(login: &str) -> bool {
    let odd = |c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_';
    (1..=39).contains(&login.len()) && !login.contains(odd) && !login.starts_with(['-', '_'])
}

/// Whether `account` can be an account's id at a code host: a number or another
/// short id, 1 to 19 letters, digits and hyphens, or a UUID.
fn is_account(account: &str) -> bool {
    let odd = |c: char| !c.is_ascii_alphanumeric() && c != '-';
    let short = (1..=19).contains(&account.len()) && !account.contains(odd);
    short || is_uuid(account)
}

/// Whether `id` is written as a UUID is: 32 hex digits, with hyphens as in 8-4-4-4-12.
fn is_uuid(id: &str) -> bool {
    let hex = |part: &str| part.bytes().all(|b| b.is_ascii_hexdigit());
    id.split('-').map(str::len).eq([8, 4, 4, 4, 12]) && id.split('-').all(hex)
}

/// Whether `id` is one industry's random source writes: 32 bytes as
/// lower-case hex. A provider's token is none.
fn is_random_id(id: &Secret) -> bool {
    let id = id.expose();
    id.len() == 64 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}
