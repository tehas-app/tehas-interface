//! The loop by a paused clock, and the whole program on a fake industry's
//! socket, in a process of its own.

use std::io::{BufRead, BufReader};
use std::net::SocketAddr;
use std::os::fd::OwnedFd;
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

/// Tells [`the_program_itself`] that its listener is handed over.
const HANDED: &str = "TEHAS_INTERFACE_TEST_HANDED";

/// Not a test of its own: the process that [`Running`] starts.
#[test]
fn the_program_itself() {
    let Some(socket) = std::env::var_os(SOCKET) else {
        return;
    };
    let socket = Path::new(&socket);
    let code = if std::env::var_os(HANDED).is_some() {
        run_handed(socket)
    } else {
        run_on(socket, &Listener::BindsItself)
    };
    let left = ["LISTEN_PID", "LISTEN_FDS"].map(|k| std::env::var_os(k).is_some());
    eprintln!("ended {code:?}, listen words left: {left:?}");
}

/// [`run_on`] in a process of its own, so that it has signals and a log.
struct Running {
    process: Child,
    log: Arc<Mutex<Vec<String>>>,
}

/// How systemd hands one listener over: on descriptor 3, for this very process.
/// `exec` keeps the pid, so `$$` is the program's.
const ONE: &str = "LISTEN_PID=$$ exec \"$0\" \"$@\" 3<&0 </dev/null";

impl Running {
    /// One that binds its address by itself.
    fn on(fake: &FakeIndustry) -> Running {
        let program = Command::new(std::env::current_exe().expect("this binary"));
        Running::of(program, fake)
    }

    /// One that is handed `socket` as the words of the shell `how` say, under
    /// `names`.
    fn handed(fake: &FakeIndustry, socket: OwnedFd, how: &str, names: &str) -> Running {
        let mut program = Command::new("sh");
        program
            .args(["-c", how])
            .arg(std::env::current_exe().expect("this binary"))
            .env("LISTEN_FDS", names.split(':').count().to_string())
            .env("LISTEN_FDNAMES", names)
            .env(HANDED, "1")
            .stdin(socket);
        Running::of(program, fake)
    }

