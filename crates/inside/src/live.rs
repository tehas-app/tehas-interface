//! `GET live` as it arrives: a `text/event-stream` taken event by event,
//! as the design's 2.2 asks — "passed event by event", not buffered whole,
//! so a line of the gate's `live --json` reaches the page the second it
//! is written. A comment line (`:`) is a keep-alive and no event; the
//! `last-event-id` the browser sent rode on the request (the design's
//! 2.2), and the ids here are what its next replay asks from.

use std::collections::VecDeque;

use http_body_util::BodyExt;
use hyper::body::Incoming;
use tehas_interface_model::usage;

use crate::CallBody;
use crate::error::Error;

/// One event of a stream, as the framing wrote it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    /// The `id:` of the event, if it had one: what a browser would send
    /// back as `last-event-id` to replay from here.
    pub id: Option<String>,
    /// The `event:` name; `message` when the frame named none, as the
    /// event-stream rules read it.
    pub event: String,
    /// The `data:` of the event, its `data:` lines joined with a newline.
    /// For this stream, one line: a line of the gate's `live --json`.
    pub data: String,
}

impl Event {
    /// The event's data as the model it carries: a line of the gate's
    /// `live --json`, or why it is not one (the rule of
    /// `usage::read_live`, the same one the pages read with).
    pub fn line(&self) -> Result<usage::LiveLine, String> {
        usage::read_live(&self.data)
    }
}

/// A live stream taken from the socket: the events read so far, and the
/// reader that reads the next. The waiting on it is the caller's, as for
/// every stream (the design's 2.2, and the door's 15 s rule beside it).
#[derive(Debug)]
pub struct Live {
    /// Boxed, so the parser reads a socket's `Incoming` and a test's
    /// hand-built body by the same code, frame by frame.
    body: CallBody,
    /// The bytes read and not yet framed.
    pending: Vec<u8>,
    /// The field lines of the event being read, until its blank line.
    lines: Vec<Vec<u8>>,
    /// The events framed and not yet taken.
    ready: VecDeque<Event>,
    ended: bool,
    /// Whether an event with no blank line after it is dropped at the end
    /// of the stream.
    whole_only: bool,
}

impl Live {
    pub(crate) fn new(body: Incoming) -> Live {
        Live::from_boxed(CallBody::new(
            body.map_err(box_it as fn(hyper::Error) -> crate::BoxError),
        ))
    }

    fn from_boxed(body: CallBody) -> Live {
        Live {
            body,
            pending: Vec::new(),
            lines: Vec::new(),
            ready: VecDeque::new(),
            ended: false,
            whole_only: false,
        }
    }

    /// The next event, or None when the stream ended. A stream that dies
    /// mid-event is quiet, as every unanswer is (the design's 2.6): the
    /// page draws what it had, plain.
    pub async fn next(&mut self) -> Result<Option<Event>, Error> {
        loop {
            if let Some(event) = self.ready.pop_front() {
                return Ok(Some(event));
            }
            if self.ended && self.whole_only {
                return Ok(None);
            }
            if self.ended {
                // A final event with no blank line after it — the stream
                // ended where a word ended, and the words stand: the last
                // partial line joins its event before it is taken. The
                // spec discards an unterminated event instead; the
                // consequence of choosing the words is that a death
                // mid-frame surfaces as the page's parse line and not as
                // quiet, which is the reading to settle before N3a.
                if !self.pending.is_empty() {
                    let mut line = std::mem::take(&mut self.pending);
                    if line.last() == Some(&b'\r') {
                        line.pop();
                    }
                    if !line.is_empty() {
                        self.lines.push(line);
                    }
                }
                return Ok(self.take());
            }
            match self.body.frame().await {
                Some(Ok(frame)) => {
                    // A trailers frame carries no bytes and no word of the
                    // stream: past it, the end will come by itself.
                    if let Some(chunk) = frame.data_ref() {
                        self.pending.extend_from_slice(chunk);
                    }
                    self.frame_ready();
                }
                Some(Err(e)) => {
                    self.ended = true;
                    return Err(Error::Quiet(format!("the stream stopped: {e}")));
                }
                None => self.ended = true,
            }
        }
    }

