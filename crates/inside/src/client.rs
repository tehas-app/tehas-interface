//! The client: one call, one answer of `crates/model` (the design's 2.2
//! "Everything else is a type of `crates/model`"). Both sides compile the
//! same crate at the same tag, so there is no schema file and nothing to
//! drift beside the types themselves — the drift risk is the fake's, and
//! the design's N9 holds it to the real server's recordings.
//!
//! Endpoints 9 to 29 and 31 come with N2b: the person, the window, the
//! streamed bodies and the second of the two replayed streams. What is
//! here is the family the reads of RipHub leave alone (ticket #105): the
//! start, the public documents, the reads the pages are drawn from, the
//! annexes, and the byte-for-byte public family.

use std::path::{Path, PathBuf};

use bytes::Bytes;
use http_body_util::{BodyExt, Empty};
use hyper::header::{ACCEPT, CONTENT_TYPE};
use hyper_util::client::legacy::Client;
use hyper_util::rt::TokioExecutor;
use tehas_interface_model::Known;
use tehas_interface_model::LineRows;
use tehas_interface_model::achievements;
use tehas_interface_model::activity;
use tehas_interface_model::annexes;
use tehas_interface_model::hello::Hello;
use tehas_interface_model::status;
use tehas_interface_model::usage;

use crate::CallBody;
use crate::call::{self, Call};
use crate::connect::UiConnector;
use crate::error::{self, Error};
use crate::live::Live;
use crate::public::{PublicBody, PublicRequest, PublicResponse};

/// `x-request-id`, "made when absent" (the design's 2.3).
const X_REQUEST_ID: hyper::header::HeaderName =
    hyper::header::HeaderName::from_static("x-request-id");
/// `last-event-id`, passed on so industry replays from it (the design's 2.2).
const LAST_EVENT_ID: hyper::header::HeaderName =
    hyper::header::HeaderName::from_static("last-event-id");

/// The client of the internal API, over one `ui.sock`. Cheap to clone? It
/// is not built to be: one per program, its hyper pool inside, holding the
/// pool's share of sockets to the one socket.
pub struct Inside {
    path: PathBuf,
    client: Client<UiConnector, CallBody>,
}

impl Inside {
    /// A client over `ui.sock` at `path`. The production path is compiled
    /// in by the program (`crates/program`'s `UI_SOCK`); the tests name
    /// the fake's. No setting names it (the design's 2.1).
    pub fn new(ui_sock: impl AsRef<Path>) -> Inside {
        let path = ui_sock.as_ref().to_path_buf();
        Inside {
            client: Client::builder(TokioExecutor::new()).build(UiConnector::new(&path)),
            path,
        }
    }

    /// The path this client calls, for the words of an error.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Endpoint 1, `GET hello`: the versions, the origins, the factories,
    /// the limits (the design's 2.4). The start of the program checks the
    /// versions itself (N1); this call is the API's own, and it checks
    /// nothing of what it reads.
    pub async fn hello(&self, call: &Call) -> Result<Hello, Error> {
        read("1 hello", self.ask("1 hello", "/v1/hello", call).await?)
    }

    /// Endpoint 2, `GET status`: industry's public status document as it
    /// is (the design's 2.2), the `"api": 2` reader of `crates/model`.
    pub async fn status(&self, call: &Call) -> Result<status::View, Error> {
        read("2 status", self.ask("2 status", "/v1/status", call).await?)
    }

    /// Endpoint 3, `GET usage`: the gateway's `usage --json` as it is,
    /// read into the model, which is also where an answer whose times do
    /// not read is refused.
    pub async fn usage(&self, call: &Call) -> Result<usage::Usage, Error> {
        read("3 usage", self.ask("3 usage", "/v1/usage", call).await?)
    }

