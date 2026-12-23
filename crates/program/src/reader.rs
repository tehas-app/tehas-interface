//! Who may read a factory's pages: they follow its repository
//! (tehas-app/tehas-interface#142). The rule is industry's read gate, the
//! `page_gate` of its `crates/workshop/src/web/reader.rs`. A public
//! repository's pages answer anyone, a private one's its readers, and
//! whatever cannot be found out answers no page.
//!
//! Which routes follow a repository is the route table's to say
//! (`Tables::follows`). The question goes to industry, call 27, each time it
//! comes up: industry keeps the answers, the program none.

use axum::http::StatusCode;
use axum::response::Response;

use tehas_interface_auth::{Reads, Session};
use tehas_interface_inside::Call;
use tehas_interface_server::Refusal;

use crate::serve::State;
use crate::sessions::Industry;
use crate::web;

/// Whether somebody may read what is a factory's, and else what they meet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum May {
    Read,
    /// Nobody is signed in, or nobody is any more: the sign-in's answer. It
    /// says no more than that, whether the repository is private, the factory
    /// is none, or industry could not say.
    SignIn,
    /// The person is signed in and may not read the repository.
    NotReader,
    /// It could not be found out whether the signed-in person may.
    Unsure,
}

/// Whether the person of `session`, or anybody where it is `None`, may read
/// what is `factory`'s. Everything that shows a factory's name or anything of
/// it to people asks here, and only [`May::Read`] is a yes.
///
/// A name industry knows no repository of has no rule to follow, so it is open
/// to who is signed in and to nobody else, as in industry; what stands behind
/// it answers for a name that is no factory. When the provider no longer takes
/// the person's credential, their login has ended by the time this returns.
pub(crate) async fn may_read(state: &State, session: Option<&Session>, factory: &str) -> May {
    let industry = Industry::over(&state.inside);
    let reads = industry.may_read(session.map(|s| &s.person), factory).await;
    match (reads, session) {
        (Reads::Yes, _) => May::Read,
        (Reads::SignedOut, Some(session)) => {
            if let Some(seats) = &state.seats {
                seats.end_login(&session.person.login);
            }
            May::SignIn
        }
        (_, None) => May::SignIn,
        (Reads::No, Some(_)) => May::NotReader,
        (Reads::Unsure, Some(_)) => match state.inside.known(&Call::none()).await {
            Ok(known) if !known.repos.contains_key(factory) => May::Read,
            _ => May::Unsure,
        },
    }
}

/// The 403 of a person who may not read the repository, as industry's own page
/// answers it.
pub(crate) fn not_a_reader() -> Response {
    let title = Refusal::NotReader.title();
    web::refused(StatusCode::FORBIDDEN, "not-a-reader", title)
}

/// The 502 of a question that nobody could answer. The status is industry's.
pub(crate) fn unsure() -> Response {
    let title = Refusal::Unsure.title();
    web::refused(StatusCode::BAD_GATEWAY, "bad-gateway", title)
}
