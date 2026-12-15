//! What industry supplies.

use std::fmt;
use std::future::Future;
use std::sync::Arc;

use interface_pages::pages::Shell;
use tehas_interface_server::Clock;

use crate::{Auth, Person, Secret};

/// The provider people sign in with.
///
/// A refusal of either call is a sentence for the person, shown as it is. It
/// holds no code, state, token or other credential, and nothing the provider
/// said in its own words.
pub trait Exchange: Send + Sync + 'static {
    /// The address that signs a person in who is on `site`, one of our
    /// origins, and then sends them to [`callback`](crate::callback) of `site`
    /// with this `state` and a code. It asks nobody and waits for nothing.
    fn link(&self, site: &str, state: &str) -> Result<String, String>;

    /// The person the provider signed in, for the code it sent to `site`.
    /// The state, the browser and the code's shape are checked. A code is
    /// handed in once, and whether it was taken is for the provider to say.
    ///
    /// Industry does two more things here, before it gives the person:
    ///
    /// - it checks the login by the provider's rule for a name, and refuses
    ///   the sign-in when it is none. This crate refuses only a login that is
    ///   empty or holds white space or a control character;
    /// - it holds the person's token where its own calls as that person find
    ///   it, as `people.hold` does today. This crate keeps the token in the
    ///   session alone and hands it to nobody else.
    ///
    /// Whoever this gives has a session from then on.
    fn person(
        &self,
        site: &str,
        code: &Secret,
    ) -> impl Future<Output = Result<Person, String>> + Send;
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
    /// It could not be found out. The person is refused.
    Unsure,
    /// The provider no longer takes the person's credential. The person is
    /// refused, and every session of their login ends.
    SignedOut,
}

/// The shell's bar of the landing site's page at a path, for nobody signed
/// in. It frames nothing: the page's policy lets no frame in.
pub type Bar = Box<dyn Fn(&str) -> Shell + Send + Sync>;

/// What industry hands in for the sign-in.
pub struct Given<E> {
    /// The sessions, with the landing site's origin and the factories.
    pub auth: Arc<Auth>,
    pub exchange: E,
    /// Obeya's origin, as a browser writes it. Without it nothing signs in
    /// inside a frame.
    pub obeya: Option<String>,
    pub bar: Bar,
    /// The time now, in seconds since 1970.
    pub clock: Clock,
}

impl<E> fmt::Debug for Given<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Given")
            .field("auth", &self.auth)
            .field("obeya", &self.obeya)
            .finish_non_exhaustive()
    }
}
