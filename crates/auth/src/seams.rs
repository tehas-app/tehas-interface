//! What industry supplies.

use std::fmt;
use std::future::Future;
use std::sync::Arc;

use axum::http::StatusCode;
use interface_pages::pages::Shell;
use tehas_interface_server::Clock;

use crate::{Auth, Person, Secret};

/// How people sign in: through industry, which speaks with the provider and
/// keeps the person's token there. What comes from here is a login and a
/// random handle ([`Person`]), and never a token.
///
/// A refusal of a call is a sentence for the person, shown as it
/// is. It holds no code, state, handle or other credential, and nothing the
/// provider said in its own words. When industry does not answer, the refusal
/// says so.
pub trait Exchange: Send + Sync + 'static {
    /// The address that signs a person in who is on `site`, one of our
    /// origins, and then sends them to [`callback`](crate::callback) of `site`
    /// with this `state` and a code. Nothing is kept or locked while it is
    /// waited for, and without an address the browser gets no cookie.
    fn link(
        &self,
        site: &str,
        state: &Secret,
    ) -> impl Future<Output = Result<String, String>> + Send;

    /// The person the provider signed in, for the code it sent to `site`.
    /// The state, the browser and the code's shape are checked. A code is
    /// handed in once, and whether it was taken is for industry to say.
    ///
    /// Whoever implements this holds the login to the provider's rule for a
    /// name. This crate refuses only a login that is empty or holds white space
    /// or a control character.
    ///
    /// The person says when their sign-in ends at the provider. Each of their
    /// sessions ends then at the latest, and one that is over is refused. When
    /// the provider ends it before, industry says so with
    /// [`Reads::SignedOut`], [`Told::SignedOut`] or a `signed-out` answer to
    /// another call, and the caller ends the person's sessions up to the sign-in
    /// of that handle, or that one alone when its end was near
    /// ([`SignIn::end_login`](crate::SignIn::end_login)).
    ///
    /// Whoever this gives has a session from then on, or their handle is given
    /// back with [`Exchange::sign_out`]: when this crate refuses them, and
    /// when their browser has gone meanwhile. The wait goes on without the
    /// browser, so that there is an answer to give back.
    fn person(
        &self,
        site: &str,
        code: &Secret,
    ) -> impl Future<Output = Result<Person, String>> + Send;

    /// Tells industry that the person's handle is used no more. Every session
    /// under it has ended here before, and nobody waits for the answer. A few of
    /// these are under way at once, and the others wait for them, so an answer
    /// comes within a time of the implementer's.
    fn sign_out(&self, person: &Person) -> impl Future<Output = Told> + Send;

    /// Says that industry is not told of a handle that is used no more, since
    /// too many wait. For the caller's log.
    fn not_told(&self) {}

    /// `left` people still waited for [`Exchange::sign_out`] when the program
    /// stopped, and industry was not told of them. For the log.
    fn left_at_stop(&self, left: usize) {
        let _ = left;
    }

    /// A one-use code for the page of the annex at `origin`, for this person,
    /// bound to `challenge`. Both have the right shape and nothing more is
    /// known of them: whether `origin` is an annex's is for industry to say,
    /// which keeps the code and what the annex gets for it. An answer comes
    /// within a time of the implementer's: a page waits for it.
    fn frame(
        &self,
        person: &Person,
        origin: &str,
        challenge: &str,
    ) -> impl Future<Output = Framed> + Send;
}

/// The answer of [`Exchange::frame`].
#[derive(Clone, Debug)]
pub enum Framed {
    /// The code, for the asked origin alone.
    Code(Secret),
    /// None, and the sentence for the person, as [`Exchange`] says of one. The
    /// page has this status.
    Refused { status: StatusCode, why: String },
    /// The provider no longer takes the person's credential. Their sessions
    /// end up to the sign-in of this handle, or of that one alone
    /// when its end was near.
    SignedOut,
}

/// What became of [`Exchange::sign_out`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Told {
    /// Industry knows, or it did not answer. Nothing more is to be done here.
    Done,
    /// The provider no longer takes the person's credential. Their sessions
    /// end up to the sign-in of this handle, or of that one alone
    /// when its end was near.
    SignedOut,
}

/// What a person may read, as the provider says it or said it lately.
///
/// An answer is of one person and one factory. One that is kept is kept under
/// both, never under the factory alone, or one person's right would be
/// another's. It is kept for five minutes at most, as industry keeps its own:
/// the door asks again for every open stream, each
/// [`Limits::check`](tehas_interface_server::Limits::check), five seconds
/// unless told otherwise, so a right that was taken away ends a stream no
/// later than that after the kept answer. What could not be found out is not
/// kept.
pub trait Readers: Send + Sync + 'static {
    /// Whether the person may read the repository of `factory`, which is as a
    /// path spells it and may name no factory.
    fn reads(&self, person: &Person, factory: &str) -> impl Future<Output = Reads> + Send;

    /// Whether the person is one of the instance's admins. Industry names
    /// none today, so nobody is.
    fn admin(&self, _person: &Person) -> impl Future<Output = Reads> + Send {
        async { Reads::No }
    }
}

/// The answer of [`Readers`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reads {
    Yes,
    No,
    /// There is no factory of this name. The person is refused.
    NoFactory,
    /// It could not be found out. The person is refused.
    Unsure,
    /// The provider no longer takes the person's credential. The person is
    /// refused, and their sessions end up to the sign-in of this
    /// handle, or of that one alone when its end was near.
    SignedOut,
}

/// The shell's bar of the landing site's page at a path, for nobody signed
/// in. It frames nothing: the page's policy lets no frame in.
pub type Bar = Box<dyn Fn(&str) -> Shell + Send + Sync>;

/// A line of the caller's log, by the step a sign-in was refused at.
pub type Log = Box<dyn Fn(&'static str) + Send + Sync>;

/// What industry hands in for the sign-in.
pub struct Given<E> {
    /// The sessions, with the landing site's origin and the factories.
    pub auth: Arc<Auth>,
    pub exchange: E,
    pub bar: Bar,
    /// The time now, in seconds since 1970.
    pub clock: Clock,
    /// Where the crate says that it refused a sign-in: once for each, with the
    /// step it came to. The words are the crate's own and fixed. What
    /// [`Exchange`] refuses is for the exchange to log.
    pub log: Log,
}

impl<E> fmt::Debug for Given<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Given")
            .field("auth", &self.auth)
            .finish_non_exhaustive()
    }
}