    /// Endpoint 4, `GET live` (the stream, `?factory=`): the lines of the
    /// gate's `live --json`, one event each, event by event (the design's
    /// 2.2). A browser's `last-event-id` is passed on, so industry replays
    /// from it. The waiting on a stream belongs to the caller: the page's
    /// comment and the door's 15 s rule come with N3a, and the same holds
    /// what hangs here.
    pub async fn live(
        &self,
        factory: Option<&str>,
        last_event_id: Option<&str>,
        call: &Call,
    ) -> Result<Live, Error> {
        const ENDPOINT: &str = "4 live";
        let mut uri = String::from("http://ui.sock/v1/live");
        if let Some(factory) = factory {
            if !is_name(factory) {
                return Err(Error::Answer {
                    endpoint: ENDPOINT,
                    why: format!("the factory {factory:?} is no name a query can carry"),
                });
            }
            uri.push_str(&format!("?factory={factory}"));
        }
        let uri = uri.parse::<hyper::Uri>().map_err(|e| Error::Answer {
            endpoint: ENDPOINT,
            why: e.to_string(),
        })?;
        let mut request = hyper::Request::get(uri)
            .header(ACCEPT, "text/event-stream")
            .header(X_REQUEST_ID, call::request_id(call));
        if let Some(id) = last_event_id {
            request = request.header(LAST_EVENT_ID, id);
        }
        let request = request.body(empty()).map_err(|e| Error::Answer {
            endpoint: ENDPOINT,
            why: e.to_string(),
        })?;
        let answer = self
            .client
            .request(request)
            .await
            .map_err(|e| self.quiet(e))?;
        let status = answer.status();
        if status.is_server_error() {
            return Err(Error::Quiet(format!("industry answered {status}")));
        }
        if !status.is_success() {
            let body = collect(ENDPOINT, answer.into_body()).await?;
            return Err(error::from_answer(status, &body));
        }
        if !answer
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.starts_with("text/event-stream"))
        {
            // A 200 that is not a stream is industry answering an
            // endpoint with the wrong thing: a bug to name, not quiet.
            return Err(Error::Answer {
                endpoint: ENDPOINT,
                why: "the live answer is not a text/event-stream".to_owned(),
            });
        }
        Ok(Live::new(answer.into_body()))
    }

    /// Endpoint 5, `GET known`: the factories, the repositories, the pools
    /// — every page's bar and the ticket setups.
    pub async fn known(&self, call: &Call) -> Result<Known, Error> {
        read("5 known", self.ask("5 known", "/v1/known", call).await?)
    }

    /// Endpoint 6, `GET activity`: millwright's actions for the landing,
    /// newest first as industry worked them out. The keeping of the last
    /// good read is the page's, not this call's: what industry answers is
    /// the actions.
    pub async fn activity(&self, call: &Call) -> Result<Vec<activity::Act>, Error> {
        read(
            "6 activity",
            self.ask("6 activity", "/v1/activity", call).await?,
        )
    }

    /// Endpoint 7, `GET achievements`: the cards and the heads, in the
    /// order the panel draws them.
    pub async fn achievements(&self, call: &Call) -> Result<achievements::Cards, Error> {
        read(
            "7 achievements",
            self.ask("7 achievements", "/v1/achievements", call).await?,
        )
    }

    /// Endpoint 8, `GET line`: the landing's line panel, computed by
    /// industry from the status's records.
    pub async fn line(&self, call: &Call) -> Result<LineRows, Error> {
        read("8 line", self.ask("8 line", "/v1/line", call).await?)
    }

    /// Endpoint 30, `GET annexes`: names, origins, served, pins — the
    /// words of the design's 2.4, and the asks of the views' seams (the
    /// `Registry` and the `Vouched`).
    pub async fn annexes(&self, call: &Call) -> Result<annexes::Annexes, Error> {
        read(
            "30 annexes",
            self.ask("30 annexes", "/v1/annexes", call).await?,
        )
    }

    /// Endpoint 32, `ANY public/...`: industry's public routes, byte for
    /// byte (the design's 2.5). The method, the `Host`, the path, the
    /// headers and the body go as they came, of which only
    /// `x-industry-person` and `x-industry-viewer` are stripped — the
    /// other `x-industry-*` headers belong to the callers (the design's
    /// 2.3) — and the `x-request-id` is made when absent. The answer comes
    /// back as it stands: 4xx pass to the page as they do everywhere; a
    /// 5xx or no socket is the one quiet answer (the design's 2.6).
    pub async fn public(&self, request: PublicRequest) -> Result<PublicResponse, Error> {
        const ENDPOINT: &str = "32 public";
        if request.host.is_empty()
            || request.host.contains(['/', ' ', '@'])
            || !request.path.starts_with('/')
            || request.path.chars().any(|c| c <= ' ' || c == '\u{7f}')
        {
            return Err(Error::Answer {
                endpoint: ENDPOINT,
                why: format!(
                    "the public call names {} over {}",
                    request.host, request.path
                ),
            });
        }
        let uri = format!("http://{}/v1/public{}", request.host, request.path);
        let mut builder = hyper::Request::builder().method(request.method).uri(uri);
        let mut has_request_id = false;
        for (name, value) in &request.headers {
            // The two the program owns never pass (the design's 2.3),
            // and neither do the framing headers: the body that leaves
            // is framed by this transport from what it actually carries,
            // and the `Host` rides as the authority of the URI just
            // built — a brought one could only conflict with both.
            if PublicRequest::is_stripped(name) || PublicRequest::is_framing(name) {
                continue;
            }
            if name.eq_ignore_ascii_case("x-request-id") {
                has_request_id = true;
            }
            let name =
                hyper::header::HeaderName::try_from(name.clone()).map_err(|e| Error::Answer {
                    endpoint: ENDPOINT,
                    why: format!("a header of the request reads as nothing: {e}"),
                })?;
            // The value is bytes, not text: what is no header value at
            // all is no call, and a value that is no UTF-8 is still a
            // value (the design's 2.5).
            let value =
                hyper::header::HeaderValue::from_bytes(value).map_err(|e| Error::Answer {
                    endpoint: ENDPOINT,
                    why: format!("a header of the request reads as nothing: {e}"),
                })?;
            builder = builder.header(name, value);
        }
        if !has_request_id {
            builder = builder.header(X_REQUEST_ID, call::request_id(&Call::none()));
        }
        let request = builder.body(request.body).map_err(|e| Error::Answer {
            endpoint: ENDPOINT,
            why: e.to_string(),
        })?;
        let answer = self
            .client
            .request(request)
            .await
            .map_err(|e| self.quiet(e))?;
        let status = answer.status();
        if status.is_server_error() {
            return Err(Error::Quiet(format!("industry answered {status}")));
        }
        // The headers as industry wrote them, bytes kept: a value that
        // is no UTF-8 still reaches the page (the design's 2.5).
        let mut headers = Vec::new();
        for (name, value) in answer.headers() {
            headers.push((name.as_str().to_owned(), value.clone()));
        }
        Ok(PublicResponse {
            status,
            headers,
            body: PublicBody::new(answer.into_body()),
        })
    }

    /// One typed `GET`, and the silence it cannot answer with: no socket,
    /// or no answer, is quiet, and nothing on these endpoints is a person's
    /// doing (the design's 2.6).
    async fn ask(&self, endpoint: &'static str, path: &str, call: &Call) -> Result<Bytes, Error> {
        let uri = format!("http://ui.sock{path}")
            .parse::<hyper::Uri>()
            .map_err(|e| Error::Answer {
                endpoint,
                why: e.to_string(),
            })?;
        let request = hyper::Request::get(uri)
            .header(X_REQUEST_ID, call::request_id(call))
            .body(empty())
            .map_err(|e| Error::Answer {
                endpoint,
                why: e.to_string(),
            })?;
        let answer = self
            .client
            .request(request)
            .await
            .map_err(|e| self.quiet(e))?;
        let status = answer.status();
        if status.is_server_error() {
            return Err(Error::Quiet(format!("industry answered {status}")));
        }
        let body = collect(endpoint, answer.into_body()).await?;
        if status.is_success() {
            return Ok(body);
        }
        Err(error::from_answer(status, &body))
    }

    /// The quiet of a call that reached no answer: the socket that took no
    /// connection, and the answer that died on its way, both say industry
    /// is not answering, which is the line of the plain page (the design's
    /// 2.6). The tried path rides along in the words.
    fn quiet<B: std::fmt::Display>(&self, e: B) -> Error {
        Error::Quiet(format!("{}: {e}", self.path.display()))
    }
}

