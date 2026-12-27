//! The client of the internal API (N2a): what the program calls industry
//! with, over `ui.sock` (the design's 2). One call, one answer of
//! `crates/model` — both sides compile the same crate, so there is no
//! schema to keep beside it (the design's 2.2) — and the errors of the
//! design's 2.6: what passes to the page as a problem, what ends every
//! session, and what is the quiet of an industry that is not answering.
//!
//! Here are the reads, 1 to 17 (7 is unused), what a person presses, 18 and 20
//! to 24 (19 is unused), the people's calls, 25 to 29, the annexes, 30, the
//! byte-for-byte public family, 32, the calls of a framed annex view, 33, and
//! what a factory holds for a person, 34. [`CALLS`] lists them all. 31 is unused
//! too.
//!
//! Every call that is answered once has a time limit here, so that no caller
//! can forget it: ten seconds, five for the start of a sign-in (25) and for a
//! sign-out (28), 45 for the exchange (26) and for the relay (33), and a hundred
//! and fifty for a press (18, 20 to 24). A stream (4, 13, 15 and one of 33) has
//! it until its answer begins; the waiting on an open one is
//! the caller's. The public family (32) has none: the program gives the head
//! of its answer a time (the design's 2.7).

#![cfg(feature = "unstable-routes")]

use std::error::Error as StdError;
use std::pin::Pin;
use std::task::{Context, Poll};

use bytes::Bytes;

mod call;
mod calls;
mod client;
mod connect;
mod error;
mod live;
mod nobody;
mod people;
mod presses;
mod public;
mod relay;

/// The error a streamed body may report: the house's box, the one hyper
/// and its util carry everywhere, so a caller's body and ours need no
/// translation.
pub type BoxError = Box<dyn StdError + Send + Sync + 'static>;

/// The body a call leaves with: boxed bytes behind a box of `Send`
/// alone, so one client speaks for every body shape — the empty word of
/// a typed `GET` and the stream that [`live`] reads. A box of `Send`
/// and `Sync` — `http_body_util`'s `BoxBody` — would demand that every
/// caller's body be shareable between threads, and nothing here needs
/// that.
pub struct CallBody {
    body: Pin<Box<dyn hyper::body::Body<Data = Bytes, Error = BoxError> + Send + 'static>>,
}

impl CallBody {
    /// Box a streaming body whose error is the house's box.
    pub fn new<B>(body: B) -> CallBody
    where
        B: hyper::body::Body<Data = Bytes, Error = BoxError> + Send + 'static,
    {
        CallBody {
            body: Box::pin(body),
        }
    }
}

impl std::fmt::Debug for CallBody {
    /// A body says nothing of itself while it streams: the word that it
    /// is there is all a debug line can honestly hold.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CallBody(..)")
    }
}

impl hyper::body::Body for CallBody {
    type Data = Bytes;
    type Error = BoxError;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<hyper::body::Frame<Bytes>, BoxError>>> {
        self.get_mut().body.as_mut().poll_frame(cx)
    }
}

pub use crate::call::{Call, PersonHandle, Share};
pub use crate::calls::{CALLS, Endpoint};
pub use crate::client::{Inside, READ_CONNECTIONS, READ_FAILED, Start, UsageRead};
pub use crate::connect::UiConnector;
pub use crate::error::Error;
pub use crate::live::{Event, Events, Live};
pub use crate::people::{PeopleError, Reads, ReadsSaid, Refusal, SignedIn};
pub use crate::presses::{ACT_BODY_MAX, PRESS_BODY_MAX, PressAnswer, PressError};
pub use crate::public::is_host;
pub use crate::public::{
    ACCOUNT_HEADER, CALLER_HEADER, CALLER_WORD, LOGIN_HEADER, OTHER_PERSON_HEADER, PRESS_HEADER,
    PublicBody, PublicRequest, PublicResponse,
};
pub use crate::relay::{
    Ask, FACTORY_HEADER, FRAMED_HEADER, RELAY_CALL_MAX, RELAY_HEADER, RELAY_LIMIT, Relay,
    RelayError, Relayed, Word,
};
