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
//!
//! **The signature** is `x-industry-door: t=<unix>,sig=<hex>`, the
//! HMAC-SHA256, in lower case hex, of four lines joined by `\n` with none at
//! the end: the method, the path as the plant gets it with its `?query` when
//! there is one, `t`, and the login. The key is HKDF-SHA256 of the annex key
//! with no salt and the info `door`, 32 bytes. The plant refuses a `t` more
//! than 60 s old.
//!
//! The body is not signed. So who can read the traffic between the door and
//! the plant, and reach the plant, can within those 60 s send the same
//! method, path and query again as the same person, with another body. The
//! way to the plant is kept private by the connector industry hands in: TLS,
//! or plain http to a local address alone.
//!
//! What a person gets back: the plant's status, body and headers, without
//! `set-cookie`, the hop-by-hop headers and those that speak for the whole
//! site, and with the site's own on top. Only `application/json`,
//! `application/problem+json` and, on a route registered as a stream,
//! `text/event-stream` pass. A redirect is neither followed nor passed. The
//! door's own answers are problems (RFC 9457), each a [`Refusal`], which is
//! also among the answer's extensions so that the caller can count it.
//!
//! A stream is passed as whole events, as soon as each is whole, so that the
//! door's own comments never land inside one. An unfinished event is
//! therefore held, up to [`Limits::event`]. One over that breaks the stream:
//! the door cannot hold more, and to pass the event in parts would leave it
//! with no place for a comment and no bound at all. The browser drops what
//! it had of the event and connects again with its `last-event-id`.

#![cfg(feature = "unstable-routes")]

mod door;
mod headers;
mod key;
mod plants;
mod problem;
mod sessions;
mod site;
mod stream;

pub use door::{Clock, Given, Limits};
pub use key::{DoorKey, ShortKey};
pub use plants::{BadUrl, Plant, Plants};
pub use problem::Refusal;
pub use sessions::{Sessions, Unsure};
pub use site::{BadTable, Binds, Handlers, Site};
