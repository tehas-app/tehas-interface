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
use hyper::header::{CONTENT_TYPE, HeaderValue};
use hyper::{Method, Request, StatusCode};
use hyper_util::client::legacy::Client;
use hyper_util::rt::TokioExecutor;
use serde::Serialize;
use serde::de::DeserializeOwned;
use tehas_interface_model::people::{
    ExchangeAsk, Exchanged, FrameAsk, FrameCode, Link, LinkAsk, ReadsAnswer, ReadsWord, Secret,
};

use crate::call::{self, Call, PersonHandle};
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

// Every time limit of these calls. An exchange that finds its adapter just
// starting may take industry 60 seconds for that, 5 to connect and 29 for the
// trade. 26 waits longer than all of it, or a sign-in that industry finished
// would be lost here.
const LINK: Endpoint = endpoint("25 people link", 10);
const EXCHANGE: Endpoint = endpoint("26 people exchange", 100);
const READS: Endpoint = endpoint("27 people reads", 10);
const SIGN_OUT: Endpoint = endpoint("28 people sign-out", 10);
const FRAME: Endpoint = endpoint("29 people frame", 10);

/// The largest body one of these calls sends.
const ASK_MAX: usize = 8 << 10;
/// The largest answer one of these calls reads.
const ANSWER_MAX: usize = 16 << 10;

/// Who signed in, as industry answers it.
#[derive(Clone, Debug)]
pub struct SignedIn {
    pub login: String,
    /// What the program names the person by in every later call.
    pub handle: PersonHandle,
}

/// Whether a person, or anybody at all, may read a factory's repository.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reads {
    Yes,
    No,
    /// It could not be found out, whatever the reason. The caller refuses.
    Unsure,
    /// The provider no longer takes the person's credential. The caller
    /// refuses, and ends every session of the login.
    SignedOut,
}

/// Why one of these calls gave nothing. Neither `Display` nor `Debug` shows
/// anything that was sent or answered but a status.
#[derive(Clone, Debug)]
pub enum PeopleError {
    /// Industry refused.
    Refused(Refusal),
    /// The provider no longer takes the person's credential
    /// ([`is_signed_out`](crate::is_signed_out)). Only a call that named a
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
    title: Option<String>,
}

impl Refusal {
    pub fn status(&self) -> StatusCode {
        self.status
    }

    /// The sentence for the person, as industry wrote it: the title of its
    /// problem. None when the refusal had none.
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
}

