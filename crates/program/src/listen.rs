//! The people's listener as a loop of the program's own: how many connections
//! are served at once, how long one may take to send its first request, and
//! the address at its other end, told to each request (the plan's 2.7).

use std::future::{Future, pending};
use std::io;
use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::HeaderValue;
use axum::http::header::CONNECTION;
use axum::response::Response;
use hyper::body::{Body as _, Incoming};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::{TokioIo, TokioTimer};
use hyper_util::server::graceful::GracefulShutdown;
use socket2::SockRef;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Semaphore, watch};
use tower_service::Service;

use tehas_interface_auth::places::Size;

use crate::leaving::{Leaving, Stays};
use crate::log::Lines;
use crate::unread::Unread;
use crate::visitor::Peer;

/// How many connections of people are served at once.
pub(crate) const CONNECTIONS: usize = 1536;
/// The files the program may have open beside the people's connections and one
/// call for each of them.
pub(crate) const BESIDE: usize = crate::door::UNPLACED;
/// The fewest connections the program takes, however few files it may open.
const FEWEST: usize = 16;
/// What the system keeps of an answer for each connection. Small, so that a slow
/// reader is seen to read: the system says that there is room again only when a
/// good part of it is free. By a measurement over loopback, on a connection that
/// was fast before, up to 0.4 MB are read until then, and with the system's own
/// size up to 1.7. It also bounds what an answer that nobody reads costs.
pub(crate) const SEND_BUFFER: usize = 64 << 10;

/// The largest answer after which the connection of somebody signed in goes on,
/// in bytes: what a proxy takes in one read.
const SMALL: u64 = 32 << 10;

/// How long a new connection may take to send the whole head of its first
/// request.
const FIRST: Duration = Duration::from_secs(10);
/// How long a connection may be idle between two requests, the head of the
/// next one included. Longer than a proxy keeps one, so that it is the proxy
/// that ends it, and no request meets a connection that is just closing.
const IDLE: Duration = Duration::from_secs(150);

/// How long the requests under way have at a stop.
const LAST: Duration = Duration::from_secs(8);

/// How many connections to serve at once, by the files the program may open.
/// The log says when that is fewer than [`CONNECTIONS`].
pub(crate) fn connections() -> usize {
    let most = most();
    if let Some(files) = may_open()
        && most < CONNECTIONS
    {
        eprintln!(
            "industry-interface: the program may open {files} files, \
             so it serves {most} connections at once and not {CONNECTIONS}, \
             and most kinds of work have fewer places too"
        );
    }
    most
}

/// How many files the program may open. None where there is no limit.
fn may_open() -> Option<usize> {
    files(&std::fs::read_to_string("/proc/self/limits").unwrap_or_default())
}

/// [`connections`], with no word in the log.
pub(crate) fn most() -> usize {
    may_open().map_or(CONNECTIONS, for_files)
}

/// How large the program is, for the rules of the places.
pub(crate) fn size() -> Size {
    Size::of(most(), CONNECTIONS)
}

/// The soft limit on open files in the text of `/proc/self/limits`. None where
/// there is no limit, or none that reads.
fn files(limits: &str) -> Option<usize> {
    let line = limits
        .lines()
        .find_map(|l| l.strip_prefix("Max open files"));
    line?.split_whitespace().next()?.parse().ok()
}

pub(crate) fn for_files(files: usize) -> usize {
    (files.saturating_sub(BESIDE) / 2).clamp(FEWEST, CONNECTIONS)
}

