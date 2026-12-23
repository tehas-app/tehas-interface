//! A stream of industry's that a page's script follows, handed on event by
//! event as it came.

use std::pin::pin;
use std::sync::Arc;

use axum::body::Body;
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, HeaderValue};
use axum::response::Response;
use bytes::Bytes;
use futures_util::{Stream, StreamExt as _, stream};
use tokio::sync::mpsc;
use tokio::time::{Instant, timeout_at};

use tehas_interface_auth::Session;
use tehas_interface_inside::{Error as InsideError, Event, Events};

use super::{STREAM_TICK, Sse, event, watched};
use crate::reader::{May, may_read};
use crate::serve::State;

/// A stream of `factory`'s, for the person of `session` or for nobody. It ends
/// when industry's does, when the browser goes, and when the session or the
/// right to read is over ([`watched`]). When industry sends what cannot be
/// handed on, the last event is `failed` with the words `cut`: the page says
/// them and does not ask again.
pub(super) fn handed_on(
    state: &Arc<State>,
    factory: &str,
    session: Option<Session>,
    events: Events,
    cut: &'static str,
) -> Response {
    // One event waits at the most, as each may be large. None is left out.
    let (tx, rx) = mpsc::channel(1);
    let (state, factory) = (Arc::clone(state), factory.to_owned());
    tokio::spawn(async move {
        let seats = state.seats.as_ref();
        let over = || {
            let session = session.as_ref();
            seats.is_some_and(|seats| session.is_some_and(|session| !seats.alive(session)))
        };
        let shut = || async {
            seats.is_some() && may_read(&state, session.as_ref(), &factory).await != May::Read
        };
        watched(&tx, over, shut, pass_on(each(events), &tx, cut)).await;
    });
    let mut answer = Response::new(Body::new(Sse(rx)));
    let headers = answer.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("text/event-stream"));
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    answer
}

/// The events one by one, with what went wrong as the last.
fn each(events: Events) -> impl Stream<Item = Result<Event, InsideError>> {
    stream::unfold(events, |mut events| async move {
        let next = events.next().await.transpose()?;
        Some((next, events))
    })
}

/// Each event as it comes, and a comment when none has for a while.
async fn pass_on(
    events: impl Stream<Item = Result<Event, InsideError>>,
    tx: &mpsc::Sender<Bytes>,
    cut: &str,
) {
    let mut events = pin!(events);
    loop {
        let next = timeout_at(Instant::now() + STREAM_TICK, events.next()).await;
        let piece = match next {
            Err(_) => Bytes::from_static(b": keep\n\n"),
            Ok(Some(Ok(one))) => {
                let data = one.data.replace('\n', "\ndata: ");
                event(&one.event, one.id.as_deref(), &data)
            }
            Ok(None) => return,
            Ok(Some(Err(why))) => {
                if let Some(last) = last_word(&why, cut) {
                    let _ = tx.send(last).await;
                }
                return;
            }
        };
        if tx.send(piece).await.is_err() {
            return;
        }
    }
}

/// What the page is told of a stream that failed. One that broke off is asked
/// for again, so it is told nothing. An answer that cannot be read would be the
/// same the next time.
fn last_word(why: &InsideError, cut: &str) -> Option<Bytes> {
    let last = matches!(why, InsideError::Answer { .. });
    last.then(|| {
        event(
            "failed",
            None,
            &serde_json::json!({"error": cut, "last": true}),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the browser gets of one event and then `why`.
    async fn after_one(why: InsideError) -> Vec<Bytes> {
        let one = Event {
            id: None,
            event: "head".to_owned(),
            data: "1".to_owned(),
        };
        let (tx, mut rx) = mpsc::channel(8);
        pass_on(stream::iter([Ok(one), Err(why)]), &tx, "Too large.").await;
        drop(tx);
        let mut got = Vec::new();
        while let Some(piece) = rx.recv().await {
            got.push(piece);
        }
        got
    }

    #[tokio::test]
    async fn only_an_answer_that_cannot_be_read_has_a_last_word() {
        let head = "event: head\ndata: 1\n\n";
        let broke = InsideError::Quiet("the stream stopped".to_owned());
        assert_eq!(after_one(broke).await, [head]);
        let odd = InsideError::Answer {
            endpoint: "13 ticket events",
            why: "an event is too long".to_owned(),
        };
        let last = "event: failed\ndata: {\"error\":\"Too large.\",\"last\":true}\n\n";
        assert_eq!(after_one(odd).await, [head, last]);
    }
}
