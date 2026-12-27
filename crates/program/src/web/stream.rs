//! A stream of industry's that a page's script follows, handed on event by
//! event as it came.

use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, HeaderValue};
use axum::response::Response;
use bytes::Bytes;
use futures_util::{Stream, StreamExt as _, stream};
use tokio::sync::mpsc;
use tokio::time::{Instant, timeout, timeout_at};

use tehas_interface_auth::Session;
use tehas_interface_auth::places::Who;
use tehas_interface_inside::{Error as InsideError, Event, Events};

use super::data::as_written;
use super::{STREAM_TICK, Sse, event, person_of, watched};
use crate::door::{StreamPlace, no_stream};
use crate::looks::Asker;
use crate::reader::{May, may_read_on};
use crate::serve::{State, quiet_line};

/// What one page's stream has of its own.
pub(super) struct Rules {
    /// The last words, when industry sends what cannot be handed on. The page
    /// shows them.
    pub(super) cut: &'static str,
    /// How long industry has for its first event, when it says one at once. A
    /// stream with none by then is an industry that does not answer.
    pub(super) first_within: Option<Duration>,
}

/// The answer with the stream of `factory`'s that `opening` asks industry for,
/// for the person of `session` or for nobody. A refusal of industry's goes on as
/// it is written.
///
/// It has a place of the person's, or of the visitor `who`, before industry is
/// asked and until it has ended.
///
/// The stream ends when industry's does, when the browser goes, when the session
/// or the right to read is over ([`watched`]), and when the time of a visitor's
/// place is ([`in_place`]). When industry sends what
/// cannot be handed on, the last event is `failed` with the words of `rules` and
/// the mark `last`: the page says them and does not ask again. A `failed` of
/// industry's own has no such mark, and goes on like any event.
pub(super) async fn handed_on(
    state: &Arc<State>,
    factory: &str,
    session: Option<Session>,
    who: &Who,
    opening: impl Future<Output = Result<Events, InsideError>>,
    rules: Rules,
) -> Result<Response, InsideError> {
    let place = match state.door.stream(person_of(session.as_ref()), who) {
        Ok(place) => place,
        Err(full) => return Ok(no_stream(full, session.is_some())),
    };
    let mut events = match opening.await {
        Ok(events) => events,
        Err(why) => return as_written(Err(why)),
    };
    let first = match rules.first_within {
        None => None,
        Some(limit) => match timeout(limit, events.next()).await {
            Ok(Ok(Some(first))) => Some(Ok(first)),
            Ok(Err(why @ InsideError::Answer { .. })) => Some(Err(why)),
            _ => return Ok(quiet_line()),
        },
    };
    // One event waits at the most, as each may be large. None is left out.
    let (tx, rx) = mpsc::channel(1);
    let (state, factory) = (Arc::clone(state), factory.to_owned());
    let to_page = tx.clone();
    let sends = async move {
        let seats = state.seats.as_ref();
        let over = || {
            let session = session.as_ref();
            seats.is_some_and(|seats| session.is_some_and(|session| !seats.alive(session)))
        };
        let (me, on, of) = (&state, session.as_ref(), factory.as_str());
        let shut = |at| async move {
            me.seats.is_some() && may_read_on(me, on, of, at).await != May::Read
        };
        let asker = Asker::of(session.as_ref().map(|s| &s.person), Some(&factory));
        let all = stream::iter(first).chain(each(events));
        let sends = pass_on(all, &tx, &over, rules.cut);
        watched(state.looks.ticks(&asker), &tx, &over, shut, sends).await;
    };
    tokio::spawn(in_place(place, to_page, sends));
    let mut answer = Response::new(Body::new(Sse(rx)));
    let headers = answer.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("text/event-stream"));
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    Ok(answer)
}

/// Runs `sends`, what a stream sends to its page, until it is done or the time of
/// its `place` is over, and gives the place back. The page asks again by itself
/// after an end. The event `again` tells it that nothing is wrong, since it asks
/// less and less often after streams that ended and never said a thing.
pub(super) async fn in_place(
    place: StreamPlace,
    to_page: mpsc::Sender<Bytes>,
    sends: impl Future<Output = ()>,
) {
    tokio::select! {
        biased;
        () = sends => {}
        () = place.is_over() => {
            let last = to_page.send(event("again", None, &"{}"));
            // A page that reads nothing just now goes without it.
            let _ = timeout(Duration::from_secs(1), last).await;
        }
    }
}

/// The events one by one, with what went wrong as the last.
fn each(events: Events) -> impl Stream<Item = Result<Event, InsideError>> {
    stream::unfold(events, |mut events| async move {
        let next = events.next().await.transpose()?;
        Some((next, events))
    })
}

/// Each event as it comes, and a comment when none has for a while. The session
/// is looked at before each of them, the first too.
async fn pass_on(
    events: impl Stream<Item = Result<Event, InsideError>>,
    tx: &mpsc::Sender<Bytes>,
    over: &impl Fn() -> bool,
    cut: &str,
) {
    let mut events = pin!(events);
    loop {
        let next = timeout_at(Instant::now() + STREAM_TICK, events.next()).await;
        let (piece, last) = match next {
            // So that no proxy closes it.
            Err(_) => (Bytes::from_static(b": keep\n\n"), false),
            Ok(Some(Ok(one))) => {
                let data = one.data.replace('\n', "\ndata: ");
                (event(&one.event, one.id.as_deref(), &data), false)
            }
            Ok(Some(Err(why))) => match last_word(&why, cut) {
                Some(last) => (last, true),
                None => return,
            },
            Ok(None) => return,
        };
        if over() || tx.send(piece).await.is_err() || last {
            return;
        }
    }
}

/// What the page is told of a stream that failed. One that broke off is asked
/// for again, so it is told nothing. An answer that cannot be read would be the
/// same the next time.
pub(super) fn last_word(why: &InsideError, cut: &str) -> Option<Bytes> {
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
        let events = stream::iter([Ok(one), Err(why)]);
        pass_on(events, &tx, &|| false, "Too large.").await;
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
