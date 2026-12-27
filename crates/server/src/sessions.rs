//! Who is signed in and what they may read, as industry knows it.

use std::future::Future;

use axum::http::HeaderMap;

/// It could not be found out, as when the repository's host does not answer.
/// Whoever asked is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unsure;

/// The people's site sessions. Industry supplies it; many requests ask at
/// once, so an answer comes from what is kept wherever it can, and one that
/// waits for another server holds nothing the others need and gives up in a
/// time of its own.
pub trait Sessions: Send + Sync + 'static {
    /// One person's live session on this site. The door never prints it.
    type Session: Send + Sync + 'static;

    /// The session the request's headers name, if it is live. This is a use
    /// of it, so it may start the session's idle time again.
    fn signed_in(
        &self,
        headers: &HeaderMap,
    ) -> impl Future<Output = Result<Option<Self::Session>, Unsure>> + Send;

    /// The person's login, as the plant is told it.
    fn login<'a>(&self, session: &'a Self::Session) -> &'a str;

    /// Whether the session is still live. Not a use of it: an open stream
    /// asks before each event, and keeps nobody signed in.
    fn live(&self, session: &Self::Session) -> bool;

    /// Whether the person may read the repository of `factory`, which is as
    /// the path spells it and may name no factory.
    fn reads(
        &self,
        session: &Self::Session,
        factory: &str,
    ) -> impl Future<Output = Result<bool, Unsure>> + Send;

    /// Whether the person is one of the instance's admins.
    fn admin(&self, session: &Self::Session) -> impl Future<Output = Result<bool, Unsure>> + Send;
}
