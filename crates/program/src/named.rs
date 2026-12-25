//! The person a page names (tehas-app/tehas-interface#149). A page writes whom it
//! was drawn for in [`LOGIN_HEADER`] and, where it knows the number of their account,
//! in [`ACCOUNT_HEADER`], with each press and each read. The cookie is the browser's
//! of the moment, so after a change of person in another tab the request would be
//! made in somebody else's name. It is refused with a 409 instead, in the words of
//! industry's web server, and [`OTHER_PERSON_HEADER`] tells the page what this 409
//! is. Where the two differ by the account alone the sentence names no login.

use axum::extract::Request;
use axum::http::{HeaderValue, Method, StatusCode};
use axum::response::Response;

use tehas_interface_auth::Person;
use tehas_interface_inside::{ACCOUNT_HEADER, LOGIN_HEADER, OTHER_PERSON_HEADER, Word};

use crate::relay;

/// The 409 for a request that names another person than `now`, who is signed
/// in, and `None` for everything else: one that names nobody, and one with no session,
/// which the gate answers. The sign-in's own routes compare nobody. Where the page
/// knows no number the login alone decides. A page with one is not of a sign-in
/// without: its next load has none either. The headers are no proof and give nobody a
/// right: they are read here alone, only to refuse, and go no further than this program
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
    if !other_login && !other_account {
        return None;
    }
    let reads = matches!(*request.method(), Method::GET | Method::HEAD);
    let (who, what, on) = if other_login {
        let login = &now.login;
        let what = "this page was drawn for somebody else";
        (format!("as {login}"), what, format!(" as {login}"))
    } else {
        let what = "this page was drawn for a different one";
        ("to another account".to_owned(), what, String::new())
    };
    let what = if reads {
        format!("and {what}")
    } else {
        "so nothing was posted".to_owned()
    };
    let title = format!("You are signed in {who} now, {what}. Load the page again to go on{on}.");
    // Under the relay it says so, or a framed view would take the answer for its
    // annex's.
    let mut answer = if relay::is_route(path) {
        relay::said(Word::Refused, StatusCode::CONFLICT, &title)
    } else {
        crate::web::refused(StatusCode::CONFLICT, "conflict", &title)
    };
    let yes = HeaderValue::from_static("true");
    answer.headers_mut().insert(OTHER_PERSON_HEADER, yes);
    Some(answer)
}
