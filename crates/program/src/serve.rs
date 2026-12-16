//! The people's listener: what the program answers of its own, and where
//! the rest goes. N1 is the shape of it: `/health` the program answers
//! itself while `hello` answers (the design's 2.5), the `Host` of every
//! other request picks its site (the design's 1), and the site answers
//! 501 until its pages land with N3 and N5. A file the site serves
//! answers already, from U1a's arms in the server crate (N4, #53); the
//! public routes industry keeps on the people's sites are carried to
//! endpoint 32 and back as they stand (N8, the design's 2.5). An
//! unknown `Host` is nobody's site: 404.
//!
//! The answers are RFC 9457 problems, the one shape industry uses
//! (the design's 2.6); `/health` is not a problem, it is the word `ok`.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use axum::Router;
use axum::body::Body;
use axum::extract::Request;
use axum::http::Method;
use axum::http::StatusCode;
use axum::http::header::{CONTENT_TYPE, HOST, HeaderName};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use http_body_util::BodyExt;

use tehas_interface_inside::{BoxError, CallBody, Inside, PublicRequest, PublicResponse};
use tehas_interface_model::hello::Hello;
use tehas_interface_pages::pages;
use tehas_interface_server::{h_asset, h_ticket_asset};

use crate::sites::{self, Origin, Site};

/// What the listener knows while it runs: the origins from `hello`, and
/// whether `hello` has answered. `/health` is the word `ok` only while
/// `hello` answers (the design's 2.5): it says the program reached
/// industry once and nothing since has said it cannot.
pub struct State {
    origins: Vec<Origin>,
    /// Set when `hello` answered at the start, and every time the internal
    /// API is reached after it (N2a brings the calls that say so).
    hello_answered: AtomicBool,
    /// The door to the internal API: the public routes industry keeps on
    /// the people's sites are carried through it to endpoint 32 (N8, the
    /// design's 2.5). The path is the compiled one, or the fake's in the
    /// tests; the client dials it when a public call comes, and nothing
    /// else.
    inside: Arc<Inside>,
}

impl State {
    /// The state a start of `hello` gives: the origins it named, the
    /// socket of the calls, and `/health` answering, since it just did.
    pub fn started(hello: &Hello, ui_sock: &Path) -> Arc<State> {
        Arc::new(State {
            origins: sites::from_hello(hello),
            hello_answered: AtomicBool::new(true),
            inside: Arc::new(Inside::new(ui_sock)),
        })
    }

    /// The state before `hello` answers, or after the internal API fell
    /// quiet: `/health` then gives the 503 line. `run` only ever builds
    /// [`State::started`] — the listener exists after a `hello` — but
    /// the calls N2a brings are what set and clear this flag, and the
    /// tests of the 503 line build this shape directly.
    pub fn waiting(hello: &Hello, ui_sock: &Path) -> Arc<State> {
        Arc::new(State {
            origins: sites::from_hello(hello),
            hello_answered: AtomicBool::new(false),
            inside: Arc::new(Inside::new(ui_sock)),
        })
    }

    /// Whether `/health` answers `ok`: has `hello` answered.
    fn healthy(&self) -> bool {
        self.hello_answered.load(Ordering::Relaxed)
    }
}

/// The listener's router: `/health` of the program's own, and every other
/// path judged by its `Host`.
pub fn router(state: Arc<State>) -> Router {
    let health_state = Arc::clone(&state);
    let fallback_state = Arc::clone(&state);
    Router::new()
        .route(
            "/health",
            get(move || {
                let state = Arc::clone(&health_state);
                async move {
                    if state.healthy() {
                        (
                            StatusCode::OK,
                            [(CONTENT_TYPE, "text/plain; charset=utf-8")],
                            "ok",
                        )
                            .into_response()
                    } else {
                        // The line people get while industry is not
                        // answering (the design's 2.6, rule 4: sign-in is
                        // never blocked by it).
                        problem(
                            StatusCode::SERVICE_UNAVAILABLE,
                            "not-answering",
                            "industry is not answering",
                        )
                    }
                }
            }),
        )
        .fallback(move |request: Request| {
            let state = Arc::clone(&fallback_state);
            async move { answer(&state, request).await }
        })
}

