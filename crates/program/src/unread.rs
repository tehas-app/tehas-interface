//! An answer that nobody reads holds no connection for good (the plan's 2.7).
//!
//! What is written waits when the other end does not read: first in the
//! system's buffers, and then here. [`Unread`] stands around the connection and
//! sees each write that has to wait. From the first one on it looks every
//! [`PERIOD`], and breaks the connection off when the other end took less than
//! [`LEAST`] in it. Once all is written nothing is counted, so a stream that
//! has nothing to say may stay open for as long as it likes.

use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::time::{Instant, Sleep, sleep};

use crate::leaving::Leaving;

/// How often the other end is looked at while a write waits. Long, since the
/// system shows what is read in steps: by a measurement over loopback up to
/// 360 KB are read before there is room again, or before its count of what is
/// not taken yet falls. So who reads 3.5 KB a second here is safe. Behind a proxy
/// its buffers come on top: up to 1.7 MB are read before it takes more from here,
/// which makes 14 KB a second, for answers larger than those buffers (3 to 5.6 MB
/// in that measurement). The proxy takes a smaller one whole.
pub(crate) const PERIOD: Duration = Duration::from_secs(120);
/// What it has to take in each of them, in bytes.
pub(crate) const LEAST: usize = 64 << 10;

/// A connection that breaks off when its other end does not read.
pub(crate) struct Unread<S> {
    stream: S,
    /// The places of the answers that are written now.
    leaving: Leaving,
    /// The end of the period, while a write waits.
    until: Option<Pin<Box<Sleep>>>,
    /// What was taken in this period.
    taken: usize,
}

impl<S> Unread<S> {
    pub(crate) fn new(stream: S, leaving: Leaving) -> Unread<S> {
        Unread {
            stream,
            leaving,
            until: None,
            taken: 0,
        }
    }

