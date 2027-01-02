//! The program's integration tests, one binary: each file here is a
//! module. A fake industry holds a Unix socket of its own and answers
//! `hello` on it, and the callers come to the people's listener as Caddy
//! does: raw HTTP/1.1 with a `Host` of the test's choosing.

// The files that the pages' tests share name the models as the pages do.
extern crate tehas_interface_model as interface_model;

mod another_account;
mod arriving;
#[path = "../../../pages/tests/it/support/bound.rs"]
mod bound;
mod by_proxy;
mod chat;
mod chat_presses;
mod counted;
mod door;
mod doubt;
mod files;
mod frame;
#[path = "../../../pages/tests/recorded/frozen.rs"]
mod frozen;
mod holds;
mod how_old;
mod in_a_browser;
#[path = "../../../pages/tests/it/support/line.rs"]
mod line;
mod lost_scripts;
mod menu_again;
mod named;
#[path = "../../../pages/tests/it/support/named_files.rs"]
mod named_files;
mod no_names;
mod one_menu;
#[path = "../../../pages/tests/it/support/own_browser.rs"]
mod own_browser;
mod pages;
mod pages_frozen;
mod pass_through;
mod plans;
mod press;
mod press_in_a_browser;
mod presses_in_doubt;
mod proxy_status;
mod public_names;
mod reader;
mod relay;
mod served;
mod sessions;
mod shares;
mod signed_out_since;
mod sites;
mod startup;
mod streams;
mod through_industry;
mod ticket_presses;
mod tickets;
mod two_headers;
mod view_page;
mod views;
mod waiting;
mod whose;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpSocket, TcpStream, UnixListener};
use tokio::sync::{mpsc, oneshot};

use tehas_interface_program::{Error, exit_code, run_from};

/// The code host of every `hello` here. It is not the first one shipped, so
/// a page that names that one has a fixed word in it.
pub const ADAPTER: &str = "Example Forge";
pub const ADAPTER_HOST: &str = "forge.example.org";

/// The `hello` a whole release answers: a site of each kind, a factory and
/// an annex view.
pub fn hello(listen: &str) -> Value {
    json!({
        "industry": "2.3.0-ui.1",
        "interface": tehas_interface_program::INTERFACE_TAG,
        "api": tehas_interface_program::API_VERSION,
        "listen": listen,
        "origins": [
            {"host": "industry.example", "origin": "http://industry.example", "site": "landing"},
            {"host": "chat.example", "origin": "http://chat.example", "site": "chat"},
            {"host": "acme-host.example", "origin": "http://acme-host.example", "site": "host", "factory": "acme"},
            {"host": "acme.example", "origin": "http://acme.example", "site": "factory", "factory": "acme"},
            {"host": "green-view.example", "origin": "http://green-view.example", "site": "annex-view", "annex": "green"},
        ],
        "factories": ["acme"],
        "milestones": ["acme"],
        "adapter": {"label": ADAPTER, "web_host": ADAPTER_HOST},
    })
}

/// The word of the people's proxy in these tests.
pub const WORD: &str = "5ec2e75ec2e75ec2e7";

/// The people's proxy of a `hello`, where the tests stand in its place.
pub fn proxy() -> Value {
    json!({"address": "127.0.0.1", "word": WORD})
}

/// What that proxy writes of a request that came from `address`.
pub fn from_proxy(address: &str) -> [(&str, &str); 2] {
    [
        ("x-industry-caller", address),
        ("x-industry-caller-word", WORD),
    ]
}

/// [`hello`] with every origin under `scheme` and with `port` (`":8490"`,
/// or nothing) after its name.
pub fn hello_under(listen: &str, scheme: &str, port: &str) -> Value {
    let mut hello = hello(listen);
    for origin in hello["origins"].as_array_mut().expect("the origins") {
        let host = origin["host"].as_str().expect("a host");
        origin["origin"] = json!(format!("{scheme}://{host}{port}"));
    }
    hello
}

