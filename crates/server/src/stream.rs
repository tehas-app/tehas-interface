//! A plant's server-sent events on their way to a person.

use std::future::Future;
use std::time::Duration;

use axum::body::Body;
use bytes::Bytes;
use futures_util::stream;
use http_body_util::BodyExt;
use tokio::time::{Instant, sleep_until};

/// What is sent when nothing else is, so that no proxy closes a quiet
/// stream: the comment industry's own streams send.
const IDLE: Bytes = Bytes::from_static(b": keep\n\n");

/// Whether the person of a stream may go on reading it.
pub(crate) trait Watch: Send + Sync + 'static {
    /// Whether the session is live, asked before anything is sent.
    fn live(&self) -> bool;
    /// Whether the person is still of the route's audience.
    fn allowed(&self) -> impl Future<Output = bool> + Send;
}

/// How a stream is timed and bounded.
#[derive(Clone, Copy)]
pub(crate) struct Pace {
    pub idle: Duration,
    pub check: Duration,
    pub event: usize,
}

/// The stream broke, or held an event over the bound.
#[derive(Debug)]
struct Broken;

impl std::fmt::Display for Broken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the annex's stream broke off")
    }
}

impl std::error::Error for Broken {}

struct Relay<W> {
    plant: Body,
    events: Events,
    watch: W,
    pace: Pace,
    idle_at: Instant,
    check_at: Instant,
    done: bool,
}

/// `plant`'s events, each passed when it is whole. It ends when the plant
/// ends it or `watch` says so, and breaks when the plant breaks it.
pub(crate) fn relay<W: Watch>(plant: Body, watch: W, pace: Pace) -> Body {
    let now = Instant::now();
    let relay = Relay {
        plant,
        events: Events::new(pace.event),
        watch,
        pace,
        idle_at: now + pace.idle,
        check_at: now + pace.check,
        done: false,
    };
    Body::from_stream(stream::unfold(relay, |mut relay| async move {
        let next = relay.next().await?;
        Some((next, relay))
    }))
}

impl<W: Watch> Relay<W> {
    async fn next(&mut self) -> Option<Result<Bytes, Broken>> {
        if self.done {
            return None;
        }
        let next = self.step().await;
        if !self.watch.live() {
            self.done = true;
            return None;
        }
        self.done |= !matches!(next, Some(Ok(_)));
        self.idle_at = Instant::now() + self.pace.idle;
        next
    }

    async fn step(&mut self) -> Option<Result<Bytes, Broken>> {
        loop {
            // In this order: a browser that stopped reading for a while is
            // checked before it gets more.
            tokio::select! {
                biased;
                () = sleep_until(self.check_at) => {
                    if !self.watch.live() || !self.watch.allowed().await {
                        return None;
                    }
                    self.check_at = Instant::now() + self.pace.check;
                }
                frame = self.plant.frame() => {
                    let whole = match frame {
                        Some(Ok(frame)) => match frame.into_data() {
                            Ok(data) => self.events.push(data),
                            // Trailers, which are of the connection.
                            Err(_) => continue,
                        },
                        Some(Err(_)) => None,
                        None => {
                            // An event the plant did not finish, as it came.
                            self.done = true;
                            let rest = self.events.rest();
                            return (!rest.is_empty()).then_some(Ok(rest));
                        }
                    };
                    match whole {
                        None => return Some(Err(Broken)),
                        Some(whole) if whole.is_empty() => {}
                        Some(whole) => return Some(Ok(whole)),
                    }
                }
                () = sleep_until(self.idle_at) => return Some(Ok(IDLE)),
            }
        }
    }
}

/// Cuts a stream where its events end, so that the door's own comment never
/// lands in one.
struct Events {
    /// The unfinished event.
    held: Vec<u8>,
    max: usize,
    /// Whether the next byte begins a line.
    at_start: bool,
    /// Whether the last byte was a CR, which an LF after it belongs to.
    after_cr: bool,
}

impl Events {
    fn new(max: usize) -> Events {
        Events {
            held: Vec::new(),
            max,
            at_start: true,
            after_cr: false,
        }
    }

    /// Every event `data` finishes, or none of it yet. None when what is
    /// unfinished is over the bound.
    fn push(&mut self, data: Bytes) -> Option<Bytes> {
        // An event ends with an empty line; a line ends with CR, LF or both.
        let mut end = 0;
        for (i, byte) in data.iter().enumerate() {
            match byte {
                b'\n' if self.after_cr => {
                    self.after_cr = false;
                    if end == i && i > 0 {
                        end = i + 1;
                    }
                }
                b'\n' | b'\r' => {
                    if self.at_start {
                        end = i + 1;
                    }
                    self.at_start = true;
                    self.after_cr = *byte == b'\r';
                }
                _ => {
                    self.at_start = false;
                    self.after_cr = false;
                }
            }
        }
        let before = if end == 0 { self.held.len() } else { 0 };
        if before + data.len() - end > self.max {
            return None;
        }
        if end == 0 {
            self.held.extend_from_slice(&data);
            return Some(Bytes::new());
        }
        let rest = data.slice(end..);
        let whole = if self.held.is_empty() {
            data.slice(..end)
        } else {
            let mut whole = std::mem::take(&mut self.held);
            whole.extend_from_slice(&data[..end]);
            Bytes::from(whole)
        };
        self.held.extend_from_slice(&rest);
        Some(whole)
    }

    fn rest(&mut self) -> Bytes {
        Bytes::from(std::mem::take(&mut self.held))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pieces(max: usize, chunks: &[&str]) -> Vec<Option<String>> {
        let mut events = Events::new(max);
        let mut push = |c: &&str| events.push(Bytes::copy_from_slice(c.as_bytes()));
        let text = |b: Bytes| String::from_utf8(b.to_vec()).expect("text");
        chunks.iter().map(|c| push(c).map(text)).collect()
    }

    fn some(texts: &[&str]) -> Vec<Option<String>> {
        texts.iter().map(|t| Some((*t).to_owned())).collect()
    }

    #[test]
    fn an_event_ends_at_an_empty_line_however_it_is_spelled() {
        for end in ["\n\n", "\r\n\r\n", "\r\r", "\n\r\n", "\r\n\n"] {
            let one = format!("data: a{end}");
            let chunk = format!("{one}data: b");
            assert_eq!(pieces(99, &[&chunk]), some(&[&one]), "{end:?}");
        }
        assert_eq!(pieces(99, &["data: a\n", "id: 1\r\n"]), some(&["", ""]));
    }

    /// The bytes come out as they went in, wherever they were cut, and
    /// nothing after the last empty line comes out early.
    #[test]
    fn a_cut_anywhere_loses_nothing() {
        let whole = "data: a\r\n\r\nid: 1\ndata: b\n\n: c\r\r";
        let text = format!("{whole}data: d");
        for cut in 0..=text.len() {
            let got = pieces(99, &[&text[..cut], &text[cut..]]);
            let got: String = got.into_iter().flatten().collect();
            assert_eq!(got, whole, "cut at {cut}");
        }
    }

    #[test]
    fn the_bound_is_on_the_unfinished_event_alone() {
        assert_eq!(pieces(4, &["1234"]), some(&[""]));
        assert_eq!(pieces(4, &["12345"]), [None]);
        assert_eq!(pieces(4, &["123", "45"]), [Some(String::new()), None]);
        assert_eq!(
            pieces(4, &["1234", "5678\n\n"]),
            some(&["", "12345678\n\n"])
        );
        assert_eq!(pieces(4, &["1\n\n12345"]), [None]);
    }
}