impl Inside {
    /// Endpoint 25, `POST people/link`: the provider's address that signs a
    /// person in who is on `site`, a whole origin, and sends them back there
    /// with `state`. The state is in the address.
    pub async fn sign_in_link(
        &self,
        site: &str,
        state: &Secret,
        call: &Call,
    ) -> Result<Secret, PeopleError> {
        let ask = LinkAsk {
            site: site.to_owned(),
            state: state.clone(),
        };
        let link: Link = self.post(&LINK, "link", None, &ask, call).await?;
        let url = link.url.expose();
        if !url.starts_with("https://") || !url.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(LINK.answered("the address is no https link"));
        }
        Ok(link.url)
    }

    /// Endpoint 26, `POST people/exchange`: the person, for the code the
    /// provider sent to `site`. Whatever goes wrong, the code is spent and the
    /// sign-in has failed.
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
        let who: Exchanged = self.post(&EXCHANGE, "exchange", None, &ask, call).await?;
        // The sign-in crate's own rule for a login.
        let odd = |c: char| c.is_whitespace() || c.is_control();
        if who.login.is_empty() || who.login.contains(odd) {
            return Err(EXCHANGE.answered("the login is none"));
        }
        if !is_random_id(&who.handle) {
            return Err(EXCHANGE.answered("the handle is none"));
        }
        Ok(SignedIn {
            login: who.login,
            handle: PersonHandle::new(who.handle.expose()),
        })
    }

    /// Endpoint 27, `GET people/reads/{f}`: whether the person of `call` may
    /// read the repository of `factory`. For nobody it asks whether the
    /// repository is open to all. Nothing is kept here.
    pub async fn reads(&self, factory: &str, call: &Call) -> Reads {
        if !is_name(factory) {
            return Reads::Unsure;
        }
        let path = format!("reads/{factory}");
        let who = call.person.as_ref();
        let answer = match self.send(&READS, Method::GET, &path, who, None, call).await {
            Ok((StatusCode::OK, body)) => READS.read::<ReadsAnswer>(&body),
            Ok(_) => return Reads::Unsure,
            Err(e) => Err(e),
        };
        match answer {
            Ok(ReadsAnswer { reads }) => match reads {
                ReadsWord::Yes => Reads::Yes,
                ReadsWord::No => Reads::No,
                ReadsWord::Unsure => Reads::Unsure,
            },
            Err(PeopleError::SignedOut { .. }) => Reads::SignedOut,
            Err(_) => Reads::Unsure,
        }
    }

    /// Endpoint 28, `DELETE people`: industry drops the handle of `call` and
    /// what it holds under it. A handle it no longer has is no error.
    pub async fn sign_out(&self, call: &Call) -> Result<(), PeopleError> {
        let who = Some(SIGN_OUT.person(call)?);
        match self
            .send(&SIGN_OUT, Method::DELETE, "", who, None, call)
            .await?
        {
            (StatusCode::NO_CONTENT, _) => Ok(()),
            _ => Err(SIGN_OUT.answered("the status is not 204")),
        }
    }

    /// Endpoint 29, `POST people/frame`: a one-use code for the person of
    /// `call`, for the annex at `origin`, bound to `challenge`.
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
        let answer: FrameCode = self.post(&FRAME, "frame", who, &ask, call).await?;
        if !is_random_id(&answer.code) {
            return Err(FRAME.answered("the code is none"));
        }
        Ok(answer.code)
    }

    /// One `POST` of JSON that a 200 of JSON answers.
    async fn post<T: DeserializeOwned>(
        &self,
        endpoint: &Endpoint,
        rest: &str,
        who: Option<&PersonHandle>,
        ask: &impl Serialize,
        call: &Call,
    ) -> Result<T, PeopleError> {
        let body = serde_json::to_vec(ask).map_err(|_| endpoint.unsent("the body is no JSON"))?;
        if body.len() > ASK_MAX {
            return Err(endpoint.unsent("the body is too long"));
        }
        let body = Some(Bytes::from(body));
        match self
            .send(endpoint, Method::POST, rest, who, body, call)
            .await?
        {
            (StatusCode::OK, answer) => endpoint.read(&answer),
            _ => Err(endpoint.answered("the status is not 200")),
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
        body: Option<Bytes>,
        call: &Call,
    ) -> Result<(StatusCode, Bytes), PeopleError> {
        let slash = if rest.is_empty() { "" } else { "/" };
        let mut request = Request::builder()
            .method(method)
            .uri(format!("http://ui.sock/v1/people{slash}{rest}"))
            .header(X_REQUEST_ID, call::request_id(call));
        if body.is_some() {
            request = request.header(CONTENT_TYPE, "application/json");
        }
        let mut request = request
            .body(Full::new(body.unwrap_or_default()))
            .map_err(|_| endpoint.unsent("the request id is none a header can carry"))?;
        let with = carried(endpoint.name, who.map(person))
            .map_err(|_| endpoint.unsent("the handle is none a header can carry"))?;
        request.headers_mut().extend(with);

        let answered = async {
            let answer = self.once.0.request(request).await.map_err(|e| {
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
        let content_type = head.headers.get(CONTENT_TYPE);
        match endpoint.refusal(head.status, content_type, &body, who.is_some()) {
            Some(refusal) => Err(refusal),
            None => Ok((head.status, body)),
        }
    }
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
    /// the person. Every other 5xx is industry not answering.
    fn refusal(
        &self,
        status: StatusCode,
        content_type: Option<&HeaderValue>,
        body: &[u8],
        named: bool,
    ) -> Option<PeopleError> {
        if !status.is_client_error() && !status.is_server_error() {
            return None;
        }
        if named && error::is_signed_out(status, content_type, body) {
            let endpoint = self.name;
            return Some(PeopleError::SignedOut { endpoint });
        }
        let title = error::problem_title(content_type, body);
        let speaks = status == StatusCode::SERVICE_UNAVAILABLE && title.is_some();
        if status.is_server_error() && !speaks {
            return Some(self.quiet("it answered with a server error"));
        }
        Some(PeopleError::Refused(Refusal {
            endpoint: self.name,
            status,
            title,
        }))
    }

    /// An answer as its type. serde would take an array of the fields for the
    /// object too.
    fn read<T: DeserializeOwned>(&self, body: &[u8]) -> Result<T, PeopleError> {
        Some(body)
            .filter(|b| b.trim_ascii_start().starts_with(b"{"))
            .and_then(|b| serde_json::from_slice(b).ok())
            .ok_or_else(|| self.answered("the answer does not read"))
    }
}

/// Whether `id` is one industry's random source writes: 32 bytes as
/// lower-case hex. A provider's token is none.
fn is_random_id(id: &Secret) -> bool {
    let id = id.expose();
    id.len() == 64 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}