    /// Frame whole events out of the bytes read, keeping the partial last
    /// line for the next chunk. Lines end at LF; a CR before it is not
    /// part of the line, as the event-stream rules read both spellings.
    fn frame_ready(&mut self) {
        while let Some(at) = self.pending.iter().position(|b| *b == b'\n') {
            let mut line = self.pending.drain(..=at).collect::<Vec<u8>>();
            line.pop(); // the LF
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            if line.is_empty() {
                if let Some(event) = self.take() {
                    self.ready.push_back(event);
                }
            } else {
                self.lines.push(line);
            }
        }
    }

    /// The event the lines so far make, if they make one: field lines
    /// `id:`, `event:` and `data:`; a comment line and a `retry:` line
    /// carry no event of their own.
    fn take(&mut self) -> Option<Event> {
        if self.lines.is_empty() {
            return None;
        }
        let lines = std::mem::take(&mut self.lines);
        let mut id = None;
        let mut event = None;
        let mut data: Vec<String> = Vec::new();
        for line in lines {
            if line.starts_with(b":") {
                continue; // a comment: a keep-alive, or a word for people
            }
            let (field, value) = match line.iter().position(|b| *b == b':') {
                Some(at) => {
                    let (field, rest) = line.split_at(at);
                    let value = &rest[1..];
                    (field, value.strip_prefix(b" ").unwrap_or(value))
                }
                None => (line.as_slice(), &[] as &[u8]),
            };
            match field {
                b"id" => id = Some(String::from_utf8_lossy(value).into_owned()),
                b"event" => event = Some(String::from_utf8_lossy(value).into_owned()),
                b"data" => data.push(String::from_utf8_lossy(value).into_owned()),
                _ => {} // a field this reader knows nothing of: past it
            }
        }
        if data.is_empty() && event.is_none() {
            // Two deviations from the event-stream spec, both deliberate
            // against industry's writer, and worth revisiting before the
            // door of N3a reads this:
            //  - a block that dispatches nothing also drops the id it
            //    may have carried; an EventSource would remember it, but
            //    this reader keeps no last-event-id of its own — the
            //    caller follows the events it is handed, so a lone id
            //    has nowhere to be kept for (industry frames data on
            //    every event, and the fake never sends a lone id);
            //  - the block below, a name and no data, dispatches an
            //    event of empty data where the spec discards it: a tick
            //    the page asked for is shown as a tick, not swallowed.
            return None; // retry, comment or a field of no use: no event
        }
        Some(Event {
            id,
            event: event.unwrap_or_else(|| "message".to_owned()),
            data: data.join("\n"),
        })
    }
}

/// A stream of the chat's or of a ticket's, event by event (endpoints 13
/// and 15). What the events say is for the page's script, so they go on as
/// they came. Two things differ from [`Live`], since the next stream starts
/// from the last id:
///
/// - an event the stream broke off in is not handed on. Its id would tell
///   industry that the page has it, and the rest of it would never come;
/// - the last id is kept.
#[derive(Debug)]
pub struct Events {
    live: Live,
    last_id: Option<String>,
}

impl Events {
    pub(crate) fn new(body: Incoming, last_event_id: Option<&str>) -> Events {
        Events {
            live: Live {
                whole_only: true,
                ..Live::new(body)
            },
            last_id: last_event_id.filter(|id| !id.is_empty()).map(str::to_owned),
        }
    }

    /// The next event, None when the stream ended, or quiet when it broke.
    pub async fn next(&mut self) -> Result<Option<Event>, Error> {
        let event = self.live.next().await?;
        if let Some(id) = event.as_ref().and_then(|e| e.id.as_ref()) {
            self.last_id = Some(id.clone());
        }
        Ok(event)
    }

    /// The id of the last event handed on that had one, or the one the
    /// stream was opened with: the `last-event-id` the next stream goes on
    /// from.
    pub fn last_id(&self) -> Option<&str> {
        self.last_id.as_deref()
    }
}

/// The frame error of an `Incoming` into the house's box: a stream that
/// breaks off is quiet words (the design's 2.6), and the box is what
/// such words travel in — the same box every body of this crate uses.
fn box_it(e: hyper::Error) -> crate::BoxError {
    Box::new(e)
}

