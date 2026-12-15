//! The forwarding door: one request, signed and sent to a plant, and the
//! plant's answer checked on its way back.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use axum::body::{Body, HttpBody};
use axum::http::header::{self, HeaderMap, HeaderValue};
use axum::http::request::Parts;
use axum::http::uri::PathAndQuery;
use axum::http::{Method, Request, Response};
use bytes::Bytes;
use http_body_util::{BodyExt, Full, LengthLimitError, Limited};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::Connect;
use hyper_util::rt::TokioExecutor;
use tehas_interface_routes::Part;
use tokio::time::{Instant, timeout, timeout_at};

use crate::headers::{self, Kind};
use crate::plants::origin;
use crate::stream::{Pace, Watch, relay};
use crate::{BadUrl, Plant, Refusal};

/// The time now, in seconds since 1970.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

/// What the door holds a request and a plant to. The default is the plan's
/// numbers, and industry's own where the plan has none.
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
        }
    }
}

/// What industry hands in for one site.
#[derive(Clone)]
pub struct Given {
    /// The site's own origin, as a browser writes it:
    /// `https://industry.example`. A request that changes something must
    /// name it, and a plant is told it.
    pub origin: String,
    /// The value of `x-industry-apis`: the APIs industry serves.
    pub apis: HeaderValue,
    /// The site's own headers, put on each answer of the door over the
    /// plant's and over the door's defaults.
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

/// The door of one site: its side that faces the plants.
pub(crate) struct Door<C> {
    client: Client<C, Full<Bytes>>,
    given: Given,
    proto: HeaderValue,
    host: HeaderValue,
}

/// One request that may pass.
pub(crate) struct Pass<'a> {
    pub part: &'a Part,
    pub plant: Plant,
    pub login: &'a str,
    /// Whether the route is registered as a stream.
    pub stream: bool,
}

impl<C: Connect + Clone + Send + Sync + 'static> Door<C> {
    pub(crate) fn new(connector: C, given: Given) -> Result<Door<C>, BadUrl> {
        let (scheme, authority) = origin(&given.origin)?;
        let client = Client::builder(TokioExecutor::new())
            .http1_max_buf_size(given.limits.head.max(8 << 10))
            .build(connector);
        let value = |text: &str| HeaderValue::from_str(text).map_err(|_| BadUrl);
        Ok(Door {
            client,
            proto: value(scheme.as_str())?,
            host: value(authority.as_str())?,
            given,
        })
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
        headers::crown(answer.headers_mut(), &self.given.headers);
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
        let target = target(pass.part, parts).ok_or(Refusal::Unplain)?;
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
        let mut signature = HeaderValue::from_str(&signature).ok()?;
        signature.set_sensitive(true);

        let mut out = headers::to_plant(&parts.headers)?;
        let annex = HeaderValue::from_str(pass.part.as_str()).ok()?;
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
        let answer = match timeout_at(by, self.client.request(request)).await {
            Ok(Ok(answer)) => answer,
            Ok(Err(_)) => return Err(Refusal::Broke),
            Err(_) => return Err(Refusal::Late),
        };
        let (plant, body) = answer.into_parts();
        if !headers::one_length(&plant.headers) {
            return Err(Refusal::Broke);
        }
        let status = plant.status;
        let unchanged = status == axum::http::StatusCode::NOT_MODIFIED;
        if status.is_informational() || (status.is_redirection() && !unchanged) {
            return Err(Refusal::NotData);
        }
        let kind = headers::kind(&plant.headers);
        let bodiless = head || unchanged;
        let body = match kind {
            Kind::Other => return Err(Refusal::NotData),
            Kind::Events if !pass.stream => return Err(Refusal::NotData),
            Kind::Events if !bodiless => {
                let pace = Pace {
                    idle: limits.idle,
                    check: limits.check,
                    event: limits.event,
                };
                relay(Body::new(body), watch, pace)
            }
            _ => {
                let max = limits.answer;
                if !bodiless && body.size_hint().lower() > max as u64 {
                    return Err(Refusal::Oversized);
                }
                let whole = match timeout_at(by, Limited::new(body, max).collect()).await {
                    Ok(Ok(whole)) => whole.to_bytes(),
                    Ok(Err(e)) if e.is::<LengthLimitError>() => return Err(Refusal::Oversized),
                    Ok(Err(_)) => return Err(Refusal::Broke),
                    Err(_) => return Err(Refusal::Late),
                };
                if kind == Kind::Unsaid && !whole.is_empty() {
                    return Err(Refusal::NotData);
                }
                Body::from(whole)
            }
        };
        let mut answer = Response::new(body);
        *answer.status_mut() = status;
        *answer.headers_mut() = headers::to_person(&plant.headers, &self.given.headers, bodiless);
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

fn declared(headers: &HeaderMap) -> Option<u64> {
    headers
        .get(header::CONTENT_LENGTH)?
        .to_str()
        .ok()?
        .parse()
        .ok()
}
