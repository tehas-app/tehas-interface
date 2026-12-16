//! The client of the internal API (N2a): what the program calls industry
//! with, over `ui.sock` (the design's 2). One call, one answer of
//! `crates/model` — both sides compile the same crate, so there is no
//! schema to keep beside it (the design's 2.2) — and the errors of the
//! design's 2.6: what passes to the page as a problem, what ends every
//! session, and what is the quiet of an industry that is not answering.
//!
//! Here are the endpoints ticket #105 takes: 1 to 8, 30 and 32 — the
//! start, the public documents, the reads the pages are drawn from, the
//! annexes, and the byte-for-byte public family. Endpoints 9 to 29 and 31,
//! with the person, the window, the streamed bodies and the second of the
//! replayed streams, come with N2b.
//!
//! The client holds no clock: the waiting on a call, as on a stream, is
//! the caller's — the program holds the request to the caps and the
//! arrival time of the design's 2.2, and the fake's tests wrap their own
//! timeout around a call that must be answered or not.

#![cfg(feature = "unstable-routes")]

use std::error::Error as StdError;
use std::pin::Pin;
use std::task::{Context, Poll};

use bytes::Bytes;

mod call;
mod client;
mod connect;
mod error;
mod live;
mod public;

/// The error a streamed body may report: the house's box, the one hyper
/// and its util carry everywhere, so a caller's body and ours need no
/// translation.
pub type BoxError = Box<dyn StdError + Send + Sync + 'static>;

/// The body a call leaves with: boxed bytes behind a box of `Send`
/// alone, so one client speaks for every body shape — the empty word of
/// a typed `GET` and the streamed attachments of a public call (the
/// design's 2.2: bodies are streamed, not buffered). A box of `Send`
/// and `Sync` — `http_body_util`'s `BoxBody` — would demand that every
/// caller's body be shareable between threads; the program's own is not:
/// `axum`'s body boxes its inner only behind `Send`, and the pass-through
/// of N8 carries such a body to the client untouched, which needs no
/// more than this.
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

pub use crate::call::Call;
pub use crate::client::Inside;
pub use crate::connect::UiConnector;
pub use crate::error::Error;
pub use crate::live::{Event, Live};
pub use crate::public::{PublicBody, PublicRequest, PublicResponse};