#[cfg(test)]
mod the_parser {
    //! The parser's own laws, over a hand-built body: the fake can only
    //! write the framing industry's writer uses — LF lines, one whole
    //! answer — while the rules below are the ones the reader claims,
    //! including the spellings the socket will not show it on the day
    //! (CRLF, a frame that ends mid-line, an end mid-event).

    use super::*;
    use bytes::Bytes;
    use std::pin::Pin;
    use std::task::{Context, Poll};

    /// A body of hand-written frames: what the socket's `Incoming` is
    /// for a live call, this is for the parser — the frames split where
    /// the test says, not where the kernel happened to.
    struct Chunks {
        parts: VecDeque<Bytes>,
    }

    impl hyper::body::Body for Chunks {
        type Data = Bytes;
        type Error = crate::BoxError;

        fn poll_frame(
            self: Pin<&mut Self>,
            _cx: &mut Context<'_>,
        ) -> Poll<Option<Result<hyper::body::Frame<Bytes>, crate::BoxError>>> {
            match self.get_mut().parts.pop_front() {
                Some(chunk) => Poll::Ready(Some(Ok(hyper::body::Frame::data(chunk)))),
                None => Poll::Ready(None),
            }
        }
    }

    async fn read_all(parts: &[&str]) -> Vec<Event> {
        let mut live = Live::from_boxed(CallBody::new(Chunks {
            parts: parts.iter().map(|p| Bytes::from(p.to_string())).collect(),
        }));
        let mut events = Vec::new();
        while let Some(event) = live.next().await.expect("no break") {
            events.push(event);
        }
        events
    }

    #[tokio::test]
    async fn the_crlf_framing_reads_the_same_as_the_lf_one() {
        // The rules allow both line endings; the reader strips a CR
        // before the LF (std5 R6's odd shape, here at the parser).
        let events = read_all(&["id: 1\r\nevent: tick\r\ndata: one\r\ndata: two\r\n\r\n"]).await;
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].id.as_deref(), Some("1"));
        assert_eq!(events[0].event, "tick");
        assert_eq!(events[0].data, "one\ntwo", "data lines join with a newline");
    }

    #[tokio::test]
    async fn a_frame_split_mid_line_is_still_one_event() {
        let events = read_all(&["data: hel", "lo\n", "\n"]).await;
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].data, "hello", "the line was joined across frames");
    }

    #[tokio::test]
    async fn a_crlf_line_may_split_between_the_cr_and_the_lf() {
        let events = read_all(&["id: 7\r", "\ndata: a\r\n", "\r\n"]).await;
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].id.as_deref(), Some("7"));
        assert_eq!(events[0].data, "a");
    }

    #[tokio::test]
    async fn a_stream_of_comments_is_no_events() {
        // Keep-alives, and words for people: framed, and none of them
        // an event — including the one left at the end of the stream.
        let events = read_all(&[": keep-alive\n", ": another\n\n", ": tail\n"]).await;
        assert!(events.is_empty(), "comments dispatch nothing: {events:?}");
    }

    #[tokio::test]
    async fn an_eof_mid_event_lets_the_words_stand() {
        // The deviation above, pinned: the whole event and the half one
        // both come out; the page reads the half as its own parse line.
        let events = read_all(&["data: whole\n\ndata: half"]).await;
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].data, "whole");
        assert_eq!(events[1].data, "half");
    }

    #[tokio::test]
    async fn a_lone_named_event_is_answered_empty() {
        let events = read_all(&["event: tick\n\n"]).await;
        assert_eq!(events.len(), 1, "a tick is shown as a tick");
        assert_eq!(events[0].event, "tick");
        assert_eq!(events[0].data, "");
    }

    #[tokio::test]
    async fn an_id_without_data_carries_no_event() {
        let events = read_all(&["id: 9\n\n", "data: x\n\n"]).await;
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].data, "x");
        assert_eq!(
            events[0].id, None,
            "a lone id dispatches nothing, and has nowhere kept for it"
        );
    }

    #[tokio::test]
    async fn a_field_unknown_to_the_reader_is_walked_past() {
        let events = read_all(&["what: ever\ndata: y\n\n"]).await;
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].data, "y");
    }
}