    fn of(mut program: Command, fake: &FakeIndustry) -> Running {
        let mut process = program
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
    let code = ExitCode::from(code);
    format!("ended {code:?}, listen words left: [false, false]")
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
    let fake = FakeIndustry::start().await.expect("the fake binds");
    says_hello(&fake, api, port.local_addr().expect("its address"));
    fake.record_people("acme");
    (fake, port)
}

/// The `hello` of `fake` from here on.
fn says_hello(fake: &FakeIndustry, api: u32, listen: SocketAddr) {
    fake.record("GET", "/v1/hello", Answer::json(&hello(api, listen)));
}

fn hello(api: u32, listen: SocketAddr) -> Value {
    json!({
        "industry": "x", "interface": crate::INTERFACE_TAG, "api": api,
        "listen": listen.to_string(), "factories": [], "milestones": [],
        "origins": [{"host": "industry.example", "origin": "http://industry.example",
            "site": "landing"}],
        "adapter": {"label": "Example Forge", "web_host": "forge.example.org"},
    })
}

/// The word of the people's proxy in these tests.
const WORD: &str = "5ec2e75ec2e75ec2e7";

/// The program's log over its whole life, once `hello` is as `change` makes it
/// and each of `asks`, the head of a request, was answered.
async fn log_of(change: impl Fn(&mut Value), asks: &[String]) -> Vec<String> {
    let answer = |mut hello| {
        change(&mut hello);
        Answer::json(&hello)
    };
    log_by(answer, asks).await
}

/// The same, once industry's answer is what `says` makes of `hello`.
async fn log_by(says: impl Fn(Value) -> Answer, asks: &[String]) -> Vec<String> {
    let (fake, port) = industry(crate::API_VERSION).await;
    let at = port.local_addr().expect("its address");
    let answer = says(hello(crate::API_VERSION, at));
    fake.record("GET", "/v1/hello", answer);
    let running = Running::on(&fake);
    running.says("industry-interface: industry x, ").await;
    for ask in asks {
        let mut stream = TcpStream::connect(at).await.expect("no listener");
        let ask = format!("{ask}Connection: close\r\n\r\n");
        stream.write_all(ask.as_bytes()).await.expect("no request");
        let mut answer = String::new();
        stream.read_to_string(&mut answer).await.expect("no answer");
        assert!(answer.starts_with("HTTP/1.1 "), "{answer}");
        assert!(!answer.contains(WORD), "{answer}");
    }
    running.stop();
    let (log, code) = running.ends().await;
    assert_eq!(code, ended(0), "{log:?}");
    log
}

fn head_of(host: &str, words: &[&str]) -> String {
    let words = words
        .iter()
        .map(|w| format!("X-Industry-Caller-Word: {w}\r\n"));
    let words: String = words.collect();
    format!("GET / HTTP/1.1\r\nHost: {host}\r\nX-Industry-Caller: 192.0.2.77\r\n{words}")
}

/// A whole life says neither the word nor a visitor's address. What came past
/// the proxy is said: once that it did, and each strange name once and few of
/// them, in the same words whether there was no word, another or two.
#[tokio::test]
async fn the_log_says_what_came_past_the_proxy_and_no_word() {
    let named = |hello: &mut Value| hello["proxy"] = json!({"address": "127.0.0.1", "word": WORD});
    let good = [
        head_of("industry.example", &[WORD]),
        head_of("industry.proxys", &[WORD]),
        head_of("other.proxys", &[WORD]),
    ];
    let quiet = log_of(named, &good).await;
    let past = |log: &[String]| -> Vec<String> {
        let ours = log.iter().filter(|l| l.contains(" a request "));
        ours.cloned().collect()
    };
    assert_eq!(past(&quiet), Vec::<String>::new());
    let mut said = Vec::new();
    for words in [&[][..], &["another"], &[WORD, WORD]] {
        let mut strange: Vec<_> = (0..40)
            .map(|n| head_of(&format!("industry.n{n}.proxys"), words))
            .collect();
        strange.push(head_of("industry.n0.proxys", words));
        strange.push(head_of("somebody.proxys", words));
        let log = log_of(named, &strange).await;
        said.push(past(&log));
        for line in log.iter().chain(&quiet) {
            assert!(
                !line.contains(WORD) && !line.contains("192.0.2.77"),
                "{line}"
            );
        }
    }
    // Where the proxy is another machine, one here went to the program itself,
    // which is of no matter, unless it has the header of the proxy's word.
    let far = |hello: &mut Value| hello["proxy"] = json!({"address": "192.0.2.1", "word": WORD});
    let log = past(&log_of(far, &[head_of("industry.example", &[])]).await);
    assert_eq!(log, Vec::<String>::new());
    let mut misnamed = Vec::new();
    for words in [&[WORD][..], &["another"], &[WORD, WORD]] {
        let log = log_of(far, &vec![head_of("industry.example", words); 3]).await;
        for not in [WORD, "192.0.2.77", "192.0.2.1"] {
            assert!(log.iter().all(|line| !line.contains(not)), "{log:?}");
        }
        misnamed.push(past(&log));
    }
    assert!(
        misnamed.iter().all(|log| *log == misnamed[0]),
        "{misnamed:#?}"
    );
    let [line] = &misnamed[0][..] else {
        panic!("{misnamed:#?}");
    };
    assert!(
        line.contains("does not connect from the address that hello names"),
        "{line}"
    );
    assert!(said.iter().all(|log| *log == said[0]), "{said:#?}");
    assert_eq!(said[0].len(), 17, "{said:#?}");
    assert!(said[0][0].contains("not with its word"), "{said:#?}");
    let first = "a request asked for \"industry.n0.proxys\", which is not industry.example";
    assert!(said[0][1].contains(first), "{said:#?}");
    // industry's doctor looks for these words.
    let words = "and did not come through a proxy this program knows";
    assert!(said[0][1].contains(words), "{said:#?}");
}

/// A proxy that `hello` names in any other way than whole starts the program
/// all the same, and its log says so loudly. A `hello` that does not read is an
/// error that shows no word.
#[tokio::test]
async fn an_odd_proxy_is_said_and_people_are_answered() {
    for odd in [
        json!(WORD),
        json!({"address": "127.0.0.1"}),
        json!({"address": WORD, "word": [WORD]}),
    ] {
        let named = |mut hello: Value| {
            hello["proxy"] = odd.clone();
            Answer::json(&hello).odd()
        };
        let log = log_by(named, &[head_of("industry.example", &[WORD])]).await;
        let said = |word: &str| log.iter().filter(|l| l.contains(word)).count();
        assert_eq!(said("no proxy is believed"), 1, "{log:?}");
        assert_eq!(said("industry doctor"), 1, "{log:?}");
        assert_eq!(said(WORD), 0, "{log:?}");
    }
    let (fake, port) = industry(crate::API_VERSION).await;
    let mut hello = hello(crate::API_VERSION, port.local_addr().expect("its address"));
    hello["proxy"] = json!({"address": "127.0.0.1", "word": WORD});
    hello["factories"] = json!("none");
    fake.record("GET", "/v1/hello", Answer::json(&hello).odd());
    let running = Running::on(&fake);
    let log = running.says("hello did not read").await;
    assert!(log.iter().all(|line| !line.contains(WORD)), "{log:?}");
    running.stop();
    running.ends().await;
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
    // Its `hello` names no proxy, which is said once too.
    assert_eq!(said(&log), 3, "{log:?}");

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
    assert_eq!((said(&log), code), (3, ended(0)), "{log:?}");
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

/// A listener that a test hands over, and its address. The test keeps a copy, as
/// systemd does.
fn a_listener() -> (std::net::TcpListener, SocketAddr) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = listener.local_addr().expect("its address");
    (listener, at)
}

fn copy_of(listener: &std::net::TcpListener) -> OwnedFd {
    listener.try_clone().expect("a copy").into()
}

/// Asks the program at `at` for its health. The answer comes when it does.
async fn asks_health(at: SocketAddr) -> tokio::task::JoinHandle<String> {
    asks(at, "/health").await
}

async fn asks(at: SocketAddr, path: &str) -> tokio::task::JoinHandle<String> {
    let mut stream = TcpStream::connect(at).await.expect("nothing listens");
    let ask = format!("GET {path} HTTP/1.1\r\nHost: industry.example\r\nConnection: close\r\n\r\n");
    stream.write_all(ask.as_bytes()).await.expect("no request");
    tokio::spawn(async move {
        let mut answer = String::new();
        stream.read_to_string(&mut answer).await.expect("no answer");
        answer
    })
}

/// How many lines the log has. How many files the program may open is this
/// computer's matter, and may be a line more.
fn said(log: &[String]) -> usize {
    log.iter().filter(|l| !l.contains(" files, so it ")).count()
}

/// It serves the listener handed over once it has read a good `hello`, and not
/// where `hello` names another address. A request waits until then.
#[tokio::test]
async fn it_serves_the_listener_handed_over_once_hello_names_it() {
    let (people, at) = a_listener();
    // `hello` names the port the test holds, first.
    let (fake, other) = industry(crate::API_VERSION).await;
    let named = other.local_addr().expect("its address");
    let asked = asks_health(at).await;
    let running = Running::handed(&fake, copy_of(&people), ONE, crate::PEOPLE_SOCKET);
    let log = running.says("workshop create writes").await;
    assert_eq!(log.len(), 1, "{log:?}");
    let says = format!("handed over is at {at}, and hello says {named}: ");
    assert!(log[0].contains(&says), "{log:?}");
    until("another try", || fake.arrived("GET", "/v1/hello") >= 2).await;
    assert!(
        !asked.is_finished(),
        "it serves another address than hello's"
    );
    let there = TcpStream::connect(named).await;
    assert!(there.is_err(), "it has bound the address of hello");

    says_hello(&fake, crate::API_VERSION, at);
    let answer = tokio::time::timeout(Duration::from_secs(20), asked).await;
    let answer = answer.expect("no answer").expect("no answer");
    assert!(answer.starts_with("HTTP/1.1 200 "), "{answer}");
    let log = running.says("industry-interface: industry x, ").await;
    assert_eq!(said(&log), 3, "{log:?}");

    // Its descriptor closes on an exec, and does not block.
    let info = format!("/proc/{}/fdinfo/3", running.process.id());
    let info = std::fs::read_to_string(info).expect("descriptor 3");
    let flags = info.lines().find_map(|line| line.strip_prefix("flags:"));
    let flags = u32::from_str_radix(flags.expect("its flags").trim(), 8).expect("flags");
    assert_eq!(flags & 0o2_004_000, 0o2_004_000, "{flags:o}");

    // A stop ends the program. The socket is systemd's too, and goes on.
    running.stop();
    let (log, code) = running.ends().await;
    assert_eq!((said(&log), code), (3, ended(0)), "{log:?}");
    TcpStream::connect(at).await.expect("the socket is closed");
}

/// A listener on an IPv6 address is as good.
#[tokio::test]
async fn it_serves_a_listener_on_ipv6() {
    let people = std::net::TcpListener::bind("[::1]:0").expect("a port on ::1");
    let at = people.local_addr().expect("its address");
    let (fake, _other) = industry(crate::API_VERSION).await;
    says_hello(&fake, crate::API_VERSION, at);
    let asked = asks_health(at).await;
    let running = Running::handed(&fake, copy_of(&people), ONE, crate::PEOPLE_SOCKET);
    let answer = tokio::time::timeout(Duration::from_secs(20), asked).await;
    let answer = answer.expect("no answer").expect("no answer");
    assert!(answer.starts_with("HTTP/1.1 200 "), "{answer}");
    running.stop();
    let (log, code) = running.ends().await;
    assert_eq!((said(&log), code), (2, ended(0)), "{log:?}");
}

/// A stop while a request is under way: it has its answer, and then the program
/// ends.
#[tokio::test]
async fn a_stop_lets_a_request_under_way_have_its_answer() {
    let (people, at) = a_listener();
    let (fake, _other) = industry(crate::API_VERSION).await;
    says_hello(&fake, crate::API_VERSION, at);
    let link = json!({"url": "https://forge.example.org/sign-in"});
    let late = Answer::json(&link).after(Duration::from_secs(2));
    fake.record("POST", "/v1/people/link", late);
    let running = Running::handed(&fake, copy_of(&people), ONE, crate::PEOPLE_SOCKET);
    let asked = asks(at, "/auth/signin?back=%2F").await;
    until("the call to industry", || {
        fake.arrived("POST", "/v1/people/link") > 0
    })
    .await;
    running.stop();
    assert!(!asked.is_finished(), "it has its answer already");
    let answer = tokio::time::timeout(Duration::from_secs(20), asked).await;
    let answer = answer.expect("no answer").expect("no answer");
    assert!(answer.starts_with("HTTP/1.1 303 "), "{answer}");
    let (log, code) = running.ends().await;
    assert_eq!((said(&log), code), (2, ended(0)), "{log:?}");
}

/// The cap on connections holds on a listener handed over: the next one waits in
/// its queue, and is served when one ends. A program that may open 428 files
/// serves sixteen.
#[tokio::test]
async fn a_listener_handed_over_has_the_same_cap() {
    let (people, at) = a_listener();
    let (fake, _other) = industry(crate::API_VERSION).await;
    says_hello(&fake, crate::API_VERSION, at);
    let few = format!("ulimit -n 428; {ONE}");
    let running = Running::handed(&fake, copy_of(&people), &few, crate::PEOPLE_SOCKET);
    let first = asks_health(at).await.await.expect("no answer");
    assert!(first.starts_with("HTTP/1.1 200 "), "{first}");
    let mut open = Vec::new();
    for _ in 0..16 {
        let mut stream = TcpStream::connect(at).await.expect("nothing listens");
        stream.write_all(b"GET /health").await.expect("a part");
        open.push(stream);
    }
    let next = asks_health(at).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(!next.is_finished(), "it is served beside sixteen others");
    open.pop();
    let answer = tokio::time::timeout(Duration::from_secs(4), next).await;
    let answer = answer.expect("no answer").expect("no answer");
    assert!(answer.starts_with("HTTP/1.1 200 "), "{answer}");
    running.stop();
    let (log, code) = running.ends().await;
    assert_eq!((said(&log), code), (2, ended(0)), "{log:?}");
}

/// The program tells the door how many files it may open itself. With 1024 it serves
/// 303 connections, and one address has 22 files of views on their way and 38 that
/// wait: the rest is refused at once, and a visitor at another address is served.
#[tokio::test]
async fn one_address_never_has_all_connections_of_a_program_with_few_files() {
    let (fake, port) = industry(crate::API_VERSION).await;
    let at = port.local_addr().expect("its address");
    let mut hello = hello(crate::API_VERSION, at);
    hello["proxy"] = json!({"address": "127.0.0.1", "word": WORD});
    let view = json!({"host": "green-view.example", "origin": "http://green-view.example",
        "site": "annex-view", "annex": "green"});
    let origins = hello["origins"].as_array_mut().expect("the origins");
    origins.push(view);
    fake.record("GET", "/v1/hello", Answer::json(&hello));
    fake.record("GET", "/v1/annexes", Answer::never());
    let mut few = Command::new("sh");
    few.args(["-c", "ulimit -n 1024; exec \"$0\" \"$@\""])
        .arg(std::env::current_exe().expect("this binary"));
    let running = Running::of(few, &fake);
    running.says("serves 303 connections at once").await;
    running.says("most kinds of work have fewer places").await;
    running.says("industry-interface: industry x, ").await;
    let refused = Arc::new(Mutex::new(0));
    let mut asked = tokio::task::JoinSet::new();
    for _ in 0..400 {
        let refused = Arc::clone(&refused);
        asked.spawn(async move {
            let mut stream = TcpStream::connect(at).await.expect("no listener");
            let head = head_of("green-view.example", &[WORD]).replace("GET / ", "GET /x.js ");
            let ask = format!("{head}\r\n");
            stream.write_all(ask.as_bytes()).await.expect("no request");
            let mut answer = String::new();
            stream.read_to_string(&mut answer).await.expect("no answer");
            assert!(answer.starts_with("HTTP/1.1 429 "), "{answer}");
            *refused.lock().expect("the number") += 1;
        });
    }
    let count = || *refused.lock().expect("the number");
    until("the refusals", || count() >= 400 - 22 - 38).await;
    // A visitor of another address, while the files wait for industry.
    let head = head_of("industry.example", &[WORD]).replace("192.0.2.77", "192.0.2.78");
    let mut stream = TcpStream::connect(at).await.expect("no listener");
    let ask = format!("{head}\r\n");
    stream.write_all(ask.as_bytes()).await.expect("no request");
    let mut answer = String::new();
    let read = tokio::time::timeout(Duration::from_secs(2), stream.read_to_string(&mut answer));
    read.await.expect("it waits").expect("no answer");
    assert!(answer.starts_with("HTTP/1.1 200 "), "{answer}");
    assert_eq!(count(), 400 - 22 - 38);
}

/// The sign-in has the size of the running program too. The smallest starts two at
/// once, one for an address, and says to the next that it has no place.
#[tokio::test]
async fn the_sign_in_of_a_program_with_few_files_has_fewer_places() {
    let (fake, port) = industry(crate::API_VERSION).await;
    let at = port.local_addr().expect("its address");
    let mut hello = hello(crate::API_VERSION, at);
    hello["proxy"] = json!({"address": "127.0.0.1", "word": WORD});
    fake.record("GET", "/v1/hello", Answer::json(&hello));
    fake.record("POST", "/v1/people/link", Answer::never());
    let mut few = Command::new("sh");
    few.args(["-c", "ulimit -n 440; exec \"$0\" \"$@\""])
        .arg(std::env::current_exe().expect("this binary"));
    let running = Running::of(few, &fake);
    running.says("serves 16 connections at once").await;
    running.says("industry-interface: industry x, ").await;
    let start = async |address: &str| {
        let mut stream = TcpStream::connect(at).await.expect("no listener");
        let head = head_of("industry.example", &[WORD])
            .replace("GET / ", "GET /auth/signin?back=%2F ")
            .replace("192.0.2.77", address);
        let ask = format!("{head}\r\n");
        stream.write_all(ask.as_bytes()).await.expect("no request");
        stream
    };
    let arrived = |n| {
        let fake = &fake;
        async move {
            let asked = || fake.arrived("POST", "/v1/people/link") == n;
            until("a start", asked).await;
        }
    };
    let first = start("192.0.2.77").await;
    arrived(1).await;
    let second = start("192.0.2.78").await;
    arrived(2).await;
    for (address, status) in [("192.0.2.77", "503"), ("192.0.2.79", "503")] {
        let mut answer = String::new();
        let mut stream = start(address).await;
        let read = tokio::time::timeout(Duration::from_secs(2), stream.read_to_string(&mut answer));
        read.await.expect("it waits").expect("no answer");
        let begins = format!("HTTP/1.1 {status} ");
        assert!(answer.starts_with(&begins), "{address}: {answer}");
    }
    assert_eq!(fake.arrived("POST", "/v1/people/link"), 2);
    drop((first, second));
}

/// Anything but one listener called `people` ends the program with 78, before it
/// asks industry anything and with no listener of its own.
#[tokio::test]
async fn anything_else_handed_over_is_a_broken_install() {
    let two = "LISTEN_PID=$$ exec \"$0\" \"$@\" 3<&0 4<&0 </dev/null";
    let another = "LISTEN_PID=1 exec \"$0\" \"$@\" 3<&0 </dev/null";
    let no_pid = "unset LISTEN_PID; exec \"$0\" \"$@\" 3<&0 </dev/null";
    let no_words = "unset LISTEN_FDS LISTEN_FDNAMES; exec \"$0\" \"$@\" </dev/null";
    let no_count = "LISTEN_PID=$$ LISTEN_FDS=2 exec \"$0\" \"$@\" 3<&0 </dev/null";
    let no_socket = "LISTEN_PID=$$ exec \"$0\" \"$@\" 3</dev/null </dev/null";
    let tcp = || a_listener().0.into();
    let unix = || {
        let folder = std::env::temp_dir().join(format!("handed-{}", std::process::id()));
        let _ = std::fs::remove_file(&folder);
        let listener = std::os::unix::net::UnixListener::bind(&folder).expect("a socket");
        std::fs::remove_file(&folder).expect("its file");
        OwnedFd::from(listener)
    };
    let silent = || {
        let socket = bound(SocketAddr::from(([127, 0, 0, 1], 0)));
        OwnedFd::from(socket2::SockRef::from(&socket).try_clone().expect("a copy"))
    };
    let cases: [(&str, OwnedFd, &str, &str); 10] = [
        (no_words, tcp(), "people", "handed over no socket called"),
        (no_pid, tcp(), "people", "handed over no socket called"),
        (another, tcp(), "people", "handed over no socket called"),
        (
            two,
            tcp(),
            "people:people",
            "handed over [\"people\", \"people\"]",
        ),
        (two, tcp(), "people:ui", "handed over [\"people\", \"ui\"]"),
        (ONE, tcp(), "ui", "handed over [\"ui\"]"),
        (
            no_count,
            tcp(),
            "people",
            "LISTEN_FDNAMES names 1 descriptors",
        ),
        (no_socket, tcp(), "people", "is not a socket"),
        (ONE, unix(), "people", "is not a valid tcp socket"),
        (ONE, silent(), "people", "does not listen"),
    ];
    for (how, socket, names, why) in cases {
        let (fake, port) = industry(crate::API_VERSION).await;
        let (log, code) = Running::handed(&fake, socket, how, names).ends().await;
        assert!(
            code.starts_with(&format!("ended {:?}", ExitCode::from(78))),
            "{why}: {code}"
        );
        assert_eq!(log.len(), 1, "{log:?}");
        assert!(
            log[0].starts_with("industry-interface: a broken install: "),
            "{log:?}"
        );
        assert!(log[0].contains(why), "{why}: {log:?}");
        assert_eq!(fake.connections(), 0, "{why}");
        drop(port);
    }
}