/// Serves `router` on `listener`, `most` connections at once, until `stop`
/// ends. The next ones wait in the listener's own queue, which is as long as
/// whoever opened it says; of one handed over they wait there for the next life
/// too. The requests under way then have their answers first, for [`LAST`] at
/// the most: a stream or an answer that nobody reads would go on.
pub(crate) async fn serve(
    listener: TcpListener,
    router: Router,
    most: usize,
    stop: impl Future<Output = ()>,
) {
    let free = Arc::new(Semaphore::new(most));
    let graceful = GracefulShutdown::new();
    let mut stop = pin!(stop);
    let lines = Lines::default();
    let (last, _) = watch::channel(());
    loop {
        // The place first: a connection without one stays in the queue.
        let next = async {
            let place = Arc::clone(&free).acquire_owned().await;
            (place, listener.accept().await)
        };
        let (place, accepted) = tokio::select! {
            next = next => next,
            () = &mut stop => break,
        };
        let (stream, peer) = match accepted {
            Ok(new) => new,
            Err(e) => {
                if !of_one_connection(&e) {
                    lines.say(&format!("no connection was taken: {e}"));
                    // Such as no more files: it does not pass at once.
                    tokio::select! {
                        () = tokio::time::sleep(Duration::from_secs(1)) => {}
                        () = &mut stop => break,
                    }
                }
                continue;
            }
        };
        // On each connection and not on the listener, which may be handed over with
        // connections that wait already. Where it fails the connection is over.
        let _ = SockRef::from(&stream).set_send_buffer_size(SEND_BUFFER);
        let (served, asked) = connection(stream, Peer(peer.ip()), router.clone());
        let served = graceful.watch(served);
        let mut end = last.subscribe();
        tokio::spawn(async move {
            let _place = place;
            let late = async {
                tokio::time::sleep(FIRST).await;
                if asked.load(Ordering::Relaxed) {
                    pending::<()>().await;
                }
            };
            tokio::select! {
                // How it ended is of no matter to anybody else.
                _ = served => {}
                () = late => {}
                _ = end.changed() => {}
            }
        });
    }
    drop(listener);
    // With its sender gone, whatever is still open ends.
    let _ = tokio::time::timeout(LAST, graceful.shutdown()).await;
    drop(last);
}

/// Whether `e` is the end of the one connection that was to be taken.
fn of_one_connection(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::ConnectionRefused
            | io::ErrorKind::ConnectionAborted
            | io::ErrorKind::ConnectionReset
    )
}

/// `answer`, which is the last one on its connection unless it is a small one
/// for somebody signed in ([`Stays`]). Once it is written its place is free,
/// though nobody may have read it: the system has it then, and a proxy that waits
/// for its own reader keeps the connection. The system still hands on all that is
/// written when a connection ends.
fn ending(mut answer: Response) -> Response {
    let most = answer.body().size_hint().upper();
    let small = most.is_some_and(|most| most <= SMALL);
    if !small || answer.extensions().get::<Stays>().is_none() {
        let close = HeaderValue::from_static("close");
        answer.headers_mut().insert(CONNECTION, close);
    }
    answer
}

/// `stream` served by `router`, each request with its `peer`; and whether it
/// has sent a first request.
fn connection(
    stream: TcpStream,
    peer: Peer,
    router: Router,
) -> (
    impl hyper_util::server::graceful::GracefulConnection + Send + 'static,
    Arc<AtomicBool>,
) {
    let asked = Arc::new(AtomicBool::new(false));
    let first = Arc::clone(&asked);
    let leaving = Leaving::default();
    let noted = leaving.clone();
    let service = service_fn(move |mut request: hyper::Request<Incoming>| {
        first.store(true, Ordering::Relaxed);
        request.extensions_mut().insert(peer);
        request.extensions_mut().insert(noted.clone());
        let answer = router.clone().call(request.map(Body::new));
        async move { answer.await.map(ending) }
    });
    let served = http1::Builder::new()
        .timer(TokioTimer::new())
        .header_read_timeout(IDLE)
        .serve_connection(TokioIo::new(Unread::new(stream, leaving)), service);
    (served, asked)
}

#[cfg(test)]
mod tests {
    use axum::response::IntoResponse;
    use axum::routing::any;
    use tehas_interface_auth::places::{Places, Rule, Who};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::sync::oneshot;

    use super::*;
    use crate::leaving::{self, Until};

    #[test]
    fn fewer_files_are_fewer_connections() {
        let text = "Limit   Soft Limit  Hard Limit  Units\n\
                    Max processes   11  12  processes\n\
                    Max open files  1024  524288  files\n";
        assert_eq!(files(text), Some(1024));
        assert_eq!(files("Max open files  unlimited  unlimited  files"), None);
        assert_eq!(files(""), None);
        for (files, most) in [
            (100, 16),
            (1024, 303),
            (2464, 1023),
            (3489, 1536),
            (65536, 1536),
        ] {
            assert_eq!(for_files(files), most, "{files}");
        }
    }

