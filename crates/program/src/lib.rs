//! industry-interface, as a library: the start of the program people meet
//! (N1, the design's 1, 2 and 4.1). [`run_from`] is one life of the
//! program: read `hello` on `ui.sock`, hold the versions to its own, serve
//! the people's listener at the address `hello` names, answer `/health` and
//! let every other request's `Host` pick its site, and stop cleanly when asked.
//! [`run_with`] is the same life with the people's sessions mounted
//! (N6a). [`run`] is the whole program, one such life after another until it is
//! stopped, on the listener systemd hands it; a binary calls it and does nothing
//! else.
//!
//! The program reads no setting and no secret of a file (decision 1, the E6
//! condition, the design's 4.1): the socket path is compiled in, and
//! everything else — the listener's address, the origins, the factories, the
//! code host — comes from `hello` (the design's 2.4 endpoint 1). Industry owns
//! the other end of `ui.sock` and checks who calls it; the program serves the
//! people's listener and opens nothing public by itself (the design's 1).

mod arriving;
mod door;
mod handed;
mod leaving;
mod listen;
mod log;
mod looks;
mod named;
mod passed;
mod reader;
mod relay;
mod rights;
pub mod serve;
pub mod sessions;
pub mod sites;
mod start;
mod unread;
mod view_page;
pub mod views;
mod visitor;
mod web;

use std::fmt;
use std::future::Future;
use std::io;
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

use axum::Router;
use bytes::Bytes;
use http_body_util::{BodyExt, Empty, LengthLimitError, Limited};
use hyper_util::client::legacy::Client;
use hyper_util::rt::TokioExecutor;
use tehas_interface_auth::{Exchange, SignIn};
use tehas_interface_inside::UiConnector;
use tehas_interface_model::hello::{Adapter, Hello, Proxied};
use tehas_interface_pages::pages;
use tokio::sync::watch;

use crate::sessions::{Mount, Mounted, auth_from};

pub use crate::door::{CALLS_AT_ONCE, RELAYED_AT_ONCE};
pub use crate::handed::{Listener, PEOPLE_SOCKET};
pub use crate::start::run;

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
pub const API_VERSION: u32 = 2;

/// How long one `hello` round may take before the start gives up on it:
/// an industry that accepts on `ui.sock` and answers nothing is a
/// restartable failure, not a program pinned forever (the design's 4.1).
const HELLO_TIMEOUT: Duration = Duration::from_secs(5);

