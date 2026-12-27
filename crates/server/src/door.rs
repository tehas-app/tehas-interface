//! The forwarding door: one request, signed and sent to a plant, and the
//! plant's answer checked on its way back.

use std::collections::BTreeMap;
use std::convert::Infallible;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use axum::body::{Body, HttpBody};
use axum::http::header::{self, HeaderMap, HeaderValue};
use axum::http::request::Parts;
use axum::http::uri::PathAndQuery;
use axum::http::{Method, Request, Response, StatusCode};
use bytes::Bytes;
use futures_util::stream;
use http_body_util::{BodyExt, Full, LengthLimitError, Limited};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::Connect;
use hyper_util::rt::{TokioExecutor, TokioTimer};
use tehas_interface_routes::{Part, Registration};
use tokio::time::{Instant, timeout, timeout_at};

use crate::headers::{self, declared};
use crate::plants::site_origin;
use crate::stream::{Pace, Watch, relay};
use crate::{BadOrigin, Plant, Refusal};

/// The most connections to one plant that wait for their next request.
const SPARE: usize = 8;

/// The longest time of [`Limits`] that is told from a longer one.
const YEAR: Duration = Duration::from_secs(365 * 24 * 60 * 60);

/// The statuses of a plant that pass: what an answer of data needs. Each
/// other answers 502. A browser gives some a meaning of their own, and takes
/// the body of a 205 for the next answer on the connection.
const STATUSES: [u16; 23] = [
    200, 201, 202, 204, 304, 400, 401, 403, 404, 405, 409, 410, 412, 413, 415, 422, 428, 429, 500,
    501, 502, 503, 504,
];

/// The time now, in seconds since 1970.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

/// What the door holds a request and a plant to. The default is the plan's
/// numbers, and industry's own where the plan has none. A time of more than a
/// year is taken as a year.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// The most of a request's body, in bytes.
    pub request: usize,
    /// How long a request's body may take to arrive.
    pub request_wait: Duration,
    /// How long a plant has for its whole answer, or for a stream's head.
    pub answer_wait: Duration,
    /// The most of an answer's head, in bytes; 8 KiB at least.
    pub head: usize,
    /// The most of an answer's body, in bytes, where it is not a stream.
    pub answer: usize,
    /// The most of a stream's unfinished event, in bytes.
    pub event: usize,
    /// How long a stream is quiet before the door sends a comment.
    pub idle: Duration,
    /// How often a stream asks whether its person may still read it.
    pub check: Duration,
    /// How long a connection to a plant waits for its next request.
    pub spare: Duration,
}

impl Limits {
    /// The same with no time too long to be added to the clock's.
    fn within_a_year(self) -> Limits {
        Limits {
            request_wait: self.request_wait.min(YEAR),
            answer_wait: self.answer_wait.min(YEAR),
            idle: self.idle.min(YEAR),
            check: self.check.min(YEAR),
            spare: self.spare.min(YEAR),
            ..self
        }
    }
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            request: 64 << 10,
            request_wait: Duration::from_secs(10),
            answer_wait: Duration::from_secs(10),
            head: 64 << 10,
            answer: 4 << 20,
            event: 1 << 20,
            idle: Duration::from_secs(15),
            check: Duration::from_secs(5),
            spare: Duration::from_secs(30),
        }
    }
}

/// What industry hands in for one site.
#[derive(Clone)]
pub struct Given {
    /// The site's own origin, letter for letter as a browser writes it:
    /// `https://industry.example`. A door's request that changes something
    /// must name it, and a plant is told it.
    pub origin: String,
    /// The value of `x-industry-apis`: the APIs industry serves.
    pub apis: HeaderValue,
    /// The site's own headers, put on each answer of the door over the
    /// plant's and over the door's defaults, but for `content-type` and
    /// `cache-control`, which the door always writes itself.
    pub headers: HeaderMap,
    pub clock: Clock,
    pub limits: Limits,
}

impl fmt::Debug for Given {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Given")
            .field("origin", &self.origin)
            .field("limits", &self.limits)
            .finish_non_exhaustive()
    }
}

type PlantClient<C> = Client<C, Full<Bytes>>;

