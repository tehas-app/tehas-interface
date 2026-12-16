//! The road to `ui.sock`: HTTP/1.1 over a Unix stream socket, as hyper
//! serves it (the design's 2.1). The path is compiled in; no setting names
//! the socket and no secret guards it. What guards it is the peer's uid,
//! which `industry-workshop` checks on accept, and which is what lets the
//! program alone onto `ui.sock` (the design's 2.1).
//!
//! `crates/program` carries the same road in its own `unix` module, for
//! the `hello` of the start (N1). This one is the client's, for the calls
//! of a running life; the two are one file again when the pair ships and
//! the program's `hello` asks this client (N10).

use std::future::Future;
use std::io;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::task::{Context, Poll};

use hyper::Uri;
use hyper_util::rt::TokioIo;
use tokio::net::UnixStream;
use tower_service::Service;

/// The connector hyper asks for a request: it connects the compiled
/// `ui.sock`, ignoring the `Uri`'s host — the authority on the request URI
/// only names the peer for hyper's bookkeeping (the design's 2.1), and for
/// a call of the public family (endpoint 32) it carries the people's
/// `Host` on to industry (the design's 2.5).
#[derive(Clone, Debug)]
pub struct UiConnector {
    path: PathBuf,
}

impl UiConnector {
    /// A connector that reaches `ui.sock` at `path`.
    pub fn new(path: impl AsRef<Path>) -> UiConnector {
        UiConnector {
            path: path.as_ref().to_path_buf(),
        }
    }
}

impl Service<Uri> for UiConnector {
    /// The stream as hyper wants it: bytes in, bytes out, no TLS.
    type Response = TokioIo<UnixStream>;
    type Error = io::Error;
    type Future = Pin<Box<dyn Future<Output = Result<Self::Response, Self::Error>> + Send>>;

    fn poll_ready(&mut self, _: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, _: Uri) -> Self::Future {
        let path = self.path.clone();
        Box::pin(async move { UnixStream::connect(&path).await.map(TokioIo::new) })
    }
}