/// One request of a people's site. Its `Host` names the site, or nobody's;
/// a public route of industry is carried to endpoint 32; a file the site
/// serves answers from U1a's arms; and the rest of the site's paths wait
/// for its pages.
async fn answer(state: &State, request: Request) -> Response {
    let host = request
        .headers()
        .get(HOST)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_owned();
    match sites::pick(&state.origins, &host) {
        Some(site) => {
            // Industry keeps its public routes on the people's sites, and
            // the program owns the listener: the senders' messages, what
            // is under `/host/` and what is under `/annex/obeya/` go to
            // endpoint 32 as they stand (the design's 2.5).
            if public_route(&request) {
                return through(state, &host, request).await;
            }
            match held_file(site, &request) {
                // The files the pages load, from U1a's arms in the server
                // crate (#53): the chat and the landing answer any file their
                // pages load, a host site the files of the ticket page alone
                // (the design's 1).
                Some(Hand::Pages) => h_asset(request).await,
                Some(Hand::Ticket) => h_ticket_asset(request).await,
                // The site is known and answers nothing else yet: its pages
                // land with N3 and N5 behind ui-program. A known site that is
                // asked before its pages land is not a wrong address, so it
                // is 501 and not 404.
                None => problem(
                    StatusCode::NOT_IMPLEMENTED,
                    "not-implemented",
                    "the site's pages are not served yet",
                ),
            }
        }
        // No origin of the listener is this Host: not a site, no person's
        // page, nothing behind it (the design's 1). A file's path under a
        // stranger's `Host` is no file either: the `Host` is judged first.
        None => problem(
            StatusCode::NOT_FOUND,
            "no-site",
            "no site of this listener answers that Host",
        ),
    }
}

/// Which of U1a's two arms answers this request: `Some` when it is a
/// `GET` of a path the site's own file table holds. A `POST` of a file's
/// path is no file — the server's table registers `GET` alone — so it
/// waits for the site's pages like any other path of it; and a path the
/// site's table does not hold is no file of this site, whatever another
/// site serves under it.
fn held_file(site: &Site, request: &Request) -> Option<Hand> {
    if request.method() != Method::GET {
        return None;
    }
    let path = request.uri().path();
    match site {
        Site::Landing | Site::Chat => pages::asset(path).map(|_| Hand::Pages),
        Site::Host { .. } => pages::ticket_asset(path).map(|_| Hand::Ticket),
        // An annex view's files are the views' own: they land with N5.
        Site::AnnexView { .. } => None,
    }
}

/// The file arm of a site, picked by what the site is (the design's 1:
/// each site is one origin, and serves its own files).
enum Hand {
    /// Any file the pages load: the chat and the landing alike.
    Pages,
    /// The files of the ticket page alone: a host site.
    Ticket,
}

/// Whether this request asks one of the public routes industry keeps on
/// the people's sites: the senders' two routes — `POST` to
/// `/api/<factory>/messages` and the `GET` of a sender's own answer at
/// `/api/<factory>/messages/<id>` — and everything under `/host/` or
/// under `/annex/obeya/` (the design's 2.5, industry's
/// `docs/contract.md`). The prefixes alone carry no route: what is under
/// them is passed, and what is not stands with the site's pages.
fn public_route(request: &Request) -> bool {
    let path = request.uri().path();
    if path
        .strip_prefix("/host/")
        .is_some_and(|rest| !rest.is_empty())
        || path
            .strip_prefix("/annex/obeya/")
            .is_some_and(|rest| !rest.is_empty())
    {
        return true;
    }
    let parts: Vec<&str> = path
        .strip_prefix('/')
        .unwrap_or_default()
        .split('/')
        .collect();
    match (request.method(), parts.as_slice()) {
        (&Method::POST, ["api", factory, "messages"]) => !factory.is_empty(),
        (&Method::GET, ["api", factory, "messages", id]) => !factory.is_empty() && !id.is_empty(),
        _ => false,
    }
}

