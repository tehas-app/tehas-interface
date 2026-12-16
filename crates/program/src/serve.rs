//! The people's listener: what the program answers of its own, and where
//! the rest goes. N1 is the shape of it: `/health` the program answers
//! itself while `hello` answers (the design's 2.5), the `Host` of every
//! other request picks its site (the design's 1), and the site answers
//! 501 until its pages land with N3 and N5. An unknown `Host` is nobody's
//! site: 404.
//!
//! The answers are RFC 9457 problems, the one shape industry uses
//! (the design's 2.6); `/health` is not a problem, it is the word `ok`.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::http::header::{CONTENT_TYPE, HOST};
use axum::response::{IntoResponse, Response};
use axum::routing::get;

use tehas_interface_model::hello::Hello;

use crate::sites::{self, Origin};

/// What the listener knows while it runs: the origins from `hello`, and
/// whether `hello` has answered. `/health` is the word `ok` only while
/// `hello` answers (the design's 2.5): it says the program reached
/// industry once and nothing since has said it cannot.
pub struct State {
    origins: Vec<Origin>,
    /// Set when `hello` answered at the start, and every time the internal
    /// API is reached after it (N2a brings the calls that say so).
    hello_answered: AtomicBool,
}

impl State {
    /// The state a start of `hello` gives: the origins it named, and
    /// `/health` answering, since it just did.
    pub fn started(hello: &Hello) -> Arc<State> {
        Arc::new(State {
            origins: sites::from_hello(hello),
            hello_answered: AtomicBool::new(true),
        })
    }

    /// The state before `hello` answers, or after the internal API fell
    /// quiet: `/health` then gives the 503 line. `run` only ever builds
    /// [`State::started`] — the listener exists after a `hello` — but
    /// the calls N2a brings are what set and clear this flag, and the
    /// tests of the 503 line build this shape directly.
    pub fn waiting(hello: &Hello) -> Arc<State> {
        Arc::new(State {
            origins: sites::from_hello(hello),
            hello_answered: AtomicBool::new(false),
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

/// One request of a people's site. Its `Host` names the site, or nobody's.
async fn answer(state: &State, request: Request) -> Response {
    let host = request
        .headers()
        .get(HOST)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    match sites::pick(&state.origins, host) {
        // The site is known and answers nothing yet: its pages land with
        // N3 and N5 behind ui-program. A known site that is asked before
        // its pages land is not a wrong address, so it is 501 and not 404.
        Some(_site) => problem(
            StatusCode::NOT_IMPLEMENTED,
            "not-implemented",
            "the site's pages are not served yet",
        ),
        // No origin of the listener is this Host: not a site, no person's
        // page, nothing behind it (the design's 1).
        None => problem(
            StatusCode::NOT_FOUND,
            "no-site",
            "no site of this listener answers that Host",
        ),
    }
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
