//! A place that is kept until the answer it was taken for has left (the plan's
//! 2.7).
//!
//! The end of a body is not that moment: a body of one piece is handed to the
//! connection whole, and is gone before any of it is written. So a place goes
//! from the body to [`Leaving`], which the connection clears once all is written,
//! and which ends with the connection.

use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};

use axum::body::Body;
use axum::http::Extensions;
use axum::response::Response;
use bytes::Bytes;
use hyper::body::{Body as _, Frame, SizeHint};
use tehas_interface_auth::places::Place;

/// On an answer to somebody signed in: their connection may go on after it.
#[derive(Clone, Copy)]
pub(crate) struct Stays;

/// The places of one connection's answers that are written now.
#[derive(Clone, Default)]
pub(crate) struct Leaving(Arc<Mutex<Vec<Place>>>);

impl Leaving {
    fn keep(&self, place: Place) {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        held.push(place);
    }

    /// All is written.
    pub(crate) fn clear(&self) {
        let held = std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner));
        // Whoever waits for one is woken with nothing locked here.
        drop(held);
    }
}

/// A place with the body of its answer. When the body ends it goes on to the
/// connection the request came on.
pub(crate) struct Until {
    place: Option<Place>,
    leaving: Option<Leaving>,
}

impl Until {
    /// `place`, for the request with these `extensions`.
    pub(crate) fn new(place: Place, extensions: &Extensions) -> Until {
        Until {
            place: Some(place),
            leaving: extensions.get().cloned(),
        }
    }

    /// Gives the place back now, however long the answer takes to leave.
    pub(crate) fn free(mut self) {
        self.place = None;
    }
}

impl Drop for Until {
    fn drop(&mut self) {
        if let (Some(place), Some(leaving)) = (self.place.take(), &self.leaving) {
            leaving.keep(place);
        }
    }
}

/// `answer`, which keeps the place of `until` until it has left.
pub(crate) fn held(answer: Response, until: Until) -> Response {
    answer.map(|body| {
        Body::new(Kept {
            body,
            _until: until,
        })
    })
}

/// Whether `answer` is larger than what the system keeps of it. A smaller one is
/// written at once, and then holds nothing here.
pub(crate) fn is_large(answer: &Response) -> bool {
    let most = answer.body().size_hint().upper();
    most.is_none_or(|most| most > crate::listen::SEND_BUFFER as u64)
}

struct Kept {
    body: Body,
    _until: Until,
}

impl hyper::body::Body for Kept {
    type Data = Bytes;
    type Error = axum::Error;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, axum::Error>>> {
        Pin::new(&mut self.get_mut().body).poll_frame(cx)
    }

    fn is_end_stream(&self) -> bool {
        self.body.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.body.size_hint()
    }
}

#[cfg(test)]
mod tests {
    use tehas_interface_auth::places::{Places, Rule, Who};

    use super::*;

    #[test]
    fn a_place_goes_to_the_connection_unless_it_is_freed() {
        let places = Places::new(Rule::of(8, 8));
        let leaving = Leaving::default();
        let mut extensions = Extensions::new();
        extensions.insert(leaving.clone());
        let until = || Until::new(places.take(&Who::Unnamed).expect("a place"), &extensions);
        drop(until());
        assert_eq!(places.taken(), 1);
        until().free();
        assert_eq!(places.taken(), 1);
        leaving.clear();
        assert_eq!(places.taken(), 0);
    }

    /// One that does not say its length may be of any.
    #[test]
    fn an_answer_is_large_above_what_the_system_keeps() {
        let of = |bytes| Response::new(Body::from(vec![0; bytes]));
        let most = 65_536;
        assert!(!is_large(&of(most)), "what the system keeps whole is large");
        assert!(
            is_large(&of(most + 1)),
            "one byte more than it keeps is small"
        );
        let pieces = futures_util::stream::iter([Ok::<_, axum::Error>(Bytes::new())]);
        let unnamed = Response::new(Body::from_stream(pieces));
        assert!(is_large(&unnamed), "an answer of no named length is small");
    }
}