/// One public request, to endpoint 32 and back: the `Host`, the method,
/// the path with its query, the headers and the body go as they came, and
/// of the headers only the two the program owns are stripped — that is
/// the client's rule, with the framing ones (the design's 2.3). The
/// headers travel as their bytes: a header value is bytes on the wire,
/// the senders are webs third to this programme whose words it does not
/// read, and a value that is no UTF-8 goes on whole — like the answer's
/// unreadable values do on the way back (the design's 2.5). An industry
/// that cannot answer — no socket, silence, a 5xx — is the one quiet
/// line (the design's 2.6). The client answers two of the three itself,
/// the 5xx and the dead socket; it holds no clock, so a silent industry
/// hangs this call until the door's 15 s rule holds it with N3a — the
/// waiting is the door's to bring, and the tests beside endpoint 32 pin
/// the two the client answers.
async fn through(state: &State, host: &str, request: Request) -> Response {
    let (parts, body) = request.into_parts();
    let path = match parts.uri.query() {
        Some(query) => format!("{}?{}", parts.uri.path(), query),
        None => parts.uri.path().to_owned(),
    };
    let mut headers = Vec::new();
    for (name, value) in &parts.headers {
        headers.push((name.as_str().to_owned(), value.as_bytes().to_vec()));
    }
    let call = PublicRequest {
        method: parts.method,
        host: host.to_owned(),
        path,
        headers,
        body: CallBody::new(body.map_err(box_it as fn(axum::Error) -> BoxError)),
    };
    match state.inside.public(call).await {
        Ok(answer) => carried(answer),
        // The quiet, whatever its shape. The words this program passes
        // here are the ones hyper already accepted, so a refusal to
        // assemble is made impossible by the accepted forms; what is
        // left besides industry's silence is a caller whose body broke
        // off mid-upload — and its socket is gone with it, so the line
        // is read by nobody but the record. The attribution of the
        // quiet gets its own words with N3's error line (pile).
        Err(_) => quiet_line(),
    }
}

/// The body's error, boxed for the client's transport.
fn box_it(e: axum::Error) -> BoxError {
    Box::new(e)
}

/// The answer of endpoint 32, carried back to the person as it stands:
/// the status industry answered, the headers as industry wrote them, and
/// the body handed on chunk by chunk (the design's 2.5). A header name
/// that cannot be a name is no answer at all: the quiet then, like every
/// word that cannot be spoken.
fn carried(answer: PublicResponse) -> Response {
    let mut builder = Response::builder().status(answer.status);
    for (name, value) in answer.headers {
        let Ok(name) = HeaderName::from_bytes(name.as_bytes()) else {
            return quiet_line();
        };
        builder = builder.header(name, value);
    }
    // The body of the answer is a body of the transport (the inside
    // crate forwards its frames as they are polled): the pass-through
    // buffers nothing on the people's side and holds no future of the
    // call across its polls (the design's 2.2) — a sender's whole
    // attachment may ride it while the program keeps no line of it.
    builder
        .body(Body::new(answer.body))
        .unwrap_or_else(|_| quiet_line())
}

/// The 503 line of a quiet industry: the page is drawn plain, and
/// sign-in is never blocked by it (the design's 2.6, rule 4).
fn quiet_line() -> Response {
    problem(
        StatusCode::SERVICE_UNAVAILABLE,
        "not-answering",
        "industry is not answering",
    )
}

/// One RFC 9457 problem, the shape of every error the program gives
/// (the design's 2.6).
fn problem(status: StatusCode, kind: &str, title: &str) -> Response {
    let body = serde_json::json!({
        "type": format!("https://interface.tehas/problems/{kind}"),
        "title": title,
        "status": status.as_u16(),
    });
    (
        status,
        [(CONTENT_TYPE, "application/problem+json")],
        body.to_string(),
    )
        .into_response()
}
