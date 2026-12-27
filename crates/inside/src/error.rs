//! The answers a call can end in, as the design's 2.6 splits them: the
//! problem shapes pass to the page, `signed-out` ends the sessions, and
//! everything that says industry is not there is quiet, which draws the
//! page plain and never blocks sign-in (UI layer rule 4).

use std::fmt;

use bytes::Bytes;
use hyper::StatusCode;
use hyper::header::HeaderValue;

/// Why a call did not answer with its model. More may come, so who tells them
/// apart has words for one it does not know.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// Industry is not there to answer: `ui.sock` took no connection, or
    /// the call died before an answer, or industry answered 5xx — 503
    /// among them (the design's 2.6). The page is then drawn plain, with
    /// this line, and sign-in is never blocked by it (UI layer rule 4).
    /// The reads whose answers go through as industry wrote them (9 to 17, and 34)
    /// tell some apart, since a page's script reads them: a 503 that says why
    /// in JSON, and any other 5xx that is a problem with a title, is a
    /// [`Problem`](Error::Problem).
    Quiet(String),
    /// A 401 of the type `signed-out`: the provider no longer takes the
    /// person's credential. The program ends the person's sessions up to
    /// that sign-in on every site, or those of that one alone when its end was
    /// near, and industry drops the handle (the design's 2.6).
    SignedOut {
        /// The refusal as industry wrote it.
        body: Bytes,
    },
    /// An answer to pass to the page as it came: 403, 404, 409, 423 (the
    /// control lock) and 429 above all (the design's 2.6). The fields are
    /// the problem's, as read when they read; `kind` is the last word of
    /// its type, the one that names the shape, as `not-answering` is.
    Problem {
        status: StatusCode,
        kind: Option<String>,
        title: Option<String>,
        detail: Option<String>,
        /// The refusal as industry wrote it, for a caller that passes it on.
        body: Bytes,
    },
    /// The connection of a passed-on call broke before an answer came. What was
    /// sent may have been done.
    Broken(String),
    /// Industry answered, but not with what the endpoint answers: a body
    /// that does not read as the model, or a stream that is not a stream.
    /// This is not industry quiet — it is industry answering wrong, which
    /// is a bug in one of the two sides and says so (the design's 2.6:
    /// both sides come of one install, so one of them is that bug).
    Answer {
        /// The endpoint that answered so, by its number and name.
        endpoint: &'static str,
        why: String,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            // The line the plain page says beside its empty panels; the
            // tests hold the reason of each quiet answer apart.
            Error::Quiet(why) => write!(f, "industry is not answering: {why}"),
            Error::Broken(why) => write!(f, "industry did not answer: {why}"),
            Error::SignedOut { .. } => write!(f, "the provider no longer takes this credential"),
            Error::Problem {
                status,
                kind,
                title,
                detail,
                body: _,
            } => {
                write!(f, "industry answered {status}")?;
                if let Some(kind) = kind {
                    write!(f, " ({kind})")?;
                }
                if let Some(title) = title {
                    write!(f, ": {title}")?;
                }
                if let Some(detail) = detail {
                    write!(f, " — {detail}")?;
                }
                Ok(())
            }
            Error::Answer { endpoint, why } => write!(f, "{endpoint}: {why}"),
        }
    }
}

impl std::error::Error for Error {}

/// The kind a problem's type names: what follows its last `/` or `:`, as in
/// `urn:tehas:industry:signed-out`, industry's spelling.
fn kind_of(problem_type: &str) -> &str {
    problem_type
        .rsplit(['/', ':'])
        .next()
        .unwrap_or(problem_type)
}

/// Whether an answer says that the provider no longer takes the person's
/// credential, and so ends the sessions of that login: a 401 that is a JSON
/// problem of the kind `signed-out` (the design's 2.6). The one rule for it.
pub(crate) fn is_signed_out(
    status: StatusCode,
    content_type: Option<&HeaderValue>,
    body: &[u8],
) -> bool {
    status == StatusCode::UNAUTHORIZED && is_problem_of("signed-out", content_type, body)
}

/// Whether an answer is a JSON problem whose type names `kind`.
pub(crate) fn is_problem_of(kind: &str, content_type: Option<&HeaderValue>, body: &[u8]) -> bool {
    problem_kind(content_type, body).is_some_and(|k| k == kind)
}

/// The kind that the type of a JSON problem names.
pub(crate) fn problem_kind(content_type: Option<&HeaderValue>, body: &[u8]) -> Option<String> {
    let problem: serde_json::Value = is_problem(content_type)
        .then(|| serde_json::from_slice(body).ok())
        .flatten()?;
    Some(kind_of(problem.get("type")?.as_str()?).to_owned())
}

/// Whether an answer is a JSON problem, by its content type.
fn is_problem(content_type: Option<&HeaderValue>) -> bool {
    is_type(content_type, "application/problem+json")
}

/// Whether a content type is `kind`, whatever its parameters.
pub(crate) fn is_type(content_type: Option<&HeaderValue>, kind: &str) -> bool {
    content_type
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .is_some_and(|v| v.trim().eq_ignore_ascii_case(kind))
}

/// The title of an answer that is a JSON problem, as it was written.
pub(crate) fn problem_title(content_type: Option<&HeaderValue>, body: &[u8]) -> Option<String> {
    let problem: serde_json::Value = is_problem(content_type)
        .then(|| serde_json::from_slice(body).ok())
        .flatten()?;
    let title = problem.get("title")?.as_str()?;
    (!title.trim().is_empty()).then(|| title.to_owned())
}

/// The error a not-ok answer gives, from its status and body: the problem
/// shape read when it reads, and `signed-out` seen through it (the
/// design's 2.6). A body that is not a problem still passes as a Problem
/// with only its status: an answer from a stranger is passed to the page
/// as it came, never dropped.
pub(crate) fn from_answer(
    status: StatusCode,
    content_type: Option<&HeaderValue>,
    body: Bytes,
) -> Error {
    let value: Option<serde_json::Value> = serde_json::from_slice(&body).ok();
    let field = |name: &str| {
        value
            .as_ref()
            .and_then(|v| v.get(name))
            .and_then(|v| v.as_str())
            .map(|s| s.to_owned())
    };
    if is_signed_out(status, content_type, &body) {
        return Error::SignedOut { body };
    }
    let kind = field("type").map(|t| kind_of(&t).to_owned());
    let (title, detail) = (field("title"), field("detail"));
    Error::Problem {
        status,
        kind,
        title,
        detail,
        body,
    }
}
