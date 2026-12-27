//! A plant's server-sent events on their way to a person.

use std::future::{Future, poll_fn};
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::Poll;
use std::time::Duration;

use axum::body::{Body, HttpBody};
use bytes::Bytes;
use futures_util::stream;
use tokio::task::JoinSet;
use tokio::time::{Instant, sleep, sleep_until};

/// What is sent when nothing else is, so that no proxy closes a quiet
/// stream: the comment industry's own streams send.
const IDLE: Bytes = Bytes::from_static(b": keep\n\n");

/// Whether the person of a stream may go on reading it.
pub(crate) trait Watch: Send + Sync + 'static {
    /// Whether the session is live, asked before anything is sent.
    fn live(&self) -> bool;
    /// Whether the person may still read it, asked again and again while the
    /// stream is open, whether or not the browser reads.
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

/// The plant's body, None once the checks let go of it.
type Held = Arc<Mutex<Option<Body>>>;

/// Lets go of the plant when it is dropped: however the checks end, also by
/// a panic in what they ask.
struct LetGo(Held);

impl Drop for LetGo {
    fn drop(&mut self) {
        hold(&self.0).take();
    }
}

struct Relay<W> {
    plant: Held,
    /// The one task of the checks, done when one failed. It is stopped with
    /// the set, so it never outlives the answer.
    checks: JoinSet<()>,
    events: Events,
    watch: Arc<W>,
    idle: Duration,
    idle_at: Instant,
    done: bool,
}

/// `plant`'s events, each passed when it is whole. It ends when the plant
/// ends it or `watch` says so, and breaks when the plant breaks it.
pub(crate) fn relay<W: Watch>(plant: Body, watch: W, pace: Pace) -> Body {
    let plant = Arc::new(Mutex::new(Some(plant)));
    let watch = Arc::new(watch);
    // The answer is polled only as fast as the browser reads, so the checks
    // are a task of their own, and it is they that let go of the plant.
    let mut checks = JoinSet::new();
    checks.spawn({
        let (let_go, watch) = (LetGo(Arc::clone(&plant)), Arc::clone(&watch));
        async move {
            let _let_go = let_go;
            loop {
                sleep(pace.check).await;
                if !watch.live() || !watch.allowed().await {
                    break;
                }
            }
        }
    });
    let relay = Relay {
        plant,
        checks,
        events: Events::new(pace.event),
        watch,
        idle: pace.idle,
        idle_at: Instant::now() + pace.idle,
        done: false,
    };
    Body::from_stream(stream::unfold(relay, |mut relay| async move {
        let next = relay.next().await?;
        Some((next, relay))
    }))
}

