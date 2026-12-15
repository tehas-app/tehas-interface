//! tehas-interface-auth: people's sign-in, as tehas-industry's workshop has
//! it (the plan's sections 10.3 and 12.6, U3a).
//!
//! **Unstable.** Every item is behind the cargo feature `unstable-routes`,
//! off by default, and may change in any release until the industry feature
//! that uses it ships (the plan's M5).
//!
//! - [`Auth`] holds the sign-ins under way and the sessions, in memory: the
//!   states, the nonces, the hand-offs between the sites and the frame
//!   sessions. It and its cookies are industry's, copied, and so are the
//!   rules it names.
//! - [`SignIn`] gives the answers under `/auth` on each [`Site`]
//!   ([`SignIn::router`]), and what a request without a session is answered
//!   with ([`SignIn::gate`]).
//! - [`SiteSessions`] is the same sessions for the server crate's router and
//!   its door.
//! - [`presence`] says who is at a factory chat's controls.
//!
//! # What industry hands in
//!
//! [`Exchange`] is the sign-in's provider: the address that signs a person
//! in, and the code it sends back traded for the person. The crate holds no
//! provider's address, request, answer or credential. [`Readers`] says
//! whether a person may read a factory's repository. [`Given`] has the rest,
//! the clock among it.
//!
//! There is no key for the cookies: a cookie holds a random id and nothing
//! signed. The ids come from the system's random source, or from the
//! [`IdSource`] of [`Auth::with_ids`].
//!
//! The crate reads no setting, file or environment variable and writes no
//! log: a sign-in that failed says why in [`Failed`], among the extensions of
//! its answer, for industry to log.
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
//! - It checks an annex's key before [`SignIn::take_frame`].
//! - It holds the landing site's address to the settings' rule: over http only
//!   under a suffix of one label.
//! - It hands the server crate the origin of the [`Site`] its sessions are of,
//!   which [`SiteSessions::new`] checks.
//!
//! # The cookies' names
//!
//! On https a host site's two cookies, [`HOST_COOKIE`] and [`HOST_NONCE`],
//! carry the `__Host-` prefix. The landing site's and the chat's, and every
//! cookie over http, are [`COOKIE`] and [`NONCE`], without it.

#![cfg(feature = "unstable-routes")]

mod answers;
mod auth;
mod names;
pub mod presence;
mod seams;
mod secret;
mod secrets;
mod sessions;
mod sign_in;

pub use auth::*;
pub use seams::{Bar, Exchange, Given, Readers, Reads};
pub use secret::Secret;
pub use sessions::{OtherOrigin, Session, SiteSessions};
pub use sign_in::{Failed, SignIn, Site, auth_routes};
