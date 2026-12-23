//! The person a press names (tehas-app/tehas-interface#149). A page writes
//! whom it was drawn for in [`LOGIN_HEADER`]; the cookie is the browser's of
//! the moment, so after a change of person in another tab the press would be
//! done in somebody else's name. Such a press is refused, as industry's web
//! server refuses it: the same sentence, status and exceptions.

use axum::extract::Request;
use axum::http::{HeaderValue, Method, StatusCode};
use axum::response::Response;

use tehas_interface_inside::LOGIN_HEADER;

/// The header, and its word, of a refusal that is the relay's own: without it
/// a framed view would take the answer for its annex's.
const RELAYS_REFUSAL: (&str, &str) = ("x-industry-relay", "refused");

/// The 409 for a press that names another person than `login`, who is signed
/// in now, and `None` for everything else: a read, a press that names nobody,
/// and one with no session, which the gate answers. The sign-in's own routes
/// are no presses, and under `/annex/` the person is in the annex's session and
/// not in a cookie. The header is no proof and gives nobody a right: it is read
/// here alone, only to refuse, and goes no further than this program
/// ([`tehas_interface_inside::PublicRequest::is_stripped`]).
pub(crate) fn refused(
    request: &Request,
    login: impl FnOnce() -> Option<String>,
) -> Option<Response> {
    let path = request.uri().path();
    if matches!(*request.method(), Method::GET | Method::HEAD)
        || path.starts_with("/auth/")
        || path.starts_with("/annex/")
    {
        return None;
    }
    let named = request.headers().get(LOGIN_HEADER)?;
    let login = login()?;
    let same = |n: &str| n.trim().eq_ignore_ascii_case(&login);
    if named.to_str().is_ok_and(same) {
        return None;
    }
    let title = format!(
        "You are signed in as {login} now, so nothing was posted. \
         Load the page again to go on as {login}."
    );
    let mut answer = crate::web::refused(StatusCode::CONFLICT, "conflict", &title);
    if path.starts_with("/relay/") {
        let (name, word) = RELAYS_REFUSAL;
        answer
            .headers_mut()
            .insert(name, HeaderValue::from_static(word));
    }
    Some(answer)
}