fn hold(plant: &Mutex<Option<Body>>) -> MutexGuard<'_, Option<Body>> {
    plant.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<W: Watch> Relay<W> {
    async fn next(&mut self) -> Option<Result<Bytes, Broken>> {
        if self.done {
            return None;
        }
        let next = self.step().await;
        if !self.watch.live() {
            return None;
        }
        self.done |= !matches!(next, Some(Ok(_)));
        self.idle_at = Instant::now() + self.idle;
        next
    }

    async fn step(&mut self) -> Option<Result<Bytes, Broken>> {
        loop {
            let frame = poll_fn(|cx| match &mut *hold(&self.plant) {
                Some(plant) => Pin::new(plant).poll_frame(cx),
                // A check failed. The plant did not end the stream, so what is
                // held is not sent; the checks are about to be done.
                None => Poll::Pending,
            });
            // The checks before the idle time: no comment is sent either.
            let frame = tokio::select! {
                biased;
                frame = frame => frame,
                _ = self.checks.join_next() => return None,
                () = sleep_until(self.idle_at) => return Some(Ok(IDLE)),
            };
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
                    // Not at the front: the CR was in the piece before.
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
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use http_body_util::BodyExt;
    use tokio::sync::mpsc;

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

    /// What is passed ends at an empty line and nowhere else, so it is not
    /// enough that the bytes add up.
    #[test]
    fn a_line_end_cut_in_two_ends_no_event() {
        let cut = pieces(99, &["data: a\r", "\ndata: b\r", "\n\r", "\ndata: c"]);
        let wanted = ["", "", "data: a\r\ndata: b\r\n\r", ""];
        assert_eq!(cut, some(&wanted));
        let mut events = Events::new(99);
        for chunk in ["data: a\n\r", "\n", "data: b\n\n"] {
            events.push(Bytes::from(chunk)).expect("within the bound");
        }
        assert!(events.rest().is_empty());
    }

    /// Lets the stream go on until `left` is out of checks that hold.
    #[derive(Clone)]
    struct Left {
        live: Arc<AtomicBool>,
        left: Arc<AtomicUsize>,
    }

    impl Watch for Left {
        fn live(&self) -> bool {
            self.live.load(Ordering::SeqCst)
        }

        async fn allowed(&self) -> bool {
            let less = |n: usize| n.checked_sub(1);
            let left = &self.left;
            left.try_update(Ordering::SeqCst, Ordering::SeqCst, less)
                .is_ok()
        }
    }

    const SECOND: Duration = Duration::from_secs(1);

    type Tell = mpsc::UnboundedSender<&'static str>;

    fn relayed(left: usize) -> (Body, Tell, Left) {
        let watch = Left {
            live: Arc::new(AtomicBool::new(true)),
            left: Arc::new(AtomicUsize::new(left)),
        };
        let (body, tell) = relay_of(watch.clone());
        (body, tell, watch)
    }

    /// A relay that checks each second and is idle after ten, with the
    /// plant's end: a send fails once the door let go of the plant.
    fn relay_of(watch: impl Watch) -> (Body, Tell) {
        let (tell, told) = mpsc::unbounded_channel();
        let plant = stream::unfold(told, |mut told| async move {
            let words: &str = told.recv().await?;
            Some((Ok::<_, Broken>(words), told))
        });
        let pace = Pace {
            idle: 10 * SECOND,
            check: SECOND,
            event: 99,
        };
        (relay(Body::from_stream(plant), watch, pace), tell)
    }

    async fn next(body: &mut Body) -> Option<Bytes> {
        let frame = body.frame().await?.expect("no break");
        Some(frame.into_data().expect("data"))
    }

    #[tokio::test(start_paused = true)]
    async fn the_checks_go_on_until_one_fails() {
        for left in [0, 1, 2, 3] {
            let (mut body, tell, _) = relayed(left);
            let from = Instant::now();
            assert_eq!(next(&mut body).await, None);
            assert_eq!(from.elapsed().as_secs(), left as u64 + 1);
            assert!(tell.is_closed());
        }
    }

    #[tokio::test(start_paused = true)]
    async fn an_unfinished_event_is_not_sent_once_a_check_failed() {
        let (mut body, tell, _) = relayed(1);
        tell.send("data: 1\n\ndata: un").expect("the plant");
        assert_eq!(next(&mut body).await, Some(Bytes::from("data: 1\n\n")));
        assert_eq!(next(&mut body).await, None);
    }

    #[tokio::test(start_paused = true)]
    async fn a_check_lets_go_of_the_plant_when_nobody_reads() {
        // It is never polled.
        let (body, tell, _) = relayed(2);
        tell.send("data: 1\n\n").expect("the plant");
        sleep(SECOND * 5 / 2).await;
        assert!(!tell.is_closed());
        sleep(SECOND).await;
        assert!(tell.is_closed());
        // Nor is what waited sent to who reads again, nor a comment.
        let mut body = body;
        sleep(SECOND * 20).await;
        assert_eq!(next(&mut body).await, None);
    }

    /// Industry's side fails in the middle of a check.
    struct Fails;

    impl Watch for Fails {
        fn live(&self) -> bool {
            true
        }

        async fn allowed(&self) -> bool {
            panic!("a test's own panic")
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_check_that_panics_lets_go_of_the_plant() {
        let (mut body, tell) = relay_of(Fails);
        sleep(SECOND / 2).await;
        assert!(!tell.is_closed());
        sleep(SECOND).await;
        assert!(tell.is_closed());
        assert_eq!(next(&mut body).await, None);
    }

    #[tokio::test(start_paused = true)]
    async fn the_checks_end_with_the_answer() {
        let (body, tell, watch) = relayed(usize::MAX);
        sleep(SECOND * 3).await;
        assert_eq!(Arc::strong_count(&watch.left), 2);
        drop(body);
        // The task is stopped the next time it would run, not at its check.
        sleep(Duration::from_millis(1)).await;
        assert_eq!(Arc::strong_count(&watch.left), 1);
        assert!(tell.is_closed());
    }

    #[tokio::test(start_paused = true)]
    async fn a_stream_is_idle_only_after_its_last_event() {
        let (mut body, tell, _) = relayed(usize::MAX);
        let from = Instant::now();
        for _ in 0..3 {
            sleep(SECOND * 6).await;
            tell.send("data: 1\n\n").expect("the plant");
            assert_eq!(next(&mut body).await, Some(Bytes::from("data: 1\n\n")));
        }
        assert_eq!(next(&mut body).await, Some(IDLE));
        assert_eq!(from.elapsed().as_secs(), 28);
        assert_eq!(next(&mut body).await, Some(IDLE));
        assert_eq!(from.elapsed().as_secs(), 38);
    }

    #[tokio::test(start_paused = true)]
    async fn nothing_is_sent_once_the_session_ended() {
        let (mut body, tell, watch) = relayed(usize::MAX);
        tell.send("data: 1\n\n").expect("the plant");
        watch.live.store(false, Ordering::SeqCst);
        assert_eq!(next(&mut body).await, None);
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