/// The longest `hello` that is read: a thousand factories are about 1 MiB.
const HELLO_MAX: usize = 8 << 20;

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
    /// The listener handed over is at another address than the one `hello`
    /// names. Industry writes the unit of the socket from the same setting, so
    /// this mends itself once it has written it anew.
    Address {
        /// Where the listener is.
        handed: String,
        /// What `hello` named.
        named: String,
    },
    /// The people's listener refused its address.
    Bind(io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            // The socket that was tried names itself in {e}: the tests
            // hold another path than the compiled one.
            Error::Socket(e) => write!(f, "ui.sock did not answer: {e}"),
            Error::Hello(why) => write!(f, "hello: {why}"),
            Error::Version { got, wanted } => {
                write!(
                    f,
                    "a broken install: hello says {got}, this program is {wanted}"
                )
            }
            Error::Address { handed, named } => write!(
                f,
                "the socket handed over is at {handed}, and hello says {named}: \
                 sudo industry workshop create writes the unit again"
            ),
            Error::Bind(e) => write!(f, "the people's listener could not bind: {e}"),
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

/// The stop of a life, made from the word of a [`watch`] channel: the
/// same future shape [`run_from`] asks for, from the signal task of
/// [`run`] and from the tests. The word is held, so a stop that lands
/// between attempts stops the next one at once.
pub async fn stop_word(mut stopping: watch::Receiver<bool>) {
    while !(*stopping.borrow_and_update()) {
        if stopping.changed().await.is_err() {
            return;
        }
    }
}

/// One life of the program on the socket named, until `stop` ends: the
/// listener of N1, where every path of a known site that is no file
/// waits for its pages. The caller names the socket — the binary names
/// the compiled [`UI_SOCK`], and the tests name a fake industry's path,
/// which is how they hold one: no setting names the path. The program of
/// the people mounts its sessions, and so do the tests of the sessions:
/// both go through [`run_with`]. This one binds the address `hello` names by
/// itself ([`Listener::BindsItself`]).
pub async fn run_from(
    ui_sock: &Path,
    stop: impl Future<Output = ()> + Send + 'static,
) -> Result<(), Error> {
    life(ui_sock, &Listener::BindsItself, stop, |hello, sock| {
        Ok(serve::router(serve::State::started(hello, sock)))
    })
    .await
}

/// One life of the program with the people's sessions mounted (N6a, the
/// design's 3.1 and 3.2): the same start as [`run_from`] on the same
/// socket, and beside it the sign-in family, the gate and the ending of
/// a login on a `signed-out` answer. What the run hands in is a
/// [`Mount`]: who signs people in, the bar and the clock. The sessions
/// themselves are made of `hello`, which names the landing origin and the
/// factories, so nothing but the socket and the mount's parts is known before
/// `hello` answers (the design's 4.1: no setting, no secret of a file). The binary and
/// the tests of the sessions share this one start; the binary brings
/// [`sessions::through_industry`]. `listener` says where the people's listener
/// comes from; one handed over stays open after this life.
pub async fn run_with<E: Exchange>(
    ui_sock: &Path,
    listener: &Listener,
    stop: impl Future<Output = ()> + Send + 'static,
    mount: Mount<E>,
) -> Result<(), Error> {
    let copies = Path::new(views::COPIES_FOLDER);
    run_with_copies(ui_sock, listener, stop, mount, copies).await
}

/// [`run_with`] with the folder of the annexes' copies named (N5): the
/// same life, the same start, and the `Vouched` reading its copies from
/// `copies` instead of the compiled [`views::COPIES_FOLDER`]. The binary
/// has no way to name a folder (the design's 4.1: no setting), and the
/// tests of the views name their own, as industry's tests named theirs
/// beside `FOLDER`.
pub async fn run_with_copies<E: Exchange>(
    ui_sock: &Path,
    listener: &Listener,
    stop: impl Future<Output = ()> + Send + 'static,
    mount: Mount<E>,
    copies: &Path,
) -> Result<(), Error> {
    life(ui_sock, listener, stop, |hello, sock| {
        let auth = auth_from(hello)?;
        // The clock the sign-in keeps is the clock the pages are drawn
        // at (N3a): one Mount, one moment, held by the sign-in and the
        // pages alike.
        let now = mount.clock.clone();
        let lines = log::Lines::default();
        let sign_in = SignIn::new(
            tehas_interface_auth::Given {
                auth,
                exchange: (mount.exchange)(hello),
                bar: mount.bar,
                clock: mount.clock,
                log: Box::new(move |step| lines.say(&format!("a sign-in was refused at {step}"))),
            },
            mount.size,
        );
        tokio::spawn(sweep(std::sync::Arc::downgrade(&sign_in)));
        Ok(serve::router(serve::State::started_signed(
            hello,
            sock,
            std::sync::Arc::new(Mounted::new(sign_in)),
            now,
            copies.to_path_buf(),
            mount.size,
        )))
    })
    .await
}

/// How often the program looks for sessions past their time.
const SWEEP: Duration = Duration::from_secs(60);

/// Ends the sessions past their time, so that industry hears of a handle
/// nobody comes back with. Over with the sign-in it looks after.
async fn sweep<E: Exchange>(sign_in: std::sync::Weak<SignIn<E>>) {
    loop {
        tokio::time::sleep(SWEEP).await;
        let Some(sign_in) = sign_in.upgrade() else {
            return;
        };
        sign_in.sweep();
    }
}

/// The foot's version of a page, named once per process by the first
/// `hello` it hears: the version is handed in, never compiled in (rule
/// 3), and what `hello` says industry is is what the pages say.
static SHOWN_VERSION: OnceLock<String> = OnceLock::new();

/// The code host the pages name, kept as [`SHOWN_VERSION`] is.
static SHOWN_ADAPTER: OnceLock<Adapter> = OnceLock::new();

/// The most characters of the code host's label that a page shows.
const LABEL_MAX: usize = 40;

/// `label` as the pages show it: a longer one is cut, and says so.
fn shown_label(label: &str) -> String {
    if label.chars().count() <= LABEL_MAX {
        return label.to_owned();
    }
    label.chars().take(LABEL_MAX - 1).chain(['…']).collect()
}

/// The shape of a life, shared by every start: hear the stop from the
/// first moment, read `hello`, hold the versions to this binary's own,
/// and take the people's listener at the address `hello` names. `router`
/// says what the listener answers, once it is there.
async fn life(
    ui_sock: &Path,
    listener: &Listener,
    stop: impl Future<Output = ()> + Send + 'static,
    router: impl FnOnce(&Hello, &Path) -> Result<Router, Error>,
) -> Result<(), Error> {
    // The stop as a word shared by all of the life: it must be heard
    // while `hello` is still in flight, not only once the listener is
    // up, or a stop at the worst moment waits for the round trip
    // (the design's 4.1 promises clean stops).
    let (word, stopping) = watch::channel(false);
    tokio::spawn(async move {
        stop.await;
        let _ = word.send(true);
    });
    let hello = tokio::select! {
        hello = hello(ui_sock) => hello?,
        _ = stop_word(stopping.clone()) => return Ok(()),
    };
    check_origins(&hello)?;
    sites::check_hosts(&hello).map_err(|why| Error::Hello(format!("ui.sock: {why}")))?;
    sites::check(&hello).map_err(|why| Error::Hello(format!("ui.sock: {why}")))?;
    // The pages name the version they were drawn at, and they learn it
    // from `hello` alone (the design's 2.4 endpoint 1).
    let shown = SHOWN_VERSION.get_or_init(|| hello.industry.clone());
    pages::set_version(shown);
    // The code host is industry's shipped entry, so the pages name and link
    // what `hello` says it is.
    let adapter = SHOWN_ADAPTER.get_or_init(|| Adapter {
        label: shown_label(&hello.adapter.label),
        ..hello.adapter.clone()
    });
    pages::set_adapter(&adapter.label, &adapter.web_host);
    let listener = listener.at(&hello.listen).await?;
    let router = router(&hello, ui_sock)?;
    // Said once the port is bound, so that no try before that repeats it.
    if let Some(line) = no_proxy(&hello.proxy) {
        eprintln!("industry-interface: {line}");
    }
    // The line of a life well begun: what industry said it is, once
    // the listener is there (the design's 4.3).
    eprintln!(
        "industry-interface: industry {}, interface {}, api {}",
        hello.industry, hello.interface, hello.api
    );
    listen::serve(listener, router, listen::connections(), stop_word(stopping)).await;
    Ok(())
}

/// What the log says at the start where there is no proxy to believe.
fn no_proxy(named: &Proxied) -> Option<&'static str> {
    match named {
        Proxied::By(_) => None,
        Proxied::Unnamed => Some(
            "hello names no address of the people's proxy, \
             so the limits do not tell one visitor from another",
        ),
        Proxied::Odd => Some(
            "hello names the people's proxy, but not as an address and a word, so no proxy is \
             believed: all visitors count as one and share one part of the places, and a site \
             answers by its own name alone. sudo industry workshop create gives the proxy its \
             word, and sudo industry doctor says whether it has one",
        ),
    }
}