    /// `write`, looked at: an error when it waits and the period is over with
    /// too little taken.
    fn looked_at(
        &mut self,
        cx: &mut Context<'_>,
        write: Poll<io::Result<usize>>,
    ) -> Poll<io::Result<usize>> {
        if let Poll::Ready(done) = write {
            self.taken += done.as_ref().map_or(0, |n| *n);
            return Poll::Ready(done);
        }
        let until = self.until.get_or_insert_with(|| {
            self.taken = 0;
            Box::pin(sleep(PERIOD))
        });
        // Polled again after a new period begins, so that its end wakes us.
        while until.as_mut().poll(cx).is_ready() {
            if self.taken < LEAST {
                let why = "the other end does not read";
                return Poll::Ready(Err(io::Error::new(io::ErrorKind::TimedOut, why)));
            }
            self.taken = 0;
            until.as_mut().reset(Instant::now() + PERIOD);
        }
        Poll::Pending
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for Unread<S> {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        let write = Pin::new(&mut this.stream).poll_write(cx, bytes);
        this.looked_at(cx, write)
    }

    fn poll_write_vectored(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        parts: &[io::IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        let write = Pin::new(&mut this.stream).poll_write_vectored(cx, parts);
        this.looked_at(cx, write)
    }

    fn is_write_vectored(&self) -> bool {
        self.stream.is_write_vectored()
    }

    /// hyper flushes once it has written all it has, and not before.
    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        let flushed = Pin::new(&mut this.stream).poll_flush(cx);
        if flushed.is_ready() {
            this.until = None;
            this.leaving.clear();
        }
        flushed
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().stream).poll_shutdown(cx)
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for Unread<S> {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        into: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().stream).poll_read(cx, into)
    }
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream, duplex};

    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    /// The writing side, and the other end, with 1 KiB between them.
    fn pair() -> (Unread<DuplexStream>, DuplexStream) {
        let (ours, theirs) = duplex(1024);
        (Unread::new(ours, Leaving::default()), theirs)
    }

    /// Writes `length` bytes as hyper does, and flushes.
    async fn say(to: &mut Unread<DuplexStream>, length: usize) -> io::Result<()> {
        to.write_all(&vec![b'x'; length]).await?;
        to.flush().await
    }

    /// `what`, within a day of the tests' clock: a wait for good fails too.
    async fn within<T>(what: impl Future<Output = T>) -> T {
        let day = tokio::time::timeout(86_400 * SECOND, what);
        day.await.expect("it never ended")
    }

    /// `times` times reads `length` bytes, `every` so long.
    async fn read(from: &mut DuplexStream, times: usize, length: usize, every: Duration) {
        let mut into = vec![0; length];
        for _ in 0..times {
            sleep(every).await;
            if from.read_exact(&mut into).await.is_err() {
                return;
            }
        }
    }

    #[tokio::test(start_paused = true)]
    async fn who_reads_nothing_is_gone_after_one_period() {
        let (mut ours, _theirs) = pair();
        let began = Instant::now();
        let end = within(say(&mut ours, 4096))
            .await
            .expect_err("it was written");
        assert_eq!(end.kind(), io::ErrorKind::TimedOut);
        assert_eq!(began.elapsed().as_secs(), 120);
    }

    #[tokio::test(start_paused = true)]
    async fn who_reads_a_byte_now_and_then_is_gone_too() {
        let (mut ours, mut theirs) = pair();
        let began = Instant::now();
        let trickle = read(&mut theirs, usize::MAX, 1, 29 * SECOND);
        tokio::select! {
            end = say(&mut ours, 1 << 20) => assert!(end.is_err()),
            () = trickle => unreachable!(),
        }
        assert_eq!(began.elapsed().as_secs(), 120);
    }

    /// 1 MiB at 1 KiB a second is seventeen minutes. It comes whole.
    #[tokio::test(start_paused = true)]
    async fn who_reads_slowly_has_the_whole_answer() {
        let (mut ours, mut theirs) = pair();
        let began = Instant::now();
        let slow = read(&mut theirs, 1024, 1 << 10, SECOND);
        let (said, ()) = within(async { tokio::join!(say(&mut ours, 1 << 20), slow) }).await;
        said.expect("it was broken off");
        assert!(began.elapsed() > 1000 * SECOND);
    }

    /// Who read enough and then stops is gone at the end of the next period.
    #[tokio::test(start_paused = true)]
    async fn who_stops_reading_is_gone_within_two_periods() {
        let (mut ours, mut theirs) = pair();
        let began = Instant::now();
        let read = read(&mut theirs, 10, 10 << 10, SECOND);
        let (said, ()) = within(async { tokio::join!(say(&mut ours, 1 << 20), read) }).await;
        assert!(said.is_err());
        assert_eq!(began.elapsed().as_secs(), 240);
    }

    /// An open stream with nothing to say is left alone, also after a write
    /// that had to wait, and that time does not count for the next one.
    #[tokio::test(start_paused = true)]
    async fn a_quiet_stream_stays_open() {
        let (mut ours, mut theirs) = pair();
        for _ in 0..3 {
            let read = read(&mut theirs, 1, 2048, 20 * SECOND);
            let (said, ()) = within(async { tokio::join!(say(&mut ours, 2048), read) }).await;
            said.expect("it was broken off");
            // As hyper does, the reading side is asked meanwhile.
            let mut byte = [0];
            let quiet = tokio::time::timeout(3600 * SECOND, ours.read(&mut byte));
            assert!(quiet.await.is_err());
        }
    }

    /// 500 bytes a second are 60,000 in a period, and 600 are 72,000.
    #[tokio::test(start_paused = true)]
    async fn the_least_is_64_kib() {
        for (piece, whole) in [(500, false), (600, true)] {
            let (mut ours, mut theirs) = pair();
            let trickle = read(&mut theirs, usize::MAX, piece, SECOND);
            let said = within(async {
                tokio::select! {
                    said = say(&mut ours, 1 << 20) => said,
                    () = trickle => unreachable!(),
                }
            });
            assert_eq!(said.await.is_ok(), whole, "{piece}");
        }
    }

    /// What was taken in an earlier wait does not count for the next one.
    #[tokio::test(start_paused = true)]
    async fn a_new_wait_counts_from_nothing() {
        let (mut ours, mut theirs) = pair();
        let read = read(&mut theirs, 100, 1 << 10, SECOND);
        let (said, ()) = within(async { tokio::join!(say(&mut ours, 100 << 10), read) }).await;
        said.expect("it was broken off");
        let began = Instant::now();
        assert!(within(say(&mut ours, 4096)).await.is_err());
        assert_eq!(began.elapsed().as_secs(), 120);
    }
}