/// A port of this test's own, as long as it keeps what it gets with it. The
/// program binds the port next, as `hello` says to. A port that was let go for
/// that could go to another test, in this process or in another, which would
/// then ask this test's program: its `/health` is as good as its own.
///
/// The socket is bound and never listens. Beside such a one Linux lets another
/// socket listen on the port when both have `SO_REUSEADDR`, as each listener of
/// tokio's has. It gives the port to nobody who asks for any.
pub fn own_port() -> (u16, TcpSocket) {
    let held = TcpSocket::new_v4().expect("no socket");
    held.set_reuseaddr(true).expect("no SO_REUSEADDR");
    let any = std::net::SocketAddr::from(([127, 0, 0, 1], 0));
    held.bind(any).expect("no free port");
    let port = held.local_addr().expect("no local address").port();
    (port, held)
}

/// This process may open many files from here on, whatever it was started with. A
/// program that is started after this serves all its connections at once, and a
/// test with more than a few needs that.
pub fn many_files() {
    let me = std::process::id().to_string();
    let set = ["--pid", &me, "--nofile=16384:"];
    let set = std::process::Command::new("prlimit").args(set).status();
    assert!(
        set.expect("no prlimit").success(),
        "it may open too few files"
    );
}

/// Waits until `there` holds, twenty seconds at the most.
pub async fn until(what: &str, there: impl Fn() -> bool) {
    let end = tokio::time::Instant::now() + Duration::from_secs(20);
    while !there() {
        assert!(tokio::time::Instant::now() < end, "it never came: {what}");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

/// The answer of the people's listener, read far enough to be held to
/// its shape: the status, the content type, the body.
pub struct Answer {
    pub status: u16,
    pub content_type: String,
    pub body: String,
}

/// One request of the people's listener, as Caddy writes it: raw HTTP/1.1,
/// its `Host` of the test's choosing, closed at the answer.
pub async fn call(port: u16, host: &str, path: &str) -> Answer {
    let mut stream = TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("no people's listener");
    stream
        .write_all(
            format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n").as_bytes(),
        )
        .await
        .expect("no write");
    let mut bytes = Vec::new();
    stream.read_to_end(&mut bytes).await.expect("no read");
    let text = String::from_utf8(bytes).expect("the answer is not text");
    let status: u16 = text
        .split_whitespace()
        .nth(1)
        .expect("no status line")
        .parse()
        .expect("no status code");
    let (head, body) = text.split_once("\r\n\r\n").expect("no end of headers");
    let content_type = head
        .lines()
        .skip(1)
        .find(|line| line.to_ascii_lowercase().starts_with("content-type:"))
        .map_or(String::new(), |line| {
            line.split_once(':')
                .map_or("", |(_, value)| value)
                .trim()
                .to_string()
        });
    Answer {
        status,
        content_type,
        body: body.to_string(),
    }
}

/// Hold one answer to the shape of the design's 2.6: an RFC 9457
/// problem, its type naming the kind, on `application/problem+json`.
/// The whole of 9457's members the program promises: type, title, status.
pub fn hold_problem(answer: &Answer, status: u16, kind: &str, title: &str) {
    assert_eq!(answer.status, status);
    assert_eq!(
        answer.content_type, "application/problem+json",
        "a problem that is not a problem"
    );
    let problem: Value = serde_json::from_str(&answer.body)
        .unwrap_or_else(|e| panic!("the {kind} answer is no JSON: {e}: {}", answer.body));
    assert_eq!(
        problem["type"],
        format!("https://interface.tehas/problems/{kind}"),
        "the problem does not name itself"
    );
    assert_eq!(problem["title"], title);
    assert_eq!(problem["status"], status);
}

/// Is this our program's listener: the word `ok` in plain text on
/// `/health`, from any `Host`.
pub(crate) async fn answers_our_health(port: u16) -> bool {
    let answer = call(port, "health-check.nobody", "/health").await;
    answer.status == 200
        && answer.content_type == "text/plain; charset=utf-8"
        && answer.body == "ok"
}

/// A page without the mark of the program's run, which is the program's own and
/// another one at each start, and without the mark of the rights it was drawn by.
fn unmarked(page: &str) -> String {
    let without = |page: &str, mark: &str| {
        let (before, after) = page.split_once(mark)?;
        let (_, after) = after.split_once('"').expect("its end");
        Some(format!("{before}{after}"))
    };
    let page = without(page, " data-run=\"").expect("a mark");
    without(&page, " data-seen=\"").unwrap_or(page)
}

/// How the fake answers once the door is opened: the three shapes std5
/// R6 asks of a port — answers, answers oddly, and answers never.
#[derive(Clone)]
enum Mode {
    /// `GET /v1/hello` gets the document, anything else 500.
    Answers(String),
    /// `GET /v1/hello` gets the first, and anything else the second as it is
    /// written: a whole answer, head and body, byte for byte.
    Writes(String, &'static str),
    /// Industry is up and nothing is right: every request 500s.
    Silent,
    /// Industry is up and stuck: the connection is held, nothing read,
    /// nothing answered.
    Hangs,
}

/// A fake industry: `ui.sock` of its own, answering `hello` as the design's
/// 2.4 endpoint 1 says. `broken` answers nothing well: no start is here.
/// `hanging` answers nothing at all.
pub struct FakeIndustry {
    pub path: PathBuf,
    /// Connections the accept loop has taken: how a test knows the
    /// `hello` round is in flight.
    pub connections: Arc<AtomicUsize>,
    /// A word to the accept loop: it lets the task end with the test.
    stop: mpsc::UnboundedSender<()>,
}

static SOCKETS: AtomicU32 = AtomicU32::new(0);

impl FakeIndustry {
    /// A socket that answers `GET /v1/hello` with `hello`, and anything
    /// else with 500.
    pub async fn new(hello: Value) -> FakeIndustry {
        FakeIndustry::build(Mode::Answers(hello.to_string())).await
    }

    /// A socket that answers `hello`, and writes `answer` for anything else.
    pub async fn writing(hello: Value, answer: &'static str) -> FakeIndustry {
        FakeIndustry::build(Mode::Writes(hello.to_string(), answer)).await
    }

    /// A socket where industry is up and `hello` is not: every request,
    /// the hello one included, answers 500.
    pub async fn broken() -> FakeIndustry {
        FakeIndustry::build(Mode::Silent).await
    }

    /// A socket that accepts and says nothing, industry up and stuck:
    /// the shape that holds `hello` in flight until its timeout, and
    /// the shape a stop must be heard in.
    pub async fn hanging() -> FakeIndustry {
        FakeIndustry::build(Mode::Hangs).await
    }

    async fn build(mode: Mode) -> FakeIndustry {
        let n = SOCKETS.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "tehas-interface-n1-{}-{n}.sock",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).expect("no fake ui.sock");
        let connections = Arc::new(AtomicUsize::new(0));
        let taken = Arc::clone(&connections);
        let (stop, mut stopped) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = stopped.recv() => return,
                    accepted = listener.accept() => {
                        let Ok((stream, _)) = accepted else { return };
                        taken.fetch_add(1, Ordering::Relaxed);
                        let mode = mode.clone();
                        tokio::spawn(async move {
                            if let Mode::Hangs = mode {
                                // Up and stuck: the door is open and
                                // nobody home. The stream is held, the
                                // task waits forever, and the runtime
                                // ends it with the test.
                                let _held = stream;
                                std::future::pending::<()>().await;
                                return;
                            }
                            let mut stream = stream;
                            // The request line and headers, to know what
                            // is asked. The whole of it, read by byte:
                            // the requests here are one line and a few
                            // headers.
                            let mut request: Vec<u8> = Vec::new();
                            let mut byte = [0u8; 1];
                            while !request.ends_with(b"\r\n\r\n") {
                                match stream.read(&mut byte).await {
                                    Ok(0) | Err(_) => return,
                                    Ok(_) => request.push(byte[0]),
                                }
                                if request.len() > 65_536 {
                                    return;
                                }
                            }
                            let asked_hello = String::from_utf8_lossy(&request)
                                .lines()
                                .next()
                                .is_some_and(|line| line.starts_with("GET /v1/hello"));
                            if let (Mode::Writes(_, answer), false) = (&mode, asked_hello) {
                                let _ = stream.write_all(answer.as_bytes()).await;
                                let _ = stream.shutdown().await;
                                return;
                            }
                            let (status, reason, body) = match (&mode, asked_hello) {
                                (Mode::Answers(document) | Mode::Writes(document, _), true) => {
                                    (200, "OK", document.clone())
                                }
                                _ => (500, "Internal Server Error", "{}".to_string()),
                            };
                            let answer = format!(
                                "HTTP/1.1 {status} {reason}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                                body.len()
                            );
                            let _ = stream.write_all(answer.as_bytes()).await;
                            let _ = stream.shutdown().await;
                        });
                    }
                }
            }
        });
        FakeIndustry {
            path,
            connections,
            stop,
        }
    }
}

