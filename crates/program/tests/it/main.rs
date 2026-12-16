//! The program's integration tests, one binary: each file here is a
//! module. A fake industry holds a Unix socket of its own and answers
//! `hello` on it, and the callers come to the people's listener as Caddy
//! does: raw HTTP/1.1 with a `Host` of the test's choosing.

mod sites;
mod startup;

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, UnixListener};
use tokio::sync::{mpsc, oneshot};

use tehas_interface_program::{Error, exit_code, run_from};

/// The `hello` a whole release answers: a site of each kind, a factory and
/// an annex view, the caps of the design's 2.2.
pub fn hello(listen: &str) -> Value {
    json!({
        "industry": "2.3.0-ui.1",
        "interface": tehas_interface_program::INTERFACE_TAG,
        "api": tehas_interface_program::API_VERSION,
        "listen": listen,
        "origins": [
            {"host": "industry.example", "site": "landing"},
            {"host": "chat.example", "site": "chat"},
            {"host": "acme-host.example", "site": "host", "factory": "acme"},
            {"host": "green-view.example", "site": "annex-view", "annex": "green"},
        ],
        "factories": ["acme"],
        "limits": {"say_body_max": 27_000_000_u64},
    })
}

/// A port nobody holds: bind 0, ask, let go. The program binds it next,
/// as `hello` says to.
pub fn free_port() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("no free port");
    listener.local_addr().expect("no local address").port()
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
/// `/health`, from any `Host`. A stranger that took the port between
/// the ask and the bind says otherwise.
async fn answers_our_health(port: u16) -> bool {
    let answer = call(port, "health-check.nobody", "/health").await;
    answer.status == 200
        && answer.content_type == "text/plain; charset=utf-8"
        && answer.body == "ok"
}

/// A fake industry: `ui.sock` of its own, answering `hello` as the design's
/// 2.4 endpoint 1 says. `broken` answers nothing well: no start is here.
pub struct FakeIndustry {
    pub path: PathBuf,
    /// A word to the accept loop: it lets the task end with the test.
    stop: mpsc::UnboundedSender<()>,
}

static SOCKETS: AtomicU32 = AtomicU32::new(0);

impl FakeIndustry {
    /// A socket that answers `GET /v1/hello` with `hello`, and anything
    /// else with 500.
    pub async fn new(hello: Value) -> FakeIndustry {
        FakeIndustry::build(Some(hello)).await
    }

    /// A socket where industry is up and `hello` is not: every request,
    /// the hello one included, answers 500.
    pub async fn broken() -> FakeIndustry {
        FakeIndustry::build(None).await
    }

    async fn build(hello: Option<Value>) -> FakeIndustry {
        let n = SOCKETS.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "tehas-interface-n1-{}-{n}.sock",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).expect("no fake ui.sock");
        let document = hello.map(|hello| hello.to_string());
        let (stop, mut stopped) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = stopped.recv() => return,
                    accepted = listener.accept() => {
                        let Ok((mut stream, _)) = accepted else { return };
                        let document = document.clone();
                        tokio::spawn(async move {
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
                            let (status, reason, body) = match (&document, asked_hello) {
                                (Some(document), true) => (200, "OK", document.clone()),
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
        FakeIndustry { path, stop }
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
        for _ in 0..3 {
            let port = free_port();
            let industry = FakeIndustry::new(hello_for(port)).await;
            let (stop, stopped) = oneshot::channel();
            let stop_future = async move {
                let _ = stopped.await;
            };
            let path = industry.path.clone();
            let life = tokio::spawn(async move { run_from(&path, stop_future).await });
            // The port opens only after the hello round and the bind, and
            // the word on `/health` says the one who opened it is our
            // program: another thing that grabbed the freed port between
            // the ask and the bind says otherwise, and the attempt is
            // had again.
            if wait_for(port).await && answers_our_health(port).await {
                return Started {
                    port,
                    stop: Some(stop),
                    life: Some(life),
                    industry: Some(industry),
                };
            }
            // Nothing bound it, or the wrong thing did. Stop the attempt
            // and ask for another port.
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

/// Until the port opens, with the panic spelled out: the caller decides
/// what a no costs, when it has a timeout around this.
pub async fn wait_open(port: u16) {
    assert!(wait_for(port).await, "the people's listener never opened");
}

/// Poll the port until it opens, a second at most.
async fn wait_for(port: u16) -> bool {
    for _ in 0..100 {
        if TcpStream::connect(("127.0.0.1", port)).await.is_ok() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    false
}