/// The body of a typed call: no bytes. `Empty`'s error is the uninhabited
/// one; the box wants the house's, and mapping from nothing is the one
/// mapping that never runs.
pub(crate) fn empty() -> CallBody {
    CallBody::new(Empty::<Bytes>::new().map_err(|never| match never {}))
}

/// The whole of an answer's body. Typed calls answer documents; the
/// streams and the public family read theirs chunk by chunk (the design's
/// 2.2 — bodies are streamed where they must be).
async fn collect(endpoint: &'static str, body: hyper::body::Incoming) -> Result<Bytes, Error> {
    body.collect().await.map(|b| b.to_bytes()).map_err(|e| {
        Error::Quiet(format!(
            "industry answered {endpoint} and then stopped: {e}"
        ))
    })
}

/// An answer as its model, or the named bug of an answer that is not one.
fn read<T: serde::de::DeserializeOwned>(endpoint: &'static str, body: Bytes) -> Result<T, Error> {
    serde_json::from_slice(&body).map_err(|e| Error::Answer {
        endpoint,
        why: format!("the answer does not read: {e}"),
    })
}

/// A name a query can carry: the shape of a factory's name, so a caller
/// cannot push a second query field or a path through one.
fn is_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 63
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !s.starts_with('-')
        && !s.ends_with('-')
}