impl Drop for FakeIndustry {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        let _ = std::fs::remove_file(&self.path);
    }
}

/// The program, run: `hello` answered and the people's listener open. It
/// holds its fake industry: the socket lives as long as the run does.
pub struct Started {
    pub port: u16,
    _held: TcpSocket,
    stop: Option<oneshot::Sender<()>>,
    life: Option<tokio::task::JoinHandle<Result<(), Error>>>,
    industry: Option<FakeIndustry>,
}

impl Started {
    /// Start the program against a fake industry whose `hello` is
    /// `hello_for` of the port the run is given: the port is asked for
    /// first and named into the document, because the program binds
    /// exactly what `hello` says to.
    pub async fn against(hello_for: impl Fn(u16) -> Value) -> Started {
        Started::over(async |port| FakeIndustry::new(hello_for(port)).await).await
    }

    /// Start the program over the industry that `industry_for` makes for the
    /// port the run is given.
    pub async fn over(industry_for: impl AsyncFn(u16) -> FakeIndustry) -> Started {
        for _ in 0..3 {
            let (port, held) = own_port();
            let industry = industry_for(port).await;
            let (stop, stopped) = oneshot::channel();
            let stop_future = async move {
                let _ = stopped.await;
            };
            let path = industry.path.clone();
            let life = tokio::spawn(async move { run_from(&path, stop_future).await });
            // The port opens only after the hello round and the bind, and
            // the word on `/health` says the one who opened it is our
            // program.
            if wait_for(port).await && answers_our_health(port).await {
                return Started {
                    port,
                    _held: held,
                    stop: Some(stop),
                    life: Some(life),
                    industry: Some(industry),
                };
            }
            // Nothing opened it. Stop the attempt and ask for another port.
            let _ = stop.send(());
            let _ = life.await;
        }
        panic!("the people's listener never opened");
    }

