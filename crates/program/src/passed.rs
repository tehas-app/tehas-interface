//! The limits on a call that is passed on to industry (32): how many are under
//! way, and how long each part of the answer may take (the plan's 2.7).
//! Nothing of an answer is kept here: it goes on as it comes.

use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use bytes::Bytes;
use hyper::body::Frame;
use tehas_interface_auth::places::Rule;
use tehas_interface_inside::BoxError;
use tokio::time::{Sleep, sleep, timeout};

use crate::leaving::Until;

/// The calls under way at once, each until its answer has ended. A factory's
/// dashboard asks for `/host/bridge.json` when its page opens and then once a
/// minute while it is seen, one call at a time, and a link to a ticket is one
/// more. So the 32 of one address are 32 people behind it who ask at the same
/// moment.
pub(crate) const PLACES: Rule = Rule::of(64, 16);

/// How long the head of the answer may take.
const HEAD_LIMIT: Duration = Duration::from_secs(45);
/// How long an answer may say nothing once it has begun.
const SILENCE: Duration = Duration::from_secs(60);

/// `answer`, or None when its head does not come in time.
pub(crate) async fn answered<T>(answer: impl Future<Output = T>) -> Option<T> {
    timeout(HEAD_LIMIT, answer).await.ok()
}

/// The body of an answer with the place of its call. It breaks off when it says
/// nothing for too long, while somebody waits to read it.
pub(crate) struct Held<B> {
    body: B,
    silent: Option<Pin<Box<Sleep>>>,
    _until: Until,
}

impl<B> Held<B> {
    pub(crate) fn new(body: B, until: Until) -> Held<B> {
        Held {
            body,
            silent: None,
            _until: until,
        }
    }
}

impl<B> hyper::body::Body for Held<B>
where
    B: hyper::body::Body<Data = Bytes> + Unpin,
    B::Error: Into<BoxError>,
{
    type Data = Bytes;
    type Error = BoxError;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, BoxError>>> {
        let this = self.get_mut();
        if let Poll::Ready(next) = Pin::new(&mut this.body).poll_frame(cx) {
            this.silent = None;
            return Poll::Ready(next.map(|frame| frame.map_err(Into::into)));
        }
        let silent = this.silent.get_or_insert_with(|| Box::pin(sleep(SILENCE)));
        match silent.as_mut().poll(cx) {
            Poll::Ready(()) => Poll::Ready(Some(Err("the answer fell silent".into()))),
            Poll::Pending => Poll::Pending,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::Extensions;
    use http_body_util::BodyExt;
    use tehas_interface_auth::places::{Places, Who};
    use tokio::sync::mpsc;
    use tokio::time::Instant;

    /// A body that says what it is told to, when it is.
    struct Told(mpsc::Receiver<Bytes>);

    impl hyper::body::Body for Told {
        type Data = Bytes;
        type Error = BoxError;

        fn poll_frame(
            mut self: Pin<&mut Self>,
            cx: &mut Context<'_>,
        ) -> Poll<Option<Result<Frame<Bytes>, BoxError>>> {
            let next = self.0.poll_recv(cx);
            next.map(|b| b.map(|b| Ok(Frame::data(b))))
        }
    }

    #[tokio::test(start_paused = true)]
    async fn an_answer_that_falls_silent_breaks_off_and_frees_its_place() {
        let places = Places::new(PLACES);
        let place = places.take(&Who::Unnamed).expect("a place");
        let (tell, told) = mpsc::channel(4);
        let mut held = Held::new(Told(told), Until::new(place, &Extensions::new()));
        for _ in 0..3 {
            let says = async {
                sleep(Duration::from_secs(59)).await;
                tell.send(Bytes::from_static(b"x")).await.expect("read");
            };
            let (next, ()) = tokio::join!(held.frame(), says);
            assert!(next.expect("a piece").is_ok());
        }
        // Nobody reads for a while: that is not the answer's silence.
        sleep(Duration::from_secs(300)).await;
        let began = Instant::now();
        assert!(held.frame().await.expect("an end").is_err());
        assert_eq!(began.elapsed(), Duration::from_secs(60));
        assert_eq!(places.taken(), 1);
        drop(held);
        assert_eq!(places.taken(), 0);
    }
}
