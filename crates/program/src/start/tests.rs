//! The loop by a paused clock, and the whole program on a fake industry's
//! socket, in a process of its own.

use std::io::{BufRead, BufReader};
use std::net::SocketAddr;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use tehas_interface_fake_industry::{Answer, FakeIndustry};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpSocket, TcpStream};

use super::*;

fn no_socket() -> Error {
    Error::Socket(io::Error::other("no socket"))
}

fn port_in_use() -> Error {
    Error::Bind(io::Error::other("in use"))
}

fn broken() -> Error {
    let (got, wanted) = ("v1 with api 1".to_owned(), "v2 with api 1".to_owned());
    Error::Version { got, wanted }
}

/// What a program did: the second of each try, its lines with theirs, its code
/// and the second of its end.
struct Did {
    tries: Vec<f64>,
    lines: Vec<(f64, String)>,
    code: u8,
    took: f64,
}

/// A program whose lives are `life`, by their number from 0, that is stopped
/// after `stop` seconds.
async fn program<L>(stop: f64, life: impl Fn(usize) -> L) -> Did
where
    L: Future<Output = Result<(), Error>>,
{
    let (word, stopping) = watch::channel(false);
    let began = Instant::now();
    let at = || began.elapsed().as_secs_f64();
    let (mut tries, mut lines) = (Vec::new(), Vec::new());
    let runs = async {
        let lives = lives(
            Path::new("/run/x.sock"),
            stopping,
            |_| {
                tries.push(at());
                life(tries.len() - 1)
            },
            |line| lines.push((at(), line.to_owned())),
        );
        (lives.await, at())
    };
    let stops = async {
        tokio::time::sleep(Duration::from_secs_f64(stop)).await;
        let _ = word.send(true);
    };
    // `biased`: a stop in the moment a pause ends has come when the loop looks.
    let both = async { tokio::join!(biased; stops, runs) };
    // By the paused clock: a program that no stop ends fails, and does not hang.
    let both = tokio::time::timeout(Duration::from_secs(36_000), both).await;
    let ((), (code, took)) = both.expect("the stop did not end it");
    Did {
        tries,
        lines,
        code,
        took,
    }
}

#[tokio::test(start_paused = true)]
async fn a_stop_during_a_pause_ends_the_program_at_once() {
    // In a short pause, and in a long one.
    for stop in [0.5, 70.25, 95.0] {
        let did = program(stop, async |_| Err(no_socket())).await;
        assert_eq!((did.code, did.took), (0, stop));
        assert!(did.tries.iter().all(|at| *at < stop), "{:?}", did.tries);
    }
}

#[tokio::test(start_paused = true)]
async fn a_stop_in_the_moment_a_pause_ends_starts_nothing_new() {
    // Many times, as chance could choose either.
    for _ in 0..32 {
        let did = program(1.5, async |_| Err(no_socket())).await;
        assert_eq!((did.code, did.tries), (0, vec![0.0]));
    }
}

#[tokio::test(start_paused = true)]
async fn it_tries_again_soon_for_a_minute_and_then_every_thirty_seconds() {
    let did = program(200.0, async |_| Err(no_socket())).await;
    let gaps: Vec<f64> = did.tries.windows(2).map(|t| t[1] - t[0]).collect();
    let soon = gaps.iter().take_while(|gap| **gap < 2.0).count();
    assert!(gaps[..soon].iter().all(|gap| *gap > 1.4), "{gaps:?}");
    assert!((58.0..=62.0).contains(&did.tries[soon]), "{:?}", did.tries);
    let long = &gaps[soon..];
    assert_eq!(long.len(), 4, "{gaps:?}");
    assert!(long.iter().all(|gap| (gap - 30.0).abs() < 0.1), "{gaps:?}");
    // One line for the minute, and one for each try after it.
    let (at, lines): (Vec<_>, Vec<_>) = did.lines.into_iter().unzip();
    assert_eq!(at[0], 0.0);
    assert_eq!(at[1..], did.tries[soon..]);
    let first = "ui.sock did not answer: no socket; /run/x.sock is asked again 1.5 seconds \
                 after a try ended, and after the first minute 30 seconds";
    assert_eq!(lines[0], first);
    for line in &lines[1..] {
        assert_eq!(line, "ui.sock did not answer: no socket");
    }
}

