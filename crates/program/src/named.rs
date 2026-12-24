//! The person a press names (tehas-app/tehas-interface#149). A page writes
//! whom it was drawn for in [`LOGIN_HEADER`] and, where it knows the number of
//! their account, in [`ACCOUNT_HEADER`]; the cookie is the browser's of the moment, so after a change of person in another tab the press would be
//! done in somebody else's name. Such a press is refused, as industry's web
//! server refuses it: the same sentence and status. Where
//! the two differ by the account alone the sentence names no login. A page names
//! them for all it asks, so nothing is read for a page of somebody else.

use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;

use tehas_interface_auth::Person;
use tehas_interface_inside::{ACCOUNT_HEADER, LOGIN_HEADER, Word};

use crate::relay;

/// The 409 for a request that names another person than `now`, who is signed
/// in, and `None` for everything else: one that names nobody, and one with no session, which the gate answers. The sign-in's own routes
/// are no presses. Where the page knows no number the login alone
/// decides. A page with one is not of a sign-in without: its next load has none either. The headers are no proof and give nobody a right: they are read
/// here alone, only to refuse, and go no further than this program
/// ([`tehas_interface_inside::PublicRequest::is_stripped`]).
pub(crate) fn refused(request: &Request, now: impl FnOnce() -> Option<Person>) -> Option<Response> {
    let path = request.uri().path();
    if path.starts_with("/auth/") {
        return None;
    }
    let login = request.headers().get(LOGIN_HEADER);
    let account = request.headers().get(ACCOUNT_HEADER);
    // An empty one is no number, here and in the sign-in.
    let account = account.filter(|number| !number.is_empty());
    login.or(account)?;
    let now = now()?;
    let other_login = login.is_some_and(|named| {
        let same = |n: &str| n.trim().eq_ignore_ascii_case(&now.login);
        !named.to_str().is_ok_and(same)
    });
    let own = now.account().unwrap_or("");
    let other_account = account.is_some_and(|named| named.as_bytes() != own.as_bytes());
    let title = if other_login {
        let login = &now.login;
        format!(
            "You are signed in as {login} now, so nothing was posted. \
             Load the page again to go on as {login}."
        )
    } else if other_account {
        "You are signed in to another account now, so nothing was posted. \
         Load the page again to go on."
            .to_owned()
    } else {
        return None;
    };
    // Under the relay it says so, or a framed view would take the answer for its
    // annex's.
    Some(if relay::is_route(path) {
        relay::said(Word::Refused, StatusCode::CONFLICT, &title)
    } else {
        crate::web::refused(StatusCode::CONFLICT, "conflict", &title)
    })
}
