//! The time the body of a request has to arrive. A framed view's call may bring
//! megabytes, so a slow line has minutes for it, as long as something comes, and
//! one that has stopped is given up soon. A press is small and says itself how
//! long it has in all ([`press`](crate::web::press)).

use std::pin::pin;
use std::time::Duration;

use axum::body::Body;
use axum::http::HeaderValue;
use axum::http::header::{CONNECTION, CONTENT_LENGTH, HeaderMap};
use axum::response::Response;
use bytes::Bytes;
use http_body_util::{BodyExt, LengthLimitError, Limited};
use hyper::body::Body as _;
use tokio::time::{Instant, timeout_at};

/// How long a body may rest between two pieces.
const REST: Duration = Duration::from_secs(30);
/// How long that of a framed view's call may take in all.
pub(crate) const WHOLE: Duration = Duration::from_secs(10 * 60);

/// Why a body is not there whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unread {
    TooLong,
    /// It rested too long, or took too long in all ([`closing`]).
    Late,
    Broken,
}

/// The clock of one body.
pub(crate) struct Clock(Instant);

impl Clock {
    /// A body that has `time` from now on.
    pub(crate) fn begin(time: Duration) -> Clock {
        Clock(Instant::now() + time)
    }

    /// The `next` piece, or None when it is late.
    pub(crate) async fn piece<T>(&self, next: impl Future<Output = T>) -> Option<T> {
        let end = self.0.min(Instant::now() + REST);
        timeout_at(end, next).await.ok()
    }
}

/// The whole `body` of a request with `headers`, of `max` bytes at the most, which
/// has `time` to be here. One that names more bytes is not waited for.
///
/// Its pieces are put together as they come, so many small ones take no more than
/// a few large ones: twice `max` for a moment, and `max` once it is there.
pub(crate) async fn whole(
    headers: &HeaderMap,
    body: Body,
    max: usize,
    time: Duration,
) -> Result<Bytes, Unread> {
    let named = headers.get(CONTENT_LENGTH).and_then(|v| v.to_str().ok());
    let named = named.and_then(|v| v.parse::<u64>().ok());
    if named.is_some_and(|n| n > max as u64) {
        return Err(Unread::TooLong);
    }
    let clock = Clock::begin(time);
    let mut body = pin!(Limited::new(body, max));
    let mut read = Vec::new();
    loop {
        let frame = match clock.piece(body.frame()).await {
            None => return Err(Unread::Late),
            Some(None) => return Ok(read.into()),
            Some(Some(Ok(frame))) => frame,
            Some(Some(Err(e))) if e.is::<LengthLimitError>() => return Err(Unread::TooLong),
            Some(Some(Err(_))) => return Err(Unread::Broken),
        };
        let Ok(piece) = frame.into_data() else {
            continue;
        };
        if read.is_empty() && body.is_end_stream() {
            return Ok(piece);
        }
        if read.capacity() - read.len() < piece.len() {
            let to = (2 * read.capacity()).max(read.len() + piece.len());
            read.reserve_exact(to.min(max) - read.len());
        }
        read.extend_from_slice(&piece);
    }
}

/// `answer` to a request whose body is late. It is the last on its connection, so
/// what still comes of the body is never read as a request.
///
/// Its status is never a 408: after that a browser may send the request again by
/// itself.
pub(crate) fn closing(mut answer: Response) -> Response {
    let close = HeaderValue::from_static("close");
    answer.headers_mut().insert(CONNECTION, close);
    answer
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;

    use hyper::body::Frame;
    use tokio::sync::mpsc;
    use tokio::time::sleep;

    use super::*;

    /// A body of the pieces that are sent to it.
    struct Pieces(mpsc::Receiver<Bytes>);

    impl hyper::body::Body for Pieces {
        type Data = Bytes;
        type Error = Infallible;

        fn poll_frame(
            mut self: std::pin::Pin<&mut Self>,
            cx: &mut std::task::Context<'_>,
        ) -> std::task::Poll<Option<Result<Frame<Bytes>, Infallible>>> {
            let next = self.0.poll_recv(cx);
            next.map(|b| b.map(|b| Ok(Frame::data(b))))
        }
    }

    /// What comes of a body with a byte `each` so often, `many` times, and then
    /// its end, and after how many seconds.
    async fn dripping(each: u64, many: usize) -> (Result<usize, Unread>, u64) {
        let (tell, told) = mpsc::channel(1);
        let begun = Instant::now();
        let sends = async move {
            for _ in 0..many {
                sleep(Duration::from_secs(each)).await;
                if tell.send(Bytes::from_static(b"x")).await.is_err() {
                    return;
                }
            }
        };
        let headers = HeaderMap::new();
        let read = async {
            let got = whole(&headers, Body::new(Pieces(told)), 1000, WHOLE).await;
            (got.map(|b| b.len()), begun.elapsed().as_secs())
        };
        tokio::join!(read, sends).0
    }

    #[tokio::test(start_paused = true)]
    async fn a_body_may_rest_for_30_seconds_and_take_ten_minutes() {
        assert_eq!(dripping(29, 20).await, (Ok(20), 580));
        assert_eq!(dripping(31, 20).await, (Err(Unread::Late), 30));
        assert_eq!(dripping(29, 30).await, (Err(Unread::Late), 600));
    }

    /// Small pieces cost no more than their bytes, and the most is exact.
    #[tokio::test]
    async fn a_body_ends_at_its_most_in_however_many_pieces() {
        for (long, max) in [(1000, 1000), (1001, 1000), (0, 1000)] {
            let (tell, told) = mpsc::channel(2000);
            for _ in 0..long {
                tell.try_send(Bytes::from_static(b"x")).expect("room");
            }
            drop(tell);
            let got = whole(&HeaderMap::new(), Body::new(Pieces(told)), max, WHOLE).await;
            match got {
                Ok(body) => {
                    assert_eq!(body.len(), long);
                    let held = Vec::from(body).capacity();
                    assert!(held <= max, "{held} bytes held");
                }
                Err(why) => assert_eq!((why, long > max), (Unread::TooLong, true)),
            }
        }
    }
}
