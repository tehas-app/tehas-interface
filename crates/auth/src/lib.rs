//! tehas-interface-auth: people's sign-in, as tehas-industry's workshop has
//! it (the plan's sections 10.3 and 12.6, U3a).
//!
//! **Unstable.** Every item is behind the cargo feature `unstable-routes`,
//! off by default, and may change in any release until the industry feature
//! that uses it ships (the plan's M5).
//!
//! - [`Auth`] holds the sessions, in memory, with the hand-offs between the
//!   sites. A sign-in under way is held by its browser:
//!   the state and the nonce cookie carry a mark of this run, made with a key
//!   that is random and in memory alone. The rest is industry's, copied.
//! - [`SignIn`] gives the answers under `/auth` on each [`Site`]
//!   ([`SignIn::router`]), and what a request without a session is answered
//!   with ([`SignIn::gate`]).
//! - [`SiteSessions`] is the same sessions for the server crate's router and
//!   its door.
//! - [`presence`] says who is at a factory chat's controls.
//!
//! # What industry hands in
//!
//! [`Exchange`] is the sign-in through industry: the address that signs a
//! person in, the person for the code the provider sends back, as a login and
//! a random handle, a one-use code for an annex's page, and the word that a
//! handle is used no more. The crate holds
//! no provider's address, request, answer or credential. [`Readers`] says
//! whether a person may read a factory's repository. [`Given`] has the rest,
//! the clock among it.
//!
//! There is no key for the session cookies: one holds a random id and nothing
//! signed. The ids come from the system's random source, or from the
//! [`IdSource`] of [`Auth::with_ids`].
//!
//! # When a session ends
//!
//! [`IDLE`] seconds after the last use of any session of its sign-in, on
//! whichever site, [`SESSION_MAX`] after its sign-in, with a sign-out on any
//! site it was handed to, and when the provider refuses its person
//! ([`SignIn::end_login`]), which ends the sign-ins of the account up to the one
//! industry was asked about, or that one alone when its end was near. A new sign-in or a hand-off ends
//! another one whose cookie the browser brought there. A sign-in has one
//! session on each site, and a person [`SIGN_INS_MAX`] sign-ins at once: one more
//! ends the one used longest ago. When the last session under a handle ends, industry is told ([`Exchange::sign_out`]), and
//! nobody waits for it. This needs the tokio runtime the routes run on, and
//! [`SignIn::sweep`] called now and then.
//!
//! The crate reads no setting, file or environment variable, and writes to no
//! log but [`Given::log`].
//!
//! # Who gets in
//!
//! Whoever the provider signs in, as in industry today. What they may read is
//! asked where a route is for a repository's readers.
//!
//! # What the caller keeps
//!
//! - It picks the [`Site`] by the `Host` header, and refuses a host that is
//!   none of its own.
//! - It refuses a path that is not plain, before or behind this router.
//! - It asks [`SignIn::gate`] before every route that is not open to all, and
//!   [`SignIn::check_origin`] before every request that changes something: the
//!   session's cookie is `SameSite=Lax`, which a form on a sibling site still
//!   brings.
//! - It holds the landing site's address to the settings' rule: over http only
//!   under a suffix of one label.
//! - It hands the server crate the origin of the [`Site`] its sessions are of,
//!   which [`SiteSessions::new`] checks.
//!
//! # The cookies' names
//!
//! On https they are [`HOST_COOKIE`] and [`HOST_NONCE`], with the `__Host-`
//! prefix, on every site. Over http, where a browser refuses the prefix, they
//! are [`COOKIE`] and [`NONCE`].
//!
//! A pair of the `Cookie` header that is not ASCII is none of ours and is left
//! out; the others count. Of two with the name of one of ours and different
//! values neither counts.

#![cfg(feature = "unstable-routes")]

mod answers;
mod auth;
mod marks;
pub mod names;
pub mod places;
pub mod presence;
mod seams;
mod secret;
mod secrets;
mod sessions;
mod sign_in;

pub use auth::*;
pub use seams::{Bar, Exchange, Framed, Given, Log, Readers, Reads, Told};
pub use secret::Secret;
pub use secrets::same;
pub use sessions::{OtherOrigin, Session, SiteSessions};
pub use sign_in::{SIGN_INS, SignIn, Site, auth_routes};
