//! industry-interface, as a library: the start of the program people meet
//! (N1, the design's 1, 2 and 4.1). [`run`] is one life of the program:
//! read `hello` on `ui.sock`, hold the versions to its own, bind the
//! people's listener `hello` names, answer `/health` and let every other
//! request's `Host` pick its site, and stop cleanly when asked. The binary
//! of `main.rs` only names the compiled socket and the signals.
//!
//! The program reads no setting and no secret (decision 1, the E6
//! condition, the design's 4.1): the socket path is compiled in, and
//! everything else — the listener, the origins, the factories, the caps —
//! comes from `hello` (the design's 2.4 endpoint 1). Industry owns the
//! other end of `ui.sock` and checks who calls it; the program owns the
//! people's listener and nothing public of its own (the design's 1).

pub mod serve;
pub mod sites;
pub mod unix;

use std::fmt;
use std::future::Future;
use std::io;
use std::path::Path;

use bytes::Bytes;
use http_body_util::{BodyExt, Empty};
use hyper_util::client::legacy::Client;
use hyper_util::rt::TokioExecutor;
use tehas_interface_model::hello::Hello;

use crate::unix::UiConnector;

/// The socket `industry-workshop` serves the internal API on, made by
/// systemd in a folder of root's (the design's 2.1). Compiled in: the
/// program has no setting, and the uid of the peer is what guards the
/// socket, not a token.
pub const UI_SOCK: &str = "/run/industry/ui.sock";

/// The Interface tag this binary is made from. The release cuts the tag
/// from this tree and pins it into industry's tarball (the design's 4.3),
/// so what `hello` should name is what the package version here is, and
/// anything else is an install where the two sides did not come of one
/// release.
pub const INTERFACE_TAG: &str = concat!("v", env!("CARGO_PKG_VERSION"));

/// The version of the internal API this binary speaks. It is internal and
/// changes in any release, with both sides (the design's 2.6).
pub const API_VERSION: u32 = 1;

/// Why the program did not start, or stopped.
#[derive(Debug)]
pub enum Error {
    /// `ui.sock` took no connection: industry is not up, or its socket is
    /// not here. systemd restarts the program (the design's 4.1), so this
    /// is the ordinary answer of an early boot.
    Socket(io::Error),
    /// `hello` answered something that is not the start of the API: an
    /// error status, a body that does not read.
    Hello(String),
    /// `hello` names another Interface tag or API version than this binary
    /// is: the two sides do not come of one release, which only a broken
    /// install gives (the design's 2.6). The exit code is 78.
    Version {
        /// What `hello` named: the tag and the API version.
        got: String,
        /// What this binary is.
        wanted: String,
    },
    /// The people's listener refused its address.
    Bind(io::Error),
    /// The listener stopped while it ran.
    Serve(io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Socket(e) => write!(f, "{UI_SOCK} did not answer: {e}"),
            Error::Hello(why) => write!(f, "hello: {why}"),
            Error::Version { got, wanted } => {
                write!(
                    f,
                    "a broken install: hello says {got}, this program is {wanted}"
                )
            }
            Error::Bind(e) => write!(f, "the people's listener could not bind: {e}"),
            Error::Serve(e) => write!(f, "the people's listener stopped: {e}"),
        }
    }
}

impl std::error::Error for Error {}

/// The exit code the program answers with: 78, `EX_CONFIG`, for the broken
/// pair of versions — a restart cannot mend it (the design's 2.6) — and
/// failure for the rest, which `Restart=always` works through
/// (the design's 4.1).
pub fn exit_code(error: &Error) -> u8 {
    match error {
        Error::Version { .. } => 78,
        _ => 1,
    }
}

/// One life of the program, on the compiled `ui.sock`, until `stop` ends.
pub async fn run(stop: impl Future<Output = ()> + Send + 'static) -> Result<(), Error> {
    run_from(Path::new(UI_SOCK), stop).await
}

/// [`run`] with the socket named, which is how the tests hold a fake
/// industry: the real path stays compiled in, and no setting names it.
pub async fn run_from(
    ui_sock: &Path,
    stop: impl Future<Output = ()> + Send + 'static,
) -> Result<(), Error> {
    let hello = hello(ui_sock).await?;
    check(&hello)?;
    let listener = tokio::net::TcpListener::bind(&hello.listen)
        .await
        .map_err(Error::Bind)?;
    let state = serve::State::started(&hello);
    axum::serve(listener, serve::router(state))
        .with_graceful_shutdown(stop)
        .await
        .map_err(Error::Serve)
}

/// `GET /v1/hello` once, over the socket (the design's 2.4 endpoint 1).
async fn hello(ui_sock: &Path) -> Result<Hello, Error> {
    let client = Client::builder(TokioExecutor::new()).build(UiConnector::new(ui_sock));
    let request = hyper::Request::get("http://ui.sock/v1/hello")
        .body(Empty::<Bytes>::new())
        .map_err(|e| Error::Hello(e.to_string()))?;
    let answer = client.request(request).await.map_err(|e| {
        // A refused connection is no socket: the ordinary answer of an
        // early boot, not a hello that reads badly (the design's 4.1).
        if e.is_connect() {
            Error::Socket(io::Error::new(io::ErrorKind::ConnectionRefused, e))
        } else {
            Error::Hello(format!("ui.sock: {e}"))
        }
    })?;
    if answer.status() != hyper::StatusCode::OK {
        return Err(Error::Hello(format!(
            "ui.sock: hello answered {}",
            answer.status()
        )));
    }
    let body = answer
        .into_body()
        .collect()
        .await
        .map_err(|e| Error::Hello(format!("ui.sock: {e}")))?
        .to_bytes();
    serde_json::from_slice(&body)
        .map_err(|e| Error::Hello(format!("ui.sock: hello did not read: {e}")))
}

/// The pair that must match, and only a broken install breaks: the tag
/// `hello` pins and the API version, against what this binary is
/// (the design's 2.6, 4.3). Industry's own version it names is not
/// checked: it belongs to industry, and both sides come of its tarball.
fn check(hello: &Hello) -> Result<(), Error> {
    if hello.api != API_VERSION || hello.interface != INTERFACE_TAG {
        return Err(Error::Version {
            got: format!("{} with api {}", hello.interface, hello.api),
            wanted: format!("{INTERFACE_TAG} with api {API_VERSION}"),
        });
    }
    Ok(())
}
