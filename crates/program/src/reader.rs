//! Who may read a factory's pages: they follow its repository
//! (tehas-app/tehas-interface#142). The rule is industry's read gate, the
//! `page_gate` of its `crates/workshop/src/web/reader.rs`. A public
//! repository's pages answer anyone, all but the chat and a ticket's data,
//! which want somebody signed in (`Route::wants_person`). A private one's
//! answer its readers, and whatever cannot be found out answers no page.
//!
//! Which routes follow a repository is the route table's to say
//! (`Tables::follows`). The question goes to industry, call 27, each time it
//! comes up: industry keeps the answers, the program none.

use std::sync::Arc;

use axum::http::StatusCode;
use axum::response::Response;
use tehas_interface_auth::{Reads, Session};
use tehas_interface_server::Refusal;
use tokio::time::Instant;

use crate::looks;
use crate::serve::State;
use crate::sessions;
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
/// what is `factory`'s, and only [`May::Read`] is a yes. Every page, file and
/// stream that the route table says follows a repository asks here, and so does
/// the page of a view for the factory it is opened for. What is of all factories
/// asks nothing here: the bar, the landing page, `/usage.json`, `/live` and the
/// chat's list are drawn from what industry gives the person, which names the
/// factories that they may read.
///
/// A name of which industry says that it is no factory has no rule to follow, so
/// it is open to who is signed in and to nobody else; what stands behind it
/// answers for such a name. A factory whose repository industry does not know has
/// a yes or a no like any other. Every other doubt is no yes, and so is no answer
/// within the limit of its call. When
/// the provider no longer takes the person's credential, their sessions up to
/// this sign-in have ended by the time this returns, or those of this one alone
/// when its end was near.
pub(crate) async fn may_read(state: &State, session: Option<&Session>, factory: &str) -> May {
    let reads = sessions::may_read(&state.inside, session.map(|s| &s.person), factory).await;
    judged(state, session, reads)
}

/// [`may_read`] for an open stream's look of `at`, with one question for all the
/// streams that ask the same ([`looks`]).
pub(crate) async fn may_read_on(
    state: &Arc<State>,
    session: Option<&Session>,
    factory: &str,
    at: Instant,
) -> May {
    let reads = looks::reads(state, session.map(|s| &s.person), factory, at).await;
    judged(state, session, reads)
}

/// What follows from `reads`, the answer of 27.
fn judged(state: &State, session: Option<&Session>, reads: Reads) -> May {
    match (reads, session) {
        (Reads::Yes, _) => May::Read,
        (Reads::SignedOut, Some(session)) => {
            if let Some(seats) = &state.seats {
                seats.end_login(&session.person);
            }
            May::SignIn
        }
        (_, None) => May::SignIn,
        (Reads::No, Some(_)) => May::NotReader,
        (Reads::NoFactory, Some(_)) => May::Read,
        (Reads::Unsure, Some(_)) => May::Unsure,
    }
}

/// The 403 of a person who may not see what is the factory's. It is one for a
/// factory with a repository and for one without, since a `no` does not say
/// which it is.
pub(crate) fn not_a_reader() -> Response {
    let title = Refusal::NotReader.title();
    web::refused(StatusCode::FORBIDDEN, "not-a-reader", title)
}

/// The 502 of a question that nobody could answer. The status is industry's.
pub(crate) fn unsure() -> Response {
    let title = Refusal::Unsure.title();
    web::refused(StatusCode::BAD_GATEWAY, "bad-gateway", title)
}