/// A start that takes its time, as one whose `hello` does not come, counts.
#[tokio::test(start_paused = true)]
async fn the_minute_is_of_the_clock_and_not_of_the_pauses() {
    let slow = async |_| {
        tokio::time::sleep(Duration::from_secs(5)).await;
        Err(no_socket())
    };
    let did = program(100.0, slow).await;
    assert!((did.tries[1] - 6.5).abs() < 0.1, "{:?}", did.tries);
    let last = did.tries.windows(2).position(|t| t[1] - t[0] > 30.0);
    let last = did.tries[last.expect("no long pause")];
    assert!((53.0..=62.0).contains(&last), "{:?}", did.tries);
}

#[tokio::test(start_paused = true)]
async fn another_reason_within_the_minute_is_said_at_once() {
    // No socket twice, a port in use twice, and no socket again.
    let life = async |n| match n {
        2 | 3 => Err(port_in_use()),
        _ => Err(no_socket()),
    };
    let did = program(30.0, life).await;
    let (at, lines): (Vec<_>, Vec<_>) = did.lines.into_iter().unzip();
    assert_eq!(at, [did.tries[0], did.tries[2], did.tries[4]], "{lines:?}");
    let then = [port_in_use().to_string(), no_socket().to_string()];
    assert_eq!(lines[1..], then);
}

#[tokio::test(start_paused = true)]
async fn a_broken_install_ends_it_with_78_and_one_line() {
    // At once, and after a failure that a next try may mend.
    for good in [0, 2] {
        let life = async |n| Err(if n < good { no_socket() } else { broken() });
        let did = program(200.0, life).await;
        assert_eq!((did.code, did.tries.len()), (78, good + 1));
        let last = did.lines.last().expect("a line");
        assert_eq!(last.1, broken().to_string());
        assert_eq!(did.lines.len(), 1 + usize::from(good > 0));
    }
}

#[tokio::test(start_paused = true)]
async fn a_life_that_ends_well_ends_the_program() {
    let did = program(200.0, async |_| Ok(())).await;
    assert_eq!((did.code, did.tries.len(), did.lines.len()), (0, 1, 0));
}

/// Names the socket to [`the_program_itself`].
const SOCKET: &str = "TEHAS_INTERFACE_TEST_SOCKET";

/// Not a test of its own: the process that [`Running`] starts.
#[test]
fn the_program_itself() {
    if let Some(socket) = std::env::var_os(SOCKET) {
        let code = run_on(Path::new(&socket));
        eprintln!("ended {code:?}");
    }
}

/// [`run_on`] in a process of its own, so that it has signals and a log.
struct Running {
    process: Child,
    log: Arc<Mutex<Vec<String>>>,
}

impl Running {
    fn on(fake: &FakeIndustry) -> Running {
        let mut process = Command::new(std::env::current_exe().expect("this binary"))
            .args(["--exact", "start::tests::the_program_itself", "--nocapture"])
            .env(SOCKET, fake.path())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .expect("it does not start");
        let stderr = BufReader::new(process.stderr.take().expect("its log"));
        let log = Arc::new(Mutex::new(Vec::new()));
        let lines = Arc::clone(&log);
        std::thread::spawn(move || {
            for line in stderr.lines().map_while(Result::ok) {
                lines.lock().expect("the log").push(line);
            }
        });
        Running { process, log }
    }

    /// Its lines, once one of them has `word` in it.
    async fn says(&self, word: &str) -> Vec<String> {
        let log = || self.log.lock().expect("the log").clone();
        let said = || log().iter().any(|line| line.contains(word));
        until(&format!("a line with {word:?}"), said).await;
        log()
    }

    fn stop(&self) {
        let id = self.process.id().to_string();
        let sent = Command::new("kill").args(["-TERM", &id]).status();
        assert!(sent.expect("no kill").success());
    }