/// The door of one site: its side that faces the plants.
pub(crate) struct Door<C> {
    connector: C,
    /// A client for each plant, so that no connection made for one carries a
    /// request for another, also where one proxy answers for both. The plant
    /// beside it is the one it was made for.
    clients: Mutex<BTreeMap<Part, (Plant, PlantClient<C>)>>,
    given: Given,
    proto: HeaderValue,
    host: HeaderValue,
}

/// One request that may pass.
pub(crate) struct Pass<'a> {
    pub route: &'a Registration,
    pub plant: &'a Plant,
    pub login: &'a str,
}

impl<C: Connect + Clone + Send + Sync + 'static> Door<C> {
    pub(crate) fn new(connector: C, mut given: Given) -> Result<Door<C>, BadOrigin> {
        given.limits = given.limits.within_a_year();
        let (scheme, authority) = site_origin(&given.origin)?;
        let value = |text: &str| HeaderValue::from_str(text).map_err(|_| BadOrigin);
        Ok(Door {
            connector,
            clients: Mutex::default(),
            proto: value(scheme.as_str())?,
            host: value(authority.as_str())?,
            given,
        })
    }

    /// The client of `plant`. One made for what `part` was before, at another
    /// address or with another key, is let go with its connections.
    fn client(&self, part: &Part, plant: &Plant) -> PlantClient<C> {
        let mut clients = self.clients.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((of, client)) = clients.get(part)
            && of == plant
        {
            return client.clone();
        }
        let limits = &self.given.limits;
        let client = Client::builder(TokioExecutor::new())
            .http1_max_buf_size(limits.head.max(8 << 10))
            .pool_timer(TokioTimer::new())
            .pool_idle_timeout(limits.spare)
            .pool_max_idle_per_host(SPARE)
            .build(self.connector.clone());
        clients.insert(part.clone(), (plant.clone(), client.clone()));
        client
    }

    /// Whether the request comes from this site's own pages. A browser names
    /// the origin on every request that may change something; one from
    /// another site of the same domain would bring the cookie too.
    pub(crate) fn came_from_here(&self, headers: &HeaderMap) -> bool {
        let mut all = headers.get_all(header::ORIGIN).iter();
        let (from, more) = (all.next(), all.next());
        from.is_some_and(|o| o.as_bytes() == self.given.origin.as_bytes()) && more.is_none()
    }

    /// `answer` with the site's own headers: for the door's own answers.
    pub(crate) fn own(&self, refusal: Refusal) -> Response<Body> {
        let mut answer = refusal.answer();
        let mut headers = headers::of_the_site(&self.given.headers);
        headers.extend(std::mem::take(answer.headers_mut()));
        *answer.headers_mut() = headers;
        answer
    }

    /// Sends the request of `parts` and `body` to the plant, and gives its
    /// answer. `watch` is asked while the answer is a stream.
    pub(crate) async fn forward<W: Watch>(
        &self,
        pass: Pass<'_>,
        parts: &Parts,
        body: Body,
        watch: W,
    ) -> Result<Response<Body>, Refusal> {
        let target = target(&pass.route.part, parts).ok_or(Refusal::Unplain)?;
        let body = self.read(&parts.headers, body).await?;
        let request = self.signed(&pass, parts, target, body);
        let request = request.ok_or(Refusal::Broke)?;
        self.ask(request, &pass, parts.method == Method::HEAD, watch)
            .await
    }

    /// The request's body, whole, so that one that is too big or breaks off
    /// never reaches the plant.
    async fn read(&self, headers: &HeaderMap, body: Body) -> Result<Bytes, Refusal> {
        let max = self.given.limits.request;
        if declared(headers).is_some_and(|n| n > max as u64) {
            return Err(Refusal::TooLarge);
        }
        let whole = Limited::new(body, max).collect();
        match timeout(self.given.limits.request_wait, whole).await {
            Ok(Ok(body)) => Ok(body.to_bytes()),
            Ok(Err(e)) if e.is::<LengthLimitError>() => Err(Refusal::TooLarge),
            Ok(Err(_)) | Err(_) => Err(Refusal::Unread),
        }
    }

    /// The plant's request. None when some part of it is no header or no
    /// address, which nothing of the browser's can cause.
    fn signed(
        &self,
        pass: &Pass<'_>,
        parts: &Parts,
        target: PathAndQuery,
        body: Bytes,
    ) -> Option<Request<Full<Bytes>>> {
        let plain = !pass.login.is_empty() && pass.login.bytes().all(|b| b.is_ascii_graphic());
        if !plain {
            return None;
        }
        let t = (self.given.clock)();
        let method = parts.method.as_str();
        let signature = pass.plant.key.sign(method, target.as_str(), t, pass.login);

        let mut out = headers::to_plant(&parts.headers)?;
        let annex = HeaderValue::from_str(pass.route.part.as_str()).ok()?;
        out.insert(headers::ANNEX, annex);
        let person = HeaderValue::from_str(pass.login).ok()?;
        out.insert(headers::PERSON, person);
        out.insert(headers::DOOR, signature);
        out.insert(headers::APIS, self.given.apis.clone());
        out.insert(headers::PROTO, self.proto.clone());
        out.insert(headers::HOST, self.host.clone());
        if let Some(host) = pass.plant.host() {
            out.insert(header::HOST, host.clone());
        }

        let mut request = Request::new(Full::new(body));
        *request.method_mut() = parts.method.clone();
        *request.uri_mut() = pass.plant.uri(target)?;
        *request.headers_mut() = out;
        Some(request)
    }

    async fn ask<W: Watch>(
        &self,
        request: Request<Full<Bytes>>,
        pass: &Pass<'_>,
        head: bool,
        watch: W,
    ) -> Result<Response<Body>, Refusal> {
        let limits = &self.given.limits;
        let by = Instant::now() + limits.answer_wait;
        let client = self.client(&pass.route.part, pass.plant);
        let answer = match timeout_at(by, client.request(request)).await {
            Ok(Ok(answer)) => answer,
            Ok(Err(_)) => return Err(Refusal::Broke),
            Err(_) => return Err(Refusal::Late),
        };
        let (plant, body) = answer.into_parts();
        if !headers::one_length(&plant.headers) {
            return Err(Refusal::Broke);
        }
        let status = plant.status;
        if !STATUSES.contains(&status.as_u16()) {
            return Err(Refusal::NotData);
        }
        let kind = headers::kind(&plant.headers)?;
        let events = kind == Some(headers::EVENTS);
        if events && !(pass.route.stream && status == StatusCode::OK) {
            return Err(Refusal::NotData);
        }
        let empty = [StatusCode::NO_CONTENT, StatusCode::NOT_MODIFIED].contains(&status);
        let body = if head || empty {
            // Whatever the plant sent is let go. This body does not say that
            // it is empty, or the server would write that as the length.
            Body::from_stream(stream::empty::<Result<Bytes, Infallible>>())
        } else if events {
            let pace = Pace {
                idle: limits.idle,
                check: limits.check,
                event: limits.event,
            };
            relay(Body::new(body), watch, pace)
        } else {
            let max = limits.answer;
            if body.size_hint().lower() > max as u64 {
                return Err(Refusal::Oversized);
            }
            let whole = match timeout_at(by, Limited::new(body, max).collect()).await {
                Ok(Ok(whole)) => whole.to_bytes(),
                Ok(Err(e)) if e.is::<LengthLimitError>() => return Err(Refusal::Oversized),
                Ok(Err(_)) => return Err(Refusal::Broke),
                Err(_) => return Err(Refusal::Late),
            };
            if kind.is_none() && !whole.is_empty() {
                return Err(Refusal::NotData);
            }
            Body::from(whole)
        };
        let mut answer = Response::new(body);
        *answer.status_mut() = status;
        *answer.headers_mut() =
            headers::to_person(&plant.headers, &self.given.headers, kind, head && !empty);
        Ok(answer)
    }
}

/// The path and query the plant is asked: the request's, without the door's
/// own part of the path. The path is plain and fits a route of the part, so
/// what is left is inside the prefix the plant registered.
fn target(part: &Part, parts: &Parts) -> Option<PathAndQuery> {
    let door = parts.uri.path().strip_prefix("/annex/")?;
    let path = door.strip_prefix(part.as_str())?;
    let query = parts.uri.query();
    if !path.starts_with('/') || !query.is_none_or(|q| q.bytes().all(|b| b.is_ascii_graphic())) {
        return None;
    }
    match query {
        Some(query) => format!("{path}?{query}").parse().ok(),
        None => path.parse().ok(),
    }
}
