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
    body: Incoming,
    /// The bytes read and not yet framed.
    pending: Vec<u8>,
    /// The field lines of the event being read, until its blank line.
    lines: Vec<Vec<u8>>,
    /// The events framed and not yet taken.
    ready: VecDeque<Event>,
    ended: bool,
}

impl Live {
    pub(crate) fn new(body: Incoming) -> Live {
        Live {
            body,
            pending: Vec::new(),
            lines: Vec::new(),
            ready: VecDeque::new(),
            ended: false,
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
            if self.ended {
                // A final event with no blank line after it — the stream
                // ended where a word ended, and the words stand: the last
                // partial line joins its event before it is taken.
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
            return None; // retry, comment or a field of no use: no event
        }
        Some(Event {
            id,
            event: event.unwrap_or_else(|| "message".to_owned()),
            data: data.join("\n"),
        })
    }
}