    /// One request of the listener, with the `Host` named.
    pub async fn get(&self, host: &str, path: &str) -> Answer {
        call(self.port, host, path).await
    }

    /// Ask it to stop, and hold it to the answer: a clean 0.
    pub async fn stop(mut self) {
        let _ = self.stop.take().expect("already stopped").send(());
        let life = self.life.take().expect("already stopped");
        life.await
            .expect("the program died")
            .expect("the program stopped badly");
        drop(self.industry.take());
    }
}

/// Undo the chunked framing of an answer: size, bytes, and on to the
/// next, until the zero that ends the body.
fn dechunk(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut rest = bytes;
    loop {
        let nl = rest
            .windows(2)
            .position(|w| w == b"\r\n")
            .expect("a chunked answer ends its framing");
        let size = usize::from_str_radix(
            std::str::from_utf8(&rest[..nl]).expect("a chunk size is hex"),
            16,
        )
        .expect("a chunk size reads");
        if size == 0 {
            return out;
        }
        let body_at = nl + 2;
        assert!(
            rest.len() >= body_at + size + 2,
            "a chunk is cut off mid-frame"
        );
        out.extend_from_slice(&rest[body_at..body_at + size]);
        assert_eq!(
            &rest[body_at + size..body_at + size + 2],
            b"\r\n",
            "no chunk end"
        );
        rest = &rest[body_at + size + 2..];
    }
}

/// Until the port opens, with the panic spelled out: the caller decides
/// what a no costs, when it has a timeout around this.
pub async fn wait_open(port: u16) {
    assert!(wait_for(port).await, "the people's listener never opened");
}

/// Poll the port until it opens, a second at most.
pub(crate) async fn wait_for(port: u16) -> bool {
    for _ in 0..100 {
        if TcpStream::connect(("127.0.0.1", port)).await.is_ok() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    false
}