    /// Waits for its end: the lines before it, and the code.
    async fn ends(self) -> (Vec<String>, String) {
        let mut log = self.says("ended ").await;
        let code = log.pop().expect("the code");
        (log, code)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

async fn until(what: &str, is: impl Fn() -> bool) {
    for _ in 0..2000 {
        if is() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("this did not come: {what}");
}

fn ended(code: u8) -> String {
    format!("ended {:?}", ExitCode::from(code))
}

/// A socket on `at`, which another one may listen on while this one does not.
fn bound(at: SocketAddr) -> TcpSocket {
    let socket = TcpSocket::new_v4().expect("no socket");
    socket.set_reuseaddr(true).expect("no SO_REUSEADDR");
    socket.bind(at).expect("no port");
    socket
}

/// A fake industry, and the port its `hello` names: the test's own while it
/// keeps the socket.
async fn industry(api: u32) -> (FakeIndustry, TcpSocket) {
    let port = bound(SocketAddr::from(([127, 0, 0, 1], 0)));
    let listen = port.local_addr().expect("its address").to_string();
    let fake = FakeIndustry::start().await.expect("the fake binds");
    let hello: Value = json!({
        "industry": "x", "interface": crate::INTERFACE_TAG, "api": api,
        "listen": listen, "factories": [], "milestones": [],
        "origins": [{"host": "industry.example", "origin": "http://industry.example",
            "site": "landing"}],
        "adapter": {"label": "Example Forge", "web_host": "forge.example.org"},
    });
    fake.record("GET", "/v1/hello", Answer::json(&hello));
    fake.record_people("acme");
    (fake, port)
}

/// A port in use is said, and that the start went well only once the port is
/// bound. Then people can sign in, and a stop ends the program.
#[tokio::test]
async fn it_says_that_a_port_is_in_use_and_begins_once_it_is_free() {
    let (fake, port) = industry(crate::API_VERSION).await;
    let at = port.local_addr().expect("its address");
    let taken = bound(at).listen(1).expect("no listener");
    let running = Running::on(&fake);
    until("a second try", || fake.arrived("GET", "/v1/hello") >= 2).await;
    let log = running.says("could not bind").await;
    assert_eq!(log.len(), 1, "{log:?}");
    let socket = format!("; {} is asked again", fake.path().display());
    assert!(log[0].contains(&socket), "{log:?}");

    drop(taken);
    let log = running.says("industry-interface: industry x, ").await;
    assert_eq!(log.len(), 2, "{log:?}");

    let mut stream = TcpStream::connect(at).await.expect("no listener");
    let ask = "GET /auth/signin?back=%2F HTTP/1.1\r\nHost: industry.example\r\n\
               Connection: close\r\n\r\n";
    stream.write_all(ask.as_bytes()).await.expect("no request");
    let mut answer = String::new();
    let read = stream.read_to_string(&mut answer);
    let read = tokio::time::timeout(Duration::from_secs(4), read).await;
    read.expect("no answer").expect("no answer");
    assert!(answer.starts_with("HTTP/1.1 303 "), "{answer}");
    assert_eq!(fake.arrived("POST", "/v1/people/link"), 1);

    running.stop();
    let (log, code) = running.ends().await;
    assert_eq!((log.len(), code), (2, ended(0)), "{log:?}");
}

#[tokio::test]
async fn a_stop_while_hello_does_not_come_ends_the_program() {
    let fake = FakeIndustry::silent().await.expect("the fake binds");
    let running = Running::on(&fake);
    until("a try", || fake.connections() > 0).await;
    running.stop();
    let (log, code) = running.ends().await;
    // A `hello` that was waited for to its end would have its line.
    assert_eq!((log.len(), code), (0, ended(0)), "{log:?}");
}

#[tokio::test]
async fn a_broken_install_is_the_78_of_the_program() {
    let (fake, _port) = industry(crate::API_VERSION + 1).await;
    let (log, code) = Running::on(&fake).ends().await;
    assert_eq!((log.len(), code), (1, ended(78)), "{log:?}");
}
