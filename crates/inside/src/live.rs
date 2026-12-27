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
use crate::nobody;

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

/// The most bytes of one event, its id, its name and its data together, and of
/// one line of a stream. A stream that has more ends there, so one event cannot
/// take all the memory.
const EVENT_MAX: usize = 8 << 20;

/// The room for bytes not yet framed that a stream keeps. What a long line
/// needed past it is given back once the line is read.
const ROOM: usize = 64 << 10;

/// An event past [`EVENT_MAX`].
#[derive(Debug)]
struct TooLong;

/// What the lines so far say of the event being read.
#[derive(Debug, Default)]
struct Fields {
    id: Option<String>,
    event: Option<String>,
    /// The `data:` lines, joined with a newline.
    data: Option<String>,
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
    /// How many of them were looked at and hold no line's end.
    searched: usize,
    /// The event being read, until its blank line.
    event: Fields,
    /// The events framed and not yet taken.
    ready: VecDeque<Event>,
    ended: bool,
    /// Whether it ended for [`TooLong`], and that is still to be said.
    too_long: bool,
    /// Whether an event with no blank line after it is dropped at the end
    /// of the stream.
    whole_only: bool,
    /// Whether it was opened for nobody, who gets of an event what
    /// [`nobody::event`] says.
    for_nobody: bool,
}

impl Live {
    /// The seconds, for a person or `for_nobody`.
    pub(crate) fn seconds(body: Incoming, for_nobody: bool) -> Live {
        Live {
            for_nobody,
            ..Live::new(body)
        }
    }

    pub(crate) fn new(body: Incoming) -> Live {
        Live::from_boxed(CallBody::new(
            body.map_err(box_it as fn(hyper::Error) -> crate::BoxError),
        ))
    }

    fn from_boxed(body: CallBody) -> Live {
        Live {
            body,
            pending: Vec::new(),
            searched: 0,
            event: Fields::default(),
            ready: VecDeque::new(),
            ended: false,
            too_long: false,
            whole_only: false,
            for_nobody: false,
        }
    }

    /// The next event, or None when the stream ended. A stream that dies
    /// mid-event is quiet, as every unanswer is (the design's 2.6): the
    /// page draws what it had, plain.
    pub async fn next(&mut self) -> Result<Option<Event>, Error> {
        let said = self.read_next().await?;
        Ok(match self.for_nobody {
            true => said.map(nobody::event),
            false => said,
        })
    }