    /// A listener handed over, as the program has it, with the system's own
    /// buffers, and its address. Nobody else keeps it.
    async fn handed() -> (TcpListener, std::net::SocketAddr) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a listener");
        listener.set_nonblocking(true).expect("non-blocking");
        let at = listener.local_addr().expect("its address");
        let listener = crate::Listener::Handed(listener);
        (listener.at(&at.to_string()).await.expect("a copy"), at)
    }

    /// A listener of `most` connections that says the address of who asks, and
    /// what stops it.
    async fn up(most: usize) -> (std::net::SocketAddr, oneshot::Sender<()>) {
        let (listener, at) = handed().await;
        let (stop, stopped) = oneshot::channel::<()>();
        let says = any(|request: axum::extract::Request| async move {
            let long = request.uri().path().strip_prefix("/long/");
            let long = long.and_then(|n| n.parse().ok());
            let peer = request.extensions().get::<Peer>().expect("a peer");
            let says = long.map_or(peer.0.to_string(), |n| "x".repeat(n));
            let mut answer = says.into_response();
            if request.headers().contains_key("cookie") {
                answer.extensions_mut().insert(Stays);
            }
            answer
        });
        let router = Router::new().fallback(says);
        tokio::spawn(serve(listener, router, most, async {
            let _ = stopped.await;
        }));
        (at, stop)
    }

    /// A request of somebody signed in, and one of nobody.
    const ASK: &[u8] = b"GET / HTTP/1.1\r\nHost: a.example\r\nCookie: a=b\r\n\r\n";
    const NOBODY: &[u8] = b"GET / HTTP/1.1\r\nHost: a.example\r\n\r\n";

    /// Reads one answer of [`up`] and leaves the connection open.
    async fn answered(s: &mut TcpStream) {
        let mut got = Vec::new();
        while !got.ends_with(b"127.0.0.1") {
            assert_ne!(s.read_buf(&mut got).await.expect("it reads"), 0);
        }
    }

    #[tokio::test]
    async fn one_connection_more_waits_until_one_ends() {
        let (at, _stop) = up(2).await;
        let mut two = Vec::new();
        for _ in 0..2 {
            let mut s = TcpStream::connect(at).await.expect("it connects");
            s.write_all(ASK).await.expect("it writes");
            answered(&mut s).await;
            two.push(s);
        }
        let mut third = TcpStream::connect(at).await.expect("it connects");
        third.write_all(ASK).await.expect("it writes");
        let early = tokio::time::timeout(Duration::from_millis(200), third.readable());
        assert!(early.await.is_err(), "it was served beside two others");
        two.pop();
        answered(&mut third).await;
    }

    /// Whether the listener has ended `s` `after` so long, on the tests' clock.
    async fn ends(s: &mut TcpStream, after: Duration) -> bool {
        tokio::time::pause();
        tokio::time::advance(after).await;
        tokio::time::resume();
        let read = tokio::time::timeout(Duration::from_millis(300), s.read_u8());
        read.await.is_ok_and(|end| end.is_err())
    }

    #[tokio::test]
    async fn a_connection_with_no_whole_head_ends_after_ten_seconds() {
        let (at, _stop) = up(8).await;
        for (seconds, ended) in [(9, false), (11, true)] {
            let mut slow = TcpStream::connect(at).await.expect("it connects");
            slow.write_all(b"GET / HTTP/1.1\r\n").await.expect("a part");
            // The loop takes it before the clock runs.
            tokio::time::sleep(Duration::from_millis(100)).await;
            let after = Duration::from_secs(seconds);
            assert_eq!(ends(&mut slow, after).await, ended, "{seconds}");
        }
    }

    #[tokio::test]
    async fn an_idle_connection_outlives_the_first_limit() {
        let (at, _stop) = up(8).await;
        let mut s = TcpStream::connect(at).await.expect("it connects");
        s.write_all(ASK).await.expect("it writes");
        answered(&mut s).await;
        assert!(!ends(&mut s, Duration::from_secs(130)).await);
        s.write_all(ASK).await.expect("it writes");
        answered(&mut s).await;
        assert!(ends(&mut s, Duration::from_secs(151)).await);
    }

    const LONG: &[u8] = b"GET /long/16777216 HTTP/1.1\r\nHost: a.example\r\n\r\n";

    /// Two answers that nobody reads have both connections. The next one is
    /// served at the end of the second period: in the first the system's
    /// buffers took their part.
    #[tokio::test]
    async fn an_answer_that_nobody_reads_ends_and_frees_its_connection() {
        let (at, _stop) = up(2).await;
        let mut two = Vec::new();
        for _ in 0..2 {
            let mut s = TcpStream::connect(at).await.expect("it connects");
            s.write_all(LONG).await.expect("it writes");
            s.read_u8().await.expect("it begins");
            two.push(s);
        }
        let mut third = TcpStream::connect(at).await.expect("it connects");
        third.write_all(ASK).await.expect("it writes");
        for (seconds, served) in [(119, false), (2, false), (120, true)] {
            tokio::time::sleep(Duration::from_millis(100)).await;
            tokio::time::pause();
            tokio::time::advance(Duration::from_secs(seconds)).await;
            tokio::time::resume();
            let one = tokio::time::timeout(Duration::from_millis(300), third.readable());
            assert_eq!(one.await.is_ok(), served, "after {seconds} more");
        }
        answered(&mut third).await;
        drop(two);
    }

    /// A reader at 4 KiB a second, with the system's own buffers
    /// between, has the whole of a long answer: the program sees it read.
    #[tokio::test]
    async fn a_slow_reader_is_seen_to_read() {
        let (at, _stop) = up(8).await;
        let mut s = TcpStream::connect(at).await.expect("it connects");
        s.write_all(LONG).await.expect("it writes");
        let mut into = vec![0; 240 << 10];
        let mut got = 0;
        while got + into.len() <= 16 << 20 {
            // A minute passes for each piece of 240 KiB.
            tokio::time::sleep(Duration::from_millis(5)).await;
            tokio::time::pause();
            tokio::time::advance(Duration::from_secs(60)).await;
            tokio::time::resume();
            let read = s.read_exact(&mut into).await;
            got += read.expect("it was broken off");
        }
    }

    #[tokio::test]
    async fn a_stop_ends_the_idle_and_takes_no_more() {
        let (at, stop) = up(8).await;
        let mut s = TcpStream::connect(at).await.expect("it connects");
        s.write_all(ASK).await.expect("it writes");
        answered(&mut s).await;
        stop.send(()).expect("it runs");
        assert!(s.read_u8().await.is_err(), "it is closed");
        // The connection and the listener end side by side.
        let refused = async {
            while TcpStream::connect(at).await.is_ok() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        let refused = tokio::time::timeout(Duration::from_secs(5), refused).await;
        refused.expect("nobody listens");
    }

    /// A place goes with its answer until the last of it is written, also when
    /// the answer is one piece, and ends with the connection. After a small
    /// answer the connection goes on, and after a larger one it ends.
    #[tokio::test]
    async fn a_place_is_kept_until_its_answer_has_left() {
        let places = Places::new(Rule::of(8, 8));
        let free = places.clone();
        let says = any(move |request: axum::extract::Request| {
            let place = free.take(&Who::Unnamed).expect("a place");
            let long = request.uri().path()[1..].parse().expect("a length");
            let until = Until::new(place, request.extensions());
            async move {
                let mut answer = leaving::held("x".repeat(long).into_response(), until);
                answer.extensions_mut().insert(Stays);
                answer
            }
        });
        let (listener, at) = handed().await;
        let router = Router::new().fallback(says);
        tokio::spawn(serve(listener, router, 8, pending()));
        let ask = async |long: usize| {
            let mut s = TcpStream::connect(at).await.expect("it connects");
            let ask = format!("GET /{long} HTTP/1.1\r\nHost: a.example\r\n\r\n");
            s.write_all(ask.as_bytes()).await.expect("it writes");
            s.read_u8().await.expect("it begins");
            tokio::time::sleep(Duration::from_millis(100)).await;
            s
        };
        let left = async || {
            for _ in 0..200 {
                if places.taken() == 0 {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            panic!("a place is still taken");
        };
        // One that is dropped unread, and one that is read.
        let gone = ask(16 << 20).await;
        assert_eq!(places.taken(), 1);
        drop(gone);
        left().await;
        let mut read = ask(16 << 20).await;
        assert_eq!(places.taken(), 1);
        let mut whole = Vec::new();
        let read = tokio::time::timeout(Duration::from_secs(10), read.read_to_end(&mut whole));
        read.await.expect("the connection ends").expect("it reads");
        assert!(whole.len() > 16 << 20);
        left().await;
        let mut small = ask(32 << 10).await;
        assert_eq!(places.taken(), 0);
        let end = tokio::time::timeout(Duration::from_millis(200), small.read_to_end(&mut whole));
        assert!(end.await.is_err(), "the connection of a small one ended");
    }

    /// At a stop a request under way has its answer, and one that nobody reads
    /// holds the program up for eight seconds and no longer: then its
    /// connection ends, with the rest of the answer unsent.
    #[tokio::test]
    async fn a_stop_waits_for_answers_and_not_for_ever() {
        for (path, waits) in [("/late", false), ("/long", true)] {
            let (listener, at) = handed().await;
            let (stop, stopped) = oneshot::channel::<()>();
            let says = any(|request: axum::extract::Request| async move {
                if request.uri().path() == "/long" {
                    return "x".repeat(16 << 20);
                }
                tokio::time::sleep(Duration::from_millis(300)).await;
                "127.0.0.1".to_owned()
            });
            let router = Router::new().fallback(says);
            let served = tokio::spawn(serve(listener, router, 8, async {
                let _ = stopped.await;
            }));
            let mut s = TcpStream::connect(at).await.expect("it connects");
            let ask = format!("GET {path} HTTP/1.1\r\nHost: a.example\r\n\r\n");
            s.write_all(ask.as_bytes()).await.expect("it writes");
            tokio::time::sleep(Duration::from_millis(100)).await;
            stop.send(()).expect("it runs");
            if !waits {
                answered(&mut s).await;
            } else {
                for (seconds, over) in [(7, false), (2, true)] {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    assert!(!served.is_finished(), "it ended early");
                    tokio::time::pause();
                    tokio::time::advance(Duration::from_secs(seconds)).await;
                    tokio::time::resume();
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    assert_eq!(served.is_finished(), over, "{seconds}");
                }
                // The connection has ended too, so the rest never comes.
                let mut whole = Vec::new();
                let read = s.read_to_end(&mut whole);
                let read = tokio::time::timeout(Duration::from_secs(5), read);
                let _ = read.await.expect("it stays open");
                assert!(whole.len() < 16 << 20, "it had all of the answer");
            }
            let end = tokio::time::timeout(Duration::from_secs(5), served);
            end.await.expect("it stops").expect("it stops well");
        }
    }

    /// Forty callers with no session read nothing of their small answers and
    /// leave their connections open, where eight are served at once. Another
    /// visitor and somebody signed in go on, the latter on one connection.
    #[tokio::test]
    async fn answers_that_nobody_reads_leave_the_connections_to_others() {
        let (at, _stop) = up(8).await;
        let mut person = TcpStream::connect(at).await.expect("it connects");
        let mut unread = Vec::new();
        for _ in 0..40 {
            let mut s = TcpStream::connect(at).await.expect("it connects");
            s.write_all(NOBODY).await.expect("it writes");
            unread.push(s);
        }
        let others = async {
            for _ in 0..3 {
                person.write_all(ASK).await.expect("it writes");
                answered(&mut person).await;
                let mut visitor = TcpStream::connect(at).await.expect("it connects");
                visitor.write_all(NOBODY).await.expect("it writes");
                answered(&mut visitor).await;
                assert!(visitor.read_u8().await.is_err(), "it goes on");
            }
        };
        let soon = tokio::time::timeout(Duration::from_secs(2), others);
        soon.await.expect("they waited");
        // What was written is there for who reads it late.
        for mut s in unread {
            answered(&mut s).await;
        }
    }
}