/// `GET /v1/hello` once, over the socket, with an end to the waiting
/// (the design's 2.4 endpoint 1).
async fn hello(ui_sock: &Path) -> Result<Hello, Error> {
    match tokio::time::timeout(HELLO_TIMEOUT, hello_round(ui_sock)).await {
        Ok(round) => round,
        Err(_) => Err(Error::Hello(format!(
            "ui.sock: hello did not answer in {} s",
            HELLO_TIMEOUT.as_secs()
        ))),
    }
}

async fn hello_round(ui_sock: &Path) -> Result<Hello, Error> {
    let client = Client::builder(TokioExecutor::new()).build(UiConnector::new(ui_sock));
    let request = hyper::Request::get("http://ui.sock/v1/hello")
        .body(Empty::<Bytes>::new())
        .map_err(|e| Error::Hello(e.to_string()))?;
    let answer = client.request(request).await.map_err(|e| {
        // A connection that cannot be made at all is no socket, or no
        // one listening on it: the ordinary answer of an early boot,
        // not a hello that reads badly (the design's 4.1). The real
        // path and the io's own words ride along.
        if e.is_connect() {
            Error::Socket(io::Error::other(format!("{}: {e}", ui_sock.display())))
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
    let read = Limited::new(answer.into_body(), HELLO_MAX).collect().await;
    let body = read.map_err(|e| {
        Error::Hello(if e.is::<LengthLimitError>() {
            format!("ui.sock: hello is longer than {HELLO_MAX} bytes")
        } else {
            format!("ui.sock: {e}")
        })
    })?;
    let body = body.to_bytes();
    let unread = |e| Error::Hello(format!("ui.sock: hello did not read: {e}"));
    // The versions first, and alone: a `hello` of another release may have
    // another shape, and it is the versions that say why.
    same_release(&serde_json::from_slice(&body).map_err(unread)?)?;
    serde_json::from_slice(&body).map_err(unread)
}

/// The pair that must match, and only a broken install breaks: the tag
/// `hello` pins and the API version, against what this binary is
/// (the design's 2.6, 4.3). Industry's own version it names is not
/// checked: it belongs to industry, and both sides come of its tarball.
fn same_release(hello: &serde_json::Value) -> Result<(), Error> {
    let (Some(interface), Some(api)) = (hello["interface"].as_str(), hello["api"].as_u64()) else {
        return Err(Error::Hello(
            "ui.sock: hello names no interface and api version".to_owned(),
        ));
    };
    if api != u64::from(API_VERSION) || interface != INTERFACE_TAG {
        return Err(Error::Version {
            got: format!("{interface} with api {api}"),
            wanted: format!("{INTERFACE_TAG} with api {API_VERSION}"),
        });
    }
    Ok(())
}

/// One word against a site that would silently never match: a host
/// is a name, not a URL and not a host:port, and its origin is that
/// name's, however well the peer is trusted (the design's 1).
fn check_origins(hello: &Hello) -> Result<(), Error> {
    for origin in &hello.origins {
        if origin.host.contains(['/', ':']) {
            return Err(Error::Hello(format!(
                "ui.sock: hello names origin {}, which is no host name",
                origin.host
            )));
        }
        if !sites::is_origin_of(&origin.origin, &origin.host) {
            return Err(Error::Hello(format!(
                "ui.sock: hello names origin {:?} for {}, which is none a browser writes for it",
                origin.origin, origin.host
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use tehas_interface_fake_industry::{Answer, FakeIndustry};

    use super::*;

    #[test]
    fn a_long_label_is_cut_and_one_that_fits_is_not() {
        let fits = "é".repeat(LABEL_MAX);
        assert_eq!(shown_label(&fits), fits);
        let cut = shown_label(&format!("{fits}é"));
        assert_eq!(cut, format!("{}…", "é".repeat(LABEL_MAX - 1)));
    }

    /// The start hands the pages the label as they show it. No other test of
    /// this binary starts a life, so the label is this one's.
    #[tokio::test]
    async fn the_start_cuts_a_long_label() {
        let fake = FakeIndustry::start().await.expect("the fake binds");
        let hello = serde_json::json!({
            "industry": "x", "interface": INTERFACE_TAG, "api": API_VERSION,
            "listen": "127.0.0.1:0", "factories": [], "milestones": [],
            "origins": [{"host": "industry.example", "origin": "http://industry.example",
                "site": "landing"}],
            "adapter": {"label": "é".repeat(LABEL_MAX + 1), "web_host": "forge.example.org"},
        });
        fake.record("GET", "/v1/hello", Answer::json(&hello));
        let before = pages::adapter_label();
        let named = async move {
            while pages::adapter_label() == before {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        let life = tokio::time::timeout(Duration::from_secs(10), run_from(fake.path(), named));
        life.await.expect("no label came").expect("a clean life");
        let cut = format!("{}…", "é".repeat(LABEL_MAX - 1));
        assert_eq!(pages::adapter_label(), cut);
    }

    /// A `hello` of the most bytes there may be, and one byte more.
    #[tokio::test]
    async fn a_hello_too_long_is_not_read() {
        let head = format!(
            "{{\"interface\":\"{INTERFACE_TAG}\",\"api\":{},\"pad\":\"",
            API_VERSION + 1
        );
        for (more, why) in [(0, "with api"), (1, "is longer than 8388608 bytes")] {
            let fake = FakeIndustry::start().await.expect("the fake binds");
            let pad = "x".repeat(HELLO_MAX + more - head.len() - 2);
            let body = format!("{head}{pad}\"}}");
            assert_eq!(body.len(), HELLO_MAX + more);
            let answer = Answer::bytes(200, "application/json", body).odd();
            fake.record("GET", "/v1/hello", answer);
            let got = hello_round(fake.path()).await.expect_err("no hello");
            assert!(got.to_string().contains(why), "{got}");
        }
    }

    #[test]
    fn no_web_host_is_no_reason_not_to_start() {
        let hello = |web_host: &str| -> Hello {
            serde_json::from_value(serde_json::json!({
                "industry": "x", "interface": INTERFACE_TAG, "api": API_VERSION,
                "listen": "127.0.0.1:1", "origins": [], "factories": [], "milestones": [],
                "adapter": {"label": "", "web_host": web_host},
            }))
            .expect("a hello")
        };
        assert_eq!(sites::check_hosts(&hello("")), Ok(()));
        assert!(sites::check_hosts(&hello("a/b")).is_err());
    }
}