    async fn read_next(&mut self) -> Result<Option<Event>, Error> {
        loop {
            if let Some(event) = self.ready.pop_front() {
                return Ok(Some(event));
            }
            if std::mem::take(&mut self.too_long) {
                let most = EVENT_MAX >> 20;
                let why = format!("an event of the stream is over {most} MiB");
                // The same event would come again, so this is no quiet.
                let endpoint = "the live stream";
                return Err(Error::Answer { endpoint, why });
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
                let line = std::mem::take(&mut self.pending);
                if !matches!(line.as_slice(), b"" | b"\r") && self.read_line(&line).is_err() {
                    self.cut();
                    continue;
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
                    if self.frame_ready().is_err() {
                        self.cut();
                    }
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
    /// part of the line, as the event-stream rules read both spellings. Each
    /// byte is looked at once, however many chunks a line comes in.
    fn frame_ready(&mut self) -> Result<(), TooLong> {
        let pending = std::mem::take(&mut self.pending);
        let (mut line, mut from) = (0, self.searched);
        while let Some(more) = pending[from..].iter().position(|b| *b == b'\n') {
            let end = from + more;
            self.read_line(&pending[line..end])?;
            line = end + 1;
            from = line;
        }
        self.pending = pending;
        self.pending.drain(..line);
        self.searched = self.pending.len();
        if self.searched < self.pending.capacity() / 4 {
            self.pending.shrink_to(ROOM);
        }
        // A last CR may be half of the line's end.
        let open = self.pending.strip_suffix(b"\r").unwrap_or(&self.pending);
        if open.len() > EVENT_MAX {
            return Err(TooLong);
        }
        Ok(())
    }

    /// One line, without its LF. A blank one ends the event.
    fn read_line(&mut self, line: &[u8]) -> Result<(), TooLong> {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if line.len() > EVENT_MAX {
            return Err(TooLong);
        }
        if line.is_empty() {
            let event = self.take();
            self.ready.extend(event);
            return Ok(());
        }
        let (field, value) = match line.iter().position(|b| *b == b':') {
            Some(at) => {
                let value = &line[at + 1..];
                (&line[..at], value.strip_prefix(b" ").unwrap_or(value))
            }
            None => (line, &[] as &[u8]),
        };
        // A comment, `retry:` or a field this reader knows nothing of keeps
        // nothing: a comment is a keep-alive, or a word for people.
        let value = || String::from_utf8_lossy(value);
        match field {
            b"id" => self.event.id = Some(value().into_owned()),
            b"event" => self.event.event = Some(value().into_owned()),
            b"data" => match &mut self.event.data {
                Some(data) => {
                    data.push('\n');
                    data.push_str(&value());
                }
                none => *none = Some(value().into_owned()),
            },
            _ => {}
        }
        let Fields { id, event, data } = &self.event;
        let length: usize = [id, event, data]
            .into_iter()
            .flatten()
            .map(String::len)
            .sum();
        if length > EVENT_MAX {
            return Err(TooLong);
        }
        Ok(())
    }

    /// The event the fields so far make, if they make one.
    fn take(&mut self) -> Option<Event> {
        let Fields { id, event, data } = std::mem::take(&mut self.event);
        if data.is_none() && event.is_none() {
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
            data: data.unwrap_or_default(),
        })
    }

    /// The end of a stream whose event is too long, with nothing kept of it.
    /// The whole events before it are still handed on first.
    fn cut(&mut self) {
        self.ended = true;
        self.too_long = true;
        self.pending = Vec::new();
        self.event = Fields::default();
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
        /// Whether it stays open after them.
        open: bool,
    }

    impl hyper::body::Body for Chunks {
        type Data = Bytes;
        type Error = crate::BoxError;

        fn poll_frame(
            mut self: Pin<&mut Self>,
            _cx: &mut Context<'_>,
        ) -> Poll<Option<Result<hyper::body::Frame<Bytes>, crate::BoxError>>> {
            match self.as_mut().get_mut().parts.pop_front() {
                Some(chunk) => Poll::Ready(Some(Ok(hyper::body::Frame::data(chunk)))),
                None if self.open => Poll::Pending,
                None => Poll::Ready(None),
            }
        }
    }

    async fn read_all(parts: &[&str]) -> Vec<Event> {
        let mut live = Live::from_boxed(CallBody::new(Chunks {
            parts: parts.iter().map(|p| Bytes::from(p.to_string())).collect(),
            open: false,
        }));
        let mut events = Vec::new();
        while let Some(event) = live.next().await.expect("no break") {
            events.push(event);
        }
        events
    }

    fn chunks(bytes: &[u8], size: usize) -> Live {
        Live::from_boxed(CallBody::new(Chunks {
            parts: bytes.chunks(size).map(Bytes::copy_from_slice).collect(),
            open: false,
        }))
    }

    /// The longest event there is, on one line and on many, arrives whole in
    /// small pieces. One byte more ends the stream, after the event before it.
    #[tokio::test]
    async fn an_event_has_a_longest_length() {
        let line = "data:".len();
        let one = "x".repeat(EVENT_MAX - line);
        let many = vec!["y".repeat(1023); EVENT_MAX / 1024].join("\n") + "z";
        for longest in [one, many] {
            let over = format!("{longest}z");
            let written = |data: &str| {
                let lines: String = data.split('\n').map(|l| format!("data:{l}\n")).collect();
                format!("data:first\n\n{lines}\n").into_bytes()
            };
            let mut live = chunks(&written(&longest), 8 << 10);
            live.next().await.expect("no break").expect("the first");
            let event = live.next().await.expect("no break").expect("the longest");
            assert!(event.data == longest, "{} bytes", event.data.len());

            let mut live = chunks(&written(&over), 8 << 10);
            live.next().await.expect("no break").expect("the first");
            let cut = live.next().await;
            assert!(matches!(&cut, Err(Error::Answer { why, .. }) if why.ends_with("over 8 MiB")));
            assert!(matches!(live.next().await, Ok(None)), "it went on");
        }
    }

    /// The same in one piece, and as the end of a stream with no blank line.
    #[tokio::test]
    async fn an_event_over_the_length_is_found_in_one_piece_and_at_the_end() {
        let over = format!("data:first\n\ndata:{}", "x".repeat(EVENT_MAX));
        for text in [format!("{over}\n\n"), over] {
            let mut live = chunks(text.as_bytes(), text.len());
            live.next().await.expect("no break").expect("the first");
            assert!(live.next().await.is_err());
        }
        for (first, fits) in [("xxxx", true), ("xxxxx", false)] {
            let text = format!("data:{first}\ndata:{}", "x".repeat(EVENT_MAX - 5));
            let mut live = chunks(text.as_bytes(), text.len());
            assert_eq!(live.next().await.is_ok(), fits, "{first}");
        }
    }

    /// A line that never ends is not waited for.
    #[tokio::test]
    async fn an_open_line_over_the_length_ends_the_stream() {
        let mut live = Live::from_boxed(CallBody::new(Chunks {
            parts: [Bytes::from(vec![b'x'; EVENT_MAX + 1])].into(),
            open: true,
        }));
        let limit = std::time::Duration::from_secs(5);
        let cut = tokio::time::timeout(limit, live.next()).await;
        assert!(cut.expect("it waited for more").is_err());
        assert_eq!(live.pending.capacity(), 0, "it kept what it had read");
    }

    /// A line of the longest length may break off between its CR and its LF. A
    /// CR that ends no line counts as any byte.
    #[tokio::test]
    async fn the_longest_line_may_split_between_the_cr_and_the_lf() {
        let longest = "x".repeat(EVENT_MAX - 5);
        let line = format!("data:{longest}\r");
        let events = read_all(&[&line, "\n\r\n"]).await;
        assert_eq!(events.len(), 1);
        assert!(events[0].data == longest, "{} bytes", events[0].data.len());

        for (first, then) in [(format!("data:x{longest}\r"), "\n\n"), (line, "x\n\n")] {
            let mut live = Live::from_boxed(CallBody::new(Chunks {
                parts: [Bytes::from(first), Bytes::from(then)].into(),
                open: false,
            }));
            assert!(live.next().await.is_err(), "one byte more passed");
        }
    }

    /// The id and the name count with the data, and each as it is kept: a byte
    /// that is no UTF-8 is kept as three.
    #[tokio::test]
    async fn an_event_s_length_is_of_all_that_is_kept_of_it() {
        let half = "x".repeat(EVENT_MAX / 2);
        let odd = |n: usize| [b"data:".as_slice(), &vec![0xff; n], b"\n\n"].concat();
        for (text, fits) in [
            (format!("id:{half}\ndata:{half}\n\n").into_bytes(), true),
            (format!("id:{half}\ndata:{half}x\n\n").into_bytes(), false),
            (format!("event:{half}\ndata:{half}\n\n").into_bytes(), true),
            (
                format!("event:{half}\ndata:{half}\nid:x\n\n").into_bytes(),
                false,
            ),
            (odd(EVENT_MAX / 3), true),
            (odd(EVENT_MAX / 3 + 1), false),
        ] {
            let got = chunks(&text, 64 << 10).next().await;
            assert_eq!(got.is_ok(), fits, "{} bytes", text.len());
        }
    }

    /// After a long event the stream keeps no more room than before it.
    #[tokio::test]
    async fn the_room_of_a_long_event_is_given_back() {
        let text = format!("data:{}\n\ndata:next\n\n", "x".repeat(EVENT_MAX / 2));
        let mut live = chunks(text.as_bytes(), 8 << 10);
        live.next().await.expect("no break").expect("the long one");
        assert!(
            live.pending.capacity() <= ROOM,
            "{}",
            live.pending.capacity()
        );
        let next = live.next().await.expect("no break").expect("the next");
        assert_eq!(next.data, "next");
    }

    /// Each byte is looked at once. Looking at all of the line again for each
    /// of its 1024 pieces took some three seconds in a release build, and takes
    /// far longer here.
    #[tokio::test]
    async fn a_long_line_in_pieces_takes_no_longer_for_each() {
        let text = format!("data:{}\n\n", "x".repeat(EVENT_MAX - 5));
        let mut live = chunks(text.as_bytes(), 8 << 10);
        let began = std::time::Instant::now();
        assert!(live.next().await.expect("no break").is_some());
        let took = began.elapsed();
        assert!(took < std::time::Duration::from_secs(5), "{took:?}");
    }

    /// Lines that are no event's take no room, however many come.
    #[tokio::test]
    async fn comments_with_no_end_take_no_room() {
        let mut live = chunks(&b": keep-alive\n".repeat(EVENT_MAX / 8), 64 << 10);
        assert!(live.next().await.expect("no break").is_none());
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
