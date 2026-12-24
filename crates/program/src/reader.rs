//! Who may read a factory's pages: they follow its repository
//! (tehas-app/tehas-interface#142). The rule is industry's read gate, the
//! `page_gate` of its `crates/workshop/src/web/reader.rs`. A public
//! repository's pages answer anyone, a private one's its readers, and
//! whatever cannot be found out answers no page.
//!
//! Which routes follow a repository is the route table's to say
//! (`Tables::follows`). The question goes to industry, call 27, each time it
//! comes up: industry keeps the answers, the program none.

use std::collections::BTreeSet;
use std::time::Duration;

use axum::http::StatusCode;
use axum::response::Response;
use bytes::Bytes;

use futures_util::future::join_all;
use tehas_interface_auth::{Reads, Session};
use tehas_interface_inside::{Call, Error as InsideError};
use tehas_interface_model::Known;
use tehas_interface_server::Refusal;

use crate::serve::State;
use crate::sessions;
use crate::web;

/// How long a page waits to find out which factories its bar may name, for
/// all of them together.
const BAR_LIMIT: Duration = Duration::from_secs(2);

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
    /// Industry knows a factory of that name, and no repository for it, so there
    /// is nothing of it here for anybody.
    Nothing,
    /// It could not be found out whether the signed-in person may.
    Unsure,
}

/// Whether the person of `session`, or anybody where it is `None`, may read
/// what is `factory`'s, and only [`May::Read`] is a yes. Every page, file and
/// stream that the route table says follows a repository asks here, and so does
/// the page of a view for the factory it is opened for. The shell's bar asks by
/// [`readable`]. What is of the whole industry follows no repository: the
/// landing page, `/usage.json` and `/live` name every factory to whoever is
/// signed in.
///
/// A name industry does not know at all has no rule to follow, so it is open to
/// who is signed in and to nobody else; what stands behind it answers for a
/// name that is no factory. A factory with no repository has nothing here
/// ([`has_one`]). One that industry cannot tell of is unsure, and so is no answer
/// within the limit of its call. When
/// the provider no longer takes the person's credential, their sessions up to
/// this sign-in have ended by the time this returns.
pub(crate) async fn may_read(state: &State, session: Option<&Session>, factory: &str) -> May {
    let reads = sessions::may_read(&state.inside, session.map(|s| &s.person), factory).await;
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
        (Reads::Unsure, Some(_)) => match state.inside.known_at_once(&Call::none()).await {
            Ok(known) if !has_one(state, &known, factory) => {
                if known.factories.contains(factory) {
                    May::Nothing
                } else {
                    May::Read
                }
            }
            _ => May::Unsure,
        },
    }
}

/// Whether `factory` is one with a repository. Industry's list says so, and so
/// does its greeting, which names the factories with a chat, and only one with a
/// repository has a chat. Where the two do not agree the answer is yes, so that a
/// doubt stays a doubt.
pub(crate) fn has_one(state: &State, known: &Known, factory: &str) -> bool {
    known.repos.contains_key(factory) || state.factories.iter().any(|f| f == factory)
}

/// The factories with a chat that the person of `session` may read: what a
/// page may name to them beside its own subject. Industry is asked for all of
/// them side by side, once for each. What is not a yes by [`BAR_LIMIT`] is
/// left out, whatever the reason, and nothing says that it was.
///
/// `already` is one that [`may_read`] said yes to for this same request, so it
/// is not asked for again. An answer `signed-out` is an error here, as in any
/// call of a page. One that comes after [`BAR_LIMIT`] is not heard here; the next
/// answer is.
pub(crate) async fn readable(
    state: &State,
    session: &Session,
    already: Option<&str>,
) -> Result<BTreeSet<String>, InsideError> {
    let until = tokio::time::Instant::now() + BAR_LIMIT;
    let asks = state.factories.iter().map(|factory| async move {
        if already == Some(factory.as_str()) {
            return (factory, Some(Reads::Yes));
        }
        let asked = sessions::may_read(&state.inside, Some(&session.person), factory);
        (factory, tokio::time::timeout_at(until, asked).await.ok())
    });
    let answers = join_all(asks).await;
    let is = |wanted: Reads| move |(_, reads): &&(&String, Option<Reads>)| *reads == Some(wanted);
    if answers.iter().any(|a| is(Reads::SignedOut)(&a)) {
        let body = Bytes::new();
        return Err(InsideError::SignedOut { body });
    }
    let yes = answers
        .iter()
        .filter(is(Reads::Yes))
        .map(|(factory, _)| (*factory).clone())
        .collect();
    Ok(yes)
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
