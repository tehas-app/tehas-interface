//! tehas-interface-server: an axum [`Router`](axum::Router) over the route
//! table of tehas-interface-routes, and the forwarding door (the plan's
//! section 10.3, R2).
//!
//! **Unstable.** Every item is behind the cargo feature `unstable-routes`,
//! off by default, and may change in any release until the industry feature
//! that uses it ships (the plan's M5).
//!
//! The crate reads no setting, file or environment variable and writes no
//! log. Industry hands in who is signed in ([`Sessions`]), where the plants
//! are ([`Plants`]), the connector that reaches them, and [`Given`]: the
//! site's origin, its headers, the clock and the limits. A [`Site`] is one
//! web origin with its table; [`Site::router`] answers every path of it.
//!
//! # What a request meets, in order
//!
//! 1. A path that is not plain answers 400, whatever is registered.
//! 2. [`Table::find`](tehas_interface_routes::Table::find) picks the route.
//!    With none, a path under `/annex/` answers 401 to who is not signed in
//!    and 404 to the rest; any other path goes to [`Handlers::otherwise`].
//! 3. The route's audience is checked.
//! 4. A core route's handler is called, with [`Binds`] among the request's
//!    extensions. A door's request is forwarded.
//!
//! # The door
//!
//! What a plant is sent: the path behind `/annex/<name>`, the query, the
//! body, and these headers alone: `x-industry-annex`, `x-industry-person`,
//! `x-industry-door`, `x-industry-apis`, `x-request-id`,
//! `x-forwarded-proto`, `x-forwarded-host`, and of the browser's `accept`,
//! `content-type`, `if-none-match`, `last-event-id` and the body's length.
//! `host` is the plant's own, by its address or [`Plant::named`].
//!
//! **The signature** is `x-industry-door: t=<unix>,sig=<hex>`, the
//! HMAC-SHA256, in lower case hex, of four lines joined by `\n` with none at
//! the end: the method, the path as the plant gets it with its `?query` when
//! there is one, `t`, and the login. The key is HKDF-SHA256 of the annex key
//! with no salt and the info `door`, 32 bytes. The plant refuses a `t` more
//! than 60 s old.
//!
//! Nothing else is signed: not the body, and of the headers not
//! `content-type`, `x-request-id`, `x-industry-annex` or any other but the
//! login. An annex has a key of its own, so one annex refuses what was signed
//! for another, whatever `x-industry-annex` says. But who can read the
//! traffic between the door and the plant, and reach the plant, can within
//! those 60 s send the same method, path and query again as the same person,
//! with another body and other headers. The way to the plant is kept private
//! by the connector industry hands in: TLS, or plain http to a local address
//! alone.
//!
//! **Requests from another site.** A door's request of any method but `GET`
//! and `HEAD` must name the site's own origin, or it is refused. `GET` and
//! `HEAD` are not checked, so a plant's `GET` must change nothing. The core's
//! routes are not checked either: their handlers hold their own rule.
//!
//! **What a person gets back** is the plant's status and body, the site's own
//! headers, and of the plant's these alone: `content-language`, `etag`,
//! `last-modified`, `retry-after` and `vary`. One the plant's `connection`
//! names is left out. An answer to `HEAD` says the plant's `content-length`
//! where it gave one, but for a 204 and a 304, which never say one. Two more
//! the door always writes itself:
//!
//! - `content-type`, one of `application/json`, `application/problem+json`
//!   and, on a route registered as a stream, `text/event-stream`, with no
//!   parameter. The plant's own text is never passed. One that is none of the
//!   three with plain parameters, is said twice or holds a comma answers 502,
//!   as does any `content-encoding`;
//! - `cache-control`, `no-store` where the plant says so and else
//!   `private, no-cache`: an answer is one person's.
//!
//! (Obeya's answers, as industry makes them today, have a `content-type`, a
//! `cache-control` and `nosniff` and no other.)
//!
//! **Statuses.** These pass: 200, 201, 202, 204, 304, 400, 401, 403, 404,
//! 405, 409, 410, 412, 413, 415, 422, 428, 429 and 500 to 504. Any other
//! answers 502, so a redirect is neither followed nor passed, and an event
//! stream passes with 200 alone. A 204, a 304 and an answer to `HEAD` have no
//! body, whatever the plant sends: a browser would take it for the next
//! answer on the connection. The door's own answers are problems (RFC 9457), each
//! a [`Refusal`], which is also among the answer's extensions so that the
//! caller can count it.
//!
//! **Connections.** Each plant has a client of its own, so no connection is
//! shared between two plants, also where one proxy answers for both. At most
//! eight wait for a next request, each for [`Limits::spare`].
//!
//! # Streams
//!
//! Every [`Limits::check`] an open stream is judged anew, whether or not the
//! browser reads: it ends, and the plant's connection with it, unless the
//! session is live, the table served now gives the same registration for the
//! same request, the annex has the same address and key, and the person is
//! of the route's audience. The session is also asked before each event.
//!
//! A stream is passed as whole events, as soon as each is whole, so that the
//! door's own comments never land inside one. An unfinished event is
//! therefore held, up to [`Limits::event`]. One over that breaks the stream:
//! the door cannot hold more, and to pass the event in parts would leave it
//! with no place for a comment and no bound at all. The browser drops what
//! it had of the event and connects again with its `last-event-id`.
//!
//! # The files
//!
//! [`h_asset`] answers for the scripts, styles, fonts and images the pages
//! load, and [`h_ticket_asset`] for those of the ticket page alone, which is
//! all a host site serves. They are core routes open to all:
//! [`asset_routes`] and [`ticket_asset_routes`] name them, one for each path,
//! each to be bound to its handler. No other path is a file: nothing is read
//! from disk, and a path is only compared with the fixed list. The door's
//! rules above do not hold here. These are industry's answers:
//!
//! - a file named by the hash of its bytes is kept for a year
//!   (`public, max-age=31536000, immutable`), and goes out gzip to a browser
//!   that takes it, with `vary: accept-encoding`;
//! - any other, as a script under the plain name an import asks for, a font
//!   or the favicon, is `no-cache` with an `etag` of its bytes, and a 304
//!   while the browser holds them;
//! - each is `nosniff`, and has no header of [`Given`];
//! - a path that is no file, an old hash too, and any method but `GET`,
//!   `HEAD` too, get a plain 404 from the handlers. In a [`Site`] they have no
//!   route, so they go to [`Handlers::otherwise`];
//! - a [`Site`] answers 400 to every path that is not plain, as `//kit.js`,
//!   `/kit.js%00`, `/%zz` and `/.;/kit.js`, where industry refuses only dot
//!   segments, `%2f`, `%2e` and `%25` and leaves the rest to its gate or 404.

#![cfg(feature = "unstable-routes")]

mod door;
mod files;
pub mod gzip;
mod headers;
mod key;
pub mod modules;
mod plants;
mod problem;
mod sessions;
mod site;
mod stream;

pub use door::{Clock, Given, Limits};
use files::reply;
pub use files::{asset_routes, h_asset, h_ticket_asset, ticket_asset_routes};
pub use key::{DoorKey, ShortKey};
pub use plants::{BadOrigin, BadUrl, Plant, Plants};
pub use problem::Refusal;
pub use sessions::{Sessions, Unsure};
pub use site::{BadTable, Binds, Handlers, Site};
