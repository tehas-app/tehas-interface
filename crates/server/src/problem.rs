//! The door's own answers, in industry's one error shape (RFC 9457,
//! `site::problem` there).

use axum::body::Body;
use axum::http::header::{self, HeaderValue};
use axum::http::{Response, StatusCode};
use serde_json::json;

/// The head of a problem's `type`. It names industry on purpose, where the
/// crates otherwise name none: the problem types are industry's public
/// names, which the 2.x contract keeps as they are.
const TYPE_PREFIX: &str = "urn:tehas:industry:";

/// Why the door, or the router in front of it, answered for itself. It is in
/// the extensions of that answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Refusal {
    /// The path or the query is not one that is forwarded.
    Unplain,
    /// The request's body broke off or took too long.
    Unread,
    /// Nobody is signed in.
    SignIn,
    /// The person may not see what is the factory's: they may not read its
    /// repository or, where it has none, are not on its list. Which of the two it
    /// is, is not said.
    NotReader,
    /// The person is no admin.
    NotAdmin,
    /// A request that changes something did not come from the site's pages.
    Elsewhere,
    /// Nothing is registered there.
    NoRoute,
    /// The request's body is over the limit.
    TooLarge,
    /// [`Sessions`](crate::Sessions) could not tell what the person may do.
    Unsure,
    /// The plant could not be reached, or broke off.
    Broke,
    /// The plant answered what may not pass: a redirect, or a type that is
    /// not data.
    NotData,
    /// The plant's answer is over the limit.
    Oversized,
    /// The plant did not answer in time.
    Late,
}

impl Refusal {
    pub fn status(self) -> StatusCode {
        match self {
            Refusal::Unplain | Refusal::Unread => StatusCode::BAD_REQUEST,
            Refusal::SignIn => StatusCode::UNAUTHORIZED,
            Refusal::NotReader | Refusal::NotAdmin | Refusal::Elsewhere => StatusCode::FORBIDDEN,
            Refusal::NoRoute => StatusCode::NOT_FOUND,
            Refusal::TooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            Refusal::Unsure | Refusal::Broke | Refusal::NotData | Refusal::Oversized => {
                StatusCode::BAD_GATEWAY
            }
            Refusal::Late => StatusCode::GATEWAY_TIMEOUT,
        }
    }

    /// The sentence a person reads. It names nothing of the request or the
    /// plant.
    pub fn title(self) -> &'static str {
        match self {
            Refusal::Unplain => "the address is not a plain one",
            Refusal::Unread => "the request could not be read",
            Refusal::SignIn => "sign in first",
            Refusal::NotReader => {
                "This factory's pages are for those who may read its repository or, where it has none, for the people on its list."
            }
            Refusal::NotAdmin => "This is for the admins.",
            Refusal::Elsewhere => "do this from the site itself",
            Refusal::NoRoute => "There is nothing here by that name.",
            Refusal::TooLarge => "the request is too big",
            Refusal::Unsure => "What your account may do could not be checked. Try again.",
            Refusal::Broke => "the annex could not be reached, or broke off",
            Refusal::NotData => "the annex answered something that is not data",
            Refusal::Oversized => "the annex's answer is too big",
            Refusal::Late => "the annex did not answer in time",
        }
    }

    /// The word industry names a refusal of this status by (`site::kind_of`).
    fn kind(self) -> &'static str {
        match self.status() {
            StatusCode::UNAUTHORIZED => "sign-in",
            StatusCode::FORBIDDEN => "forbidden",
            StatusCode::NOT_FOUND => "not-found",
            StatusCode::PAYLOAD_TOO_LARGE => "too-large",
            StatusCode::BAD_GATEWAY => "bad-gateway",
            StatusCode::GATEWAY_TIMEOUT => "internal",
            _ => "bad-request",
        }
    }

    pub(crate) fn answer(self) -> Response<Body> {
        let problem = json!({
            "type": format!("{TYPE_PREFIX}{}", self.kind()),
            "title": self.title(),
            "status": self.status().as_u16(),
        });
        let mut answer = Response::new(Body::from(problem.to_string()));
        *answer.status_mut() = self.status();
        let headers = answer.headers_mut();
        let kind = HeaderValue::from_static("application/problem+json");
        headers.insert(header::CONTENT_TYPE, kind);
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        answer.extensions_mut().insert(self);
        answer
    }
}
