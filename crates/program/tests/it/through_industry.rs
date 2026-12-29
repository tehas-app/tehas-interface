//! S1: people sign in and out through industry, over the calls 25 to 28 (the
//! design's 3.2 and 3.3). The program runs with what the binary mounts,
//! [`Industry`], and the recording fake industry stands at `ui.sock`.

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use tehas_interface_auth::{
    Auth, COOKIE, Given, NONCE, Person, Reads, SESSION_MAX, Secret, SignIn, Site, SiteSessions,
    Sites,
};
use tehas_interface_fake_industry::{Answer, FakeIndustry, people};
use tehas_interface_program::Listener::BindsItself;
use tehas_interface_program::sessions::{Industry, default_bar, through_industry};
use tehas_interface_program::{Error, run_with};
use tehas_interface_server::Sessions;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpSocket, TcpStream};
use tokio::sync::oneshot;
use tokio::time::Instant;

use super::sessions::{Got, ask, ask_with, hold_refusal, state_in};
use super::{hello, hello_under, own_port, until, wait_for};

const NOW: i64 = 1_800_000_000;
pub(super) const LANDING: &str = "industry.example";
pub(super) const CHAT: &str = "chat.example";
pub(super) const HOST: &str = "acme-host.example";
/// The second host site, of a program that has the factory beta.
pub(super) const BETA_HOST: &str = "beta-host.example";
pub(super) const QUIET: &str = "industry is not answering, so nobody can sign in just now";
const LOST: &str = "industry did not answer, so the sign-in did not come through";

/// A handle industry might give, all of the digit `d`.
pub(super) fn handle(d: char) -> String {
    d.to_string().repeat(64)
}

pub(super) struct Run {
    pub(super) port: u16,
    _held: TcpSocket,
    /// What the program takes for now, in seconds since the epoch.
    pub(super) clock: Arc<AtomicI64>,
    /// At the reading of the clock with this number, from now on, the longest
    /// life of a session has gone by. 0 is never.
    pub(super) jump: Arc<AtomicI64>,
    /// None once industry has gone.
    pub(super) fake: Option<FakeIndustry>,
    stop: Option<oneshot::Sender<()>>,
    life: Option<tokio::task::JoinHandle<Result<(), Error>>>,
}

/// The answer of 5 to who may read `factories` and no other.
pub(super) fn known(factories: &[&str]) -> Answer {
    let repo = |f: &&str| ((*f).to_owned(), json!(format!("example/{f}")));
    let repos: serde_json::Map<_, _> = factories.iter().map(repo).collect();
    Answer::json(&json!({"factories": factories, "repos": repos, "endpoints": []}))
}

impl Run {
    pub(super) async fn start() -> Run {
        Run::with(&["acme"]).await
    }

    /// With `factories` for the ones that have a chat and milestones.
    pub(super) async fn with(factories: &[&str]) -> Run {
        Run::of(factories, factories, super::ADAPTER_HOST).await
    }

    /// With `factories` that have a chat, and `milestones` for those of them
    /// with milestones.
    pub(super) async fn with_milestones(factories: &[&str], milestones: &[&str]) -> Run {
        Run::of(factories, milestones, super::ADAPTER_HOST).await
    }

    /// The program over an industry whose code host is `web_host`.
    async fn on(web_host: &str) -> Run {
        Run::of(&["acme"], &["acme"], web_host).await
    }

    /// With `proxy` for the people's proxy in `hello`, and none where it is null.
    pub(super) async fn by(proxy: Value) -> Run {
        let http = ("http", "");
        Run::whole(&["acme"], &["acme"], super::ADAPTER_HOST, proxy, http).await
    }

    /// With every site's own address under `scheme` and with `port` after its name.
    pub(super) async fn under(scheme: &str, port: &str) -> Run {
        let (one, by) = (&["acme"][..], super::proxy());
        Run::whole(one, one, super::ADAPTER_HOST, by, (scheme, port)).await
    }

    /// The tests stand where the people's proxy does.
    async fn of(factories: &[&str], milestones: &[&str], web_host: &str) -> Run {
        let http = ("http", "");
        Run::whole(factories, milestones, web_host, super::proxy(), http).await
    }

    async fn whole(
        factories: &[&str],
        milestones: &[&str],
        web_host: &str,
        proxy: Value,
        (scheme, after): (&str, &str),
    ) -> Run {
        let hello = |port: u16| {
            let mut hello = hello_under(&format!("127.0.0.1:{port}"), scheme, after);
            hello["factories"] = json!(factories);
            if factories.contains(&"beta") {
                let origin = format!("{scheme}://{BETA_HOST}{after}");
                let site =
                    json!({"host": BETA_HOST, "origin": origin, "site": "host", "factory": "beta"});
                let origins = hello["origins"].as_array_mut();
                origins.expect("the origins").push(site);
            }
            hello["milestones"] = json!(milestones);
            hello["adapter"]["web_host"] = json!(web_host);
            if !proxy.is_null() {
                hello["proxy"] = proxy.clone();
            }
            hello
        };
        Run::told(hello, known(factories)).await
    }

    /// The program over an industry that says this `hello` for its port, and who may
    /// read what.
    pub(super) async fn told(hello: impl Fn(u16) -> Value, known: Answer) -> Run {
        for _ in 0..3 {
            let (port, held) = own_port();
            let fake = FakeIndustry::start().await.expect("no fake ui.sock");
            let hello = hello(port);
            fake.record("GET", "/v1/hello", Answer::json(&hello));
            fake.record_people("acme");
            fake.record("GET", "/v1/known", known.clone());
            let clock = Arc::new(AtomicI64::new(NOW));
            let told = Arc::clone(&clock);
            let path = fake.path().to_owned();
            let mut mount = through_industry(&path);
            mount.size = tehas_interface_auth::places::Size::WHOLE;
            let jump = Arc::new(AtomicI64::new(0));
            let left = Arc::clone(&jump);
            mount.clock = Arc::new(move || {
                let one_less = |n| (n > 0).then(|| n - 1);
                if left.try_update(Ordering::SeqCst, Ordering::SeqCst, one_less) == Ok(1) {
                    told.fetch_add(SESSION_MAX + 1, Ordering::SeqCst);
                }
                told.load(Ordering::SeqCst)
            });
            let (stop, stopped) = oneshot::channel();
            let stopped = async move {
                let _ = stopped.await;
            };
            let life =
                tokio::spawn(async move { run_with(&path, &BindsItself, stopped, mount).await });
            if wait_for(port).await && super::answers_our_health(port).await {
                return Run {
                    port,
                    _held: held,
                    clock,
                    jump,
                    fake: Some(fake),
                    stop: Some(stop),
                    life: Some(life),
                };
            }
            let _ = stop.send(());
            let _ = life.await;
        }
        panic!("the people's listener never opened");
    }

    pub(super) fn fake(&self) -> &FakeIndustry {
        self.fake.as_ref().expect("industry has gone")
    }

    pub(super) async fn get(&self, host: &str, path: &str, cookie: Option<&str>) -> Got {
        let cookie = cookie.map(|c| ("cookie", c));
        ask(self.port, host, "GET", path, cookie.as_slice()).await
    }

    /// Industry signs in `login` under `handle` from here on, with the account
    /// of that login.
    pub(super) fn signs_in(&self, login: &str, handle: &str) {
        self.signs_in_until(login, handle, people::ENDS_AT);
    }

    /// The same, for a sign-in that ends at the provider at `ends_at`.
    pub(super) fn signs_in_until(&self, login: &str, handle: &str, ends_at: i64) {
        let who = Answer::signed_in(login, handle, &account_of(login), ends_at);
        self.fake().record("POST", "/v1/people/exchange", who);
    }

    /// The button on `host`. The provider sends the browser back with the
    /// state the program gave industry.
    pub(super) async fn begin(&self, host: &str) -> (String, String) {
        let got = self.get(host, "/auth/signin?back=%2F", None).await;
        assert_eq!(got.status, 303, "{}", got.body);
        assert_eq!(got.header("location"), Some(people::LINK));
        let asked = self.last("/v1/people/link");
        let state = asked["state"].as_str().unwrap().to_owned();
        (state, got.cookie(NONCE))
    }

    pub(super) async fn come_back(&self, host: &str, code: &str, begun: &(String, String)) -> Got {
        let path = format!("/auth/callback?code={code}&state={}", begun.0);
        self.get(host, &path, Some(&begun.1)).await
    }

    pub(super) async fn sign_in(&self, host: &str) -> String {
        let begun = self.begin(host).await;
        let got = self.come_back(host, "made-up-code", &begun).await;
        assert_eq!(got.status, 303, "{}", got.body);
        got.cookie(COOKIE)
    }

    /// A hand-off to `host` that is not taken yet: the take and the nonce.
    async fn handed(&self, host: &str, landing: &str) -> (String, String) {
        let asked = self.get(host, "/x", None).await;
        let state = state_in(asked.header("location").unwrap());
        let pass = format!("/auth/pass?state={state}");
        let got = self.get(LANDING, &pass, Some(landing)).await;
        let to = got.header("location").expect("a take").to_owned();
        let take = to.split_once(host).expect("the site that asked").1;
        (take.to_owned(), asked.cookie(NONCE))
    }

    pub(super) async fn session_on(&self, host: &str, landing: &str) -> String {
        let (take, nonce) = self.handed(host, landing).await;
        self.get(host, &take, Some(&nonce)).await.cookie(COOKIE)
    }

    pub(super) async fn sign_out(&self, host: &str, cookie: &str) {
        let origin = format!("http://{host}");
        let with = [("cookie", cookie), ("origin", origin.as_str())];
        let got = ask(self.port, host, "POST", "/auth/signout", &with).await;
        assert_eq!(got.status, 303, "{}", got.body);
    }

    pub(super) async fn is_in(&self, host: &str, cookie: &str) -> bool {
        self.get(host, "/api/x", Some(cookie)).await.status != 401
    }

    /// The bodies of the calls to `path`.
    pub(super) fn asked(&self, path: &str) -> Vec<Value> {
        let calls = self.fake().requests().into_iter();
        let ours = calls.filter(|c| c.path == path);
        ours.map(|c| serde_json::from_slice(&c.body).expect("JSON"))
            .collect()
    }

    pub(super) fn last(&self, path: &str) -> Value {
        self.asked(path).pop().expect("no such call")
    }

    /// The handles industry was told are used no more, sorted.
    fn dropped(&self) -> Vec<String> {
        let calls = self.fake().requests().into_iter();
        let ours = calls.filter(|c| c.method == "DELETE" && c.path == "/v1/people");
        let mut all: Vec<String> = ours
            .map(|c| c.header("x-industry-person").expect("a person").to_owned())
            .collect();
        all.sort();
        all
    }

    /// Waits until industry was told of `handles`, and of no other.
    pub(super) async fn hears_of(&self, handles: &[String]) {
        for _ in 0..200 {
            if self.dropped().len() >= handles.len() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(self.dropped(), handles);
    }

    /// Industry's answer to a press of `login`'s.
    pub(super) async fn ride(&self, login: &str, cookie: &str, answer: Answer) {
        self.fake().record("POST", "/v1/f/acme/milestones", answer);
        let to = (LANDING, "POST", "/factory/acme/milestones");
        let with = [
            ("cookie", cookie),
            ("origin", "http://industry.example"),
            ("content-type", "application/json"),
            ("x-industry-login", login),
        ];
        let body = r#"{"version":"0.11.0","action":"release"}"#;
        ask_with(self.port, to, &with, body).await;
        assert_eq!(self.fake().arrived("POST", "/v1/f/acme/milestones"), 1);
    }

    /// Industry has a live stream that says nothing, and no usage to read.
    pub(super) fn is_quiet(&self) {
        let quiet = Answer::bytes(200, "text/event-stream", ": hello\n\n").left_open();
        self.fake().record("GET", "/v1/live", quiet);
        self.fake()
            .record("GET", "/v1/usage", Answer::not_read_yet());
    }

    /// The live stream at `path`, open.
    async fn stream(&self, cookie: &str, path: &str) -> TcpStream {
        open_stream(self.port, path, Some(cookie)).await
    }

    pub(super) async fn stop(mut self) {
        let _ = self.stop.take().expect("already stopped").send(());
        let life = self.life.take().expect("already stopped");
        life.await.expect("it died").expect("it stopped badly");
    }
}

/// The number of the account of `login`: 4711 of `person-1`, which is
/// [`people::ACCOUNT`], 4712 of `person-2`, and a longer one of any other name.
pub(super) fn account_of(login: &str) -> String {
    let login = login.to_ascii_lowercase();
    let made_up = login.strip_prefix("person-").and_then(|n| n.parse().ok());
    let number = made_up.map_or_else(
        || {
            let sum = |sum: u64, b| (sum * 257 + u64::from(b)) % 1_000_000_007;
            1_000_000_000 + login.bytes().fold(0, sum)
        },
        |n: u64| 4710 + n,
    );
    number.to_string()
}

pub(super) fn signed_out() -> Answer {
    Answer::problem(401, "signed-out", "Sign in again.")
}

/// A stream of the landing site that has begun to answer.
pub(super) async fn open_stream(port: u16, path: &str, cookie: Option<&str>) -> TcpStream {
    let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let cookie = cookie.map_or(String::new(), |c| format!("Cookie: {c}\r\n"));
    let ask = format!("GET {path} HTTP/1.1\r\nHost: {LANDING}\r\n{cookie}\r\n");
    s.write_all(ask.as_bytes()).await.unwrap();
    let mut head = [0u8; 15];
    s.read_exact(&mut head).await.unwrap();
    assert_eq!(String::from_utf8_lossy(&head), "HTTP/1.1 200 OK");
    s
}

/// Industry's stream that breaks off is asked for again, so it ends with no word.
/// One whose next line is too long would end so each time, and says it.
#[tokio::test]
async fn a_line_that_is_too_long_is_the_last_word_of_a_live_stream() {
    let run = Run::start().await;
    run.is_quiet();
    let cookie = run.sign_in(LANDING).await;
    let long = format!("event: second\ndata: {}\n\n", "x".repeat(9 << 20));
    let stream = |line: &str| Answer::bytes(200, "text/event-stream", line.to_owned());
    for (answer, said) in [(stream(&long).odd(), true), (stream(": hello\n\n"), false)] {
        run.fake().record("GET", "/v1/live", answer);
        let mut s = run.stream(&cookie, "/live").await;
        let read = read_until(&mut s, b"0\r\n\r\n");
        let got = tokio::time::timeout(Duration::from_secs(5), read).await;
        let got = got.expect("it goes on");
        let last = "event: failed\ndata: {\"error\":\"The newest numbers are too large to send.\",\"last\":true}\n\n";
        let got = String::from_utf8_lossy(&got).into_owned();
        assert_eq!(got.contains(last), said, "{got}");
    }
    run.stop().await;
}

/// Whether the stream ends within eight seconds. The connection stays: a
/// stream's end is its last chunk.
pub(super) async fn ends(s: &mut TcpStream) -> bool {
    let read = read_until(s, b"0\r\n\r\n");
    tokio::time::timeout(Duration::from_secs(8), read)
        .await
        .is_ok()
}

/// A whole sign-in on each site that has one, and by hand-off on the others:
/// industry gets the site, the state and the code, the browser gets a cookie,
/// and the handle is in no answer.
#[tokio::test]
async fn a_person_signs_in_on_each_site() {
    let run = Run::start().await;
    for (host, d) in [(LANDING, 'a'), (CHAT, 'b')] {
        run.signs_in("person-1", &handle(d));
        let begun = run.begin(host).await;
        let site = format!("http://{host}");
        let asked = run.last("/v1/people/link");
        assert_eq!(asked, json!({"site": site, "state": begun.0}));
        let got = run.come_back(host, "made-up-code", &begun).await;
        assert_eq!(got.header("location"), Some(format!("{site}/").as_str()));
        let asked = run.last("/v1/people/exchange");
        assert_eq!(asked, json!({"site": site, "code": "made-up-code"}));
        let cookie = got.cookie(COOKIE);
        assert!(run.is_in(host, &cookie).await);
        assert!(!format!("{got:?}").contains(&handle(d)));
    }
    let landing = run.sign_in(LANDING).await;
    let page = run.get(LANDING, "/", Some(&landing)).await;
    assert!(page.body.contains("person-1"), "{}", page.body);
    assert!(!page.body.contains(&handle('b')));
    let host = run.session_on(HOST, &landing).await;
    assert!(run.is_in(HOST, &host).await);
    assert!(run.dropped().is_empty());
    run.stop().await;
}

/// Industry's refusal is its title, and a lost answer the program's sentence.
/// Neither opens a session, and the code is not sent again.
#[tokio::test]
async fn a_refused_code_and_a_lost_answer_sign_nobody_in() {
    let run = Run::start().await;
    let title = "The code host took the sign-in for none of its own.";
    let half = Answer::bytes(200, "application/json", "{\"login\":\"per");
    for (answer, why) in [
        (Answer::problem(403, "forbidden", title), title),
        (
            Answer::bytes(400, "text/plain", "x").odd(),
            "industry refused the sign-in",
        ),
        (half.broken_off(), LOST),
        (Answer::exchanged_with_a_token().odd(), LOST),
    ] {
        run.fake().record("POST", "/v1/people/exchange", answer);
        let before = run.asked("/v1/people/exchange").len();
        let begun = run.begin(LANDING).await;
        let got = run.come_back(LANDING, "made-up-code", &begun).await;
        hold_refusal(&got, 400, why);
        assert!(!got.sets_cookie(COOKIE));
        let again = run.come_back(LANDING, "made-up-code", &begun).await;
        assert_eq!(again.status, 400);
        assert_eq!(run.asked("/v1/people/exchange").len(), before + 1);
    }
    let refused = Answer::problem(503, "unavailable", "Nobody signs in here.");
    run.fake().record("POST", "/v1/people/link", refused);
    let got = run.get(LANDING, "/auth/signin", None).await;
    hold_refusal(&got, 503, "Nobody signs in here.");
    assert!(!got.sets_cookie(NONCE));
    run.fake().record_people("acme");
    let title = format!("Not with {}.", "made-up-code");
    let echo = Answer::problem(403, "forbidden", &title);
    run.fake().record("POST", "/v1/people/exchange", echo);
    let begun = run.begin(LANDING).await;
    let got = run.come_back(LANDING, "made-up-code", &begun).await;
    hold_refusal(&got, 400, "industry refused the sign-in");
    let away = json!({"url": "https://other.example/sign-in"});
    run.fake()
        .record("POST", "/v1/people/link", Answer::json(&away));
    let got = run.get(LANDING, "/auth/signin", None).await;
    hold_refusal(&got, 503, QUIET);
    run.stop().await;
}

/// Led to the sign-in by another website, a person gets the page with the
/// button, and industry is asked for nothing until it is pressed.
#[tokio::test]
async fn a_sign_in_that_another_website_starts_waits_for_a_press() {
    let run = Run::start().await;
    let path = "/auth/signin?back=%2Ffactory%2Facme";
    for host in [LANDING, CHAT] {
        let before = run.asked("/v1/people/link").len();
        let with = [("sec-fetch-site", "cross-site")];
        let got = ask(run.port, host, "GET", path, &with).await;
        assert_eq!(got.status, 200, "{host}: {}", got.body);
        assert!(!got.sets_cookie(NONCE), "{host}");
        let button = format!("href=\"{path}\"");
        assert!(got.body.contains(&button), "{host}: {}", got.body);
        assert_eq!(run.asked("/v1/people/link").len(), before, "{host}");

        let with = [("sec-fetch-site", "same-origin")];
        let got = ask(run.port, host, "GET", path, &with).await;
        assert_eq!(got.status, 303, "{host}: {}", got.body);
        assert_eq!(got.header("location"), Some(people::LINK));
        assert_eq!(run.asked("/v1/people/link").len(), before + 1, "{host}");
    }
    run.stop().await;
}

/// With industry gone nobody signs in, and is told so in a page. What needs
/// nobody signed in still draws, and whoever is signed in may still sign out.
#[tokio::test]
async fn with_industry_gone_a_sign_in_is_a_sentence_and_a_sign_out_works() {
    let mut run = Run::start().await;
    let landing = run.sign_in(LANDING).await;
    let chat = run.session_on(CHAT, &landing).await;
    let begun = run.begin(LANDING).await;
    run.fake.take().expect("industry").stop();

    let got = run.get(LANDING, "/auth/signin?back=%2F", None).await;
    hold_refusal(&got, 503, QUIET);
    assert!(!got.sets_cookie(NONCE));
    let html = [("accept", "text/html")];
    let got = ask(run.port, LANDING, "GET", "/auth/signin", &html).await;
    assert_eq!(got.status, 503);
    assert!(got.body.contains(QUIET), "{}", got.body);
    assert!(got.body.contains("href=\"/auth/signin?back=%2F\""));
    let got = run.come_back(LANDING, "made-up-code", &begun).await;
    hold_refusal(&got, 400, LOST);

    let page = run.get(LANDING, "/", None).await;
    assert_eq!(page.status, 200);
    assert!(page.body.contains("/auth/signin?back="), "{}", page.body);
    assert_eq!(run.get(LANDING, "/favicon.svg", None).await.status, 200);
    assert_eq!(run.get(LANDING, "/health", None).await.status, 200);
    assert_eq!(run.get(CHAT, "/", None).await.status, 303);

    run.sign_out(CHAT, &chat).await;
    assert!(!run.is_in(CHAT, &chat).await);
    assert!(!run.is_in(LANDING, &landing).await);
    run.stop().await;
}

/// A sign-out does not wait for industry's answer.
#[tokio::test]
async fn a_sign_out_waits_for_nobody() {
    let run = Run::start().await;
    let landing = run.sign_in(LANDING).await;
    run.fake().record("DELETE", "/v1/people", Answer::never());
    let from = Instant::now();
    run.sign_out(LANDING, &landing).await;
    assert!(from.elapsed() < Duration::from_secs(5));
    assert!(!run.is_in(LANDING, &landing).await);
    run.hears_of(&[people::HANDLE.to_owned()]).await;
    run.stop().await;
}

/// Two browsers of one login have a handle each. One signs out: its sessions
/// on every site end, industry hears of its handle, and the other stays.
#[tokio::test]
async fn one_browser_signs_out_and_the_other_stays() {
    let run = Run::start().await;
    run.signs_in("person-1", &handle('a'));
    let one = run.sign_in(LANDING).await;
    run.signs_in("person-1", &handle('b'));
    let two = run.sign_in(LANDING).await;
    let chat = run.session_on(CHAT, &one).await;
    run.sign_out(CHAT, &chat).await;
    assert!(!run.is_in(LANDING, &one).await);
    assert!(run.is_in(LANDING, &two).await);
    run.hears_of(&[handle('a')]).await;
    run.stop().await;
}

/// A `signed-out` on any call with the newest handle of a login ends every
/// session of it, whichever browser has it, and industry hears of each handle. A hand-off
/// kept back from before opens nothing after it, nor after a sign-out.
#[tokio::test]
async fn the_end_of_a_login_ends_all_of_it() {
    let run = Run::start().await;
    run.signs_in("person-2", &handle('c'));
    let mate = run.sign_in(LANDING).await;
    run.signs_in("person-1", &handle('a'));
    let one = run.sign_in(LANDING).await;
    run.signs_in("person-1", &handle('b'));
    let two = run.sign_in(CHAT).await;
    let mut kept = Vec::new();
    for host in [CHAT, HOST] {
        kept.push((host, run.handed(host, &one).await));
    }
    run.ride("person-1", &two, signed_out()).await;
    assert!(!run.is_in(LANDING, &one).await);
    assert!(!run.is_in(CHAT, &two).await);
    assert!(run.is_in(LANDING, &mate).await);
    run.hears_of(&[handle('a'), handle('b')]).await;

    let three = run.sign_in(LANDING).await;
    for host in [CHAT, HOST] {
        kept.push((host, run.handed(host, &three).await));
    }
    run.sign_out(LANDING, &three).await;
    for (host, (take, nonce)) in &kept {
        let got = run.get(host, take, Some(nonce)).await;
        assert_eq!(got.status, 400, "{host}");
        assert!(!got.sets_cookie(COOKIE), "{host}");
    }
    run.stop().await;
}

/// A sign-out that industry answers with `signed-out` ends the login too.
#[tokio::test]
async fn a_signed_out_answer_to_a_sign_out_ends_the_login() {
    let run = Run::start().await;
    run.signs_in("person-1", &handle('a'));
    let one = run.sign_in(LANDING).await;
    run.signs_in("person-1", &handle('b'));
    let two = run.sign_in(LANDING).await;
    run.fake()
        .record("DELETE", "/v1/people", signed_out().odd());
    run.sign_out(LANDING, &two).await;
    run.hears_of(&[handle('a'), handle('b')]).await;
    assert!(!run.is_in(LANDING, &one).await);
    run.stop().await;
}

/// Industry takes its time over a page or over data for one, and
/// then answers `signed-out`. Whoever signed in meanwhile stays, and the
/// session that asked ends, with another browser's older one.
#[tokio::test]
async fn a_slow_answer_ends_no_later_sign_in_than_the_one_that_asked() {
    for (host, path, call) in [
        (LANDING, "/", "/v1/status"),
        // The gate's question of a factory's page, and the two of the bar.
        (LANDING, "/factory/acme", "/v1/people/reads/acme"),
        (LANDING, "/room", "/v1/known"),
        (LANDING, "/room", "/v1/annexes"),
        (CHAT, "/api/acme/lines", "/v1/people/reads/acme"),
    ] {
        let run = Run::start().await;
        run.signs_in("person-1", &handle('a'));
        let two = run.sign_in(CHAT).await;
        run.signs_in("person-1", &handle('b'));
        let one = run.sign_in(LANDING).await;
        let here = match host {
            LANDING => one.clone(),
            _ => run.session_on(host, &one).await,
        };
        run.signs_in("person-1", &handle('c'));
        // It names no factory, or a yes would come first.
        run.fake().record("GET", "/v1/known", known(&[]));
        let late = signed_out().after(Duration::from_millis(400));
        run.fake().record("GET", call, late);
        let new = async {
            let asked = || run.fake().requests().iter().any(|c| c.path == call);
            until(call, asked).await;
            let new = run.sign_in(LANDING).await;
            assert!(run.is_in(LANDING, &one).await, "{path}: not answered yet");
            new
        };
        let (_, new) = tokio::join!(run.get(host, path, Some(&here)), new);
        assert!(!run.is_in(LANDING, &one).await, "{path}");
        assert!(!run.is_in(CHAT, &two).await, "{path}");
        assert!(run.is_in(LANDING, &new).await, "{path}");
        run.hears_of(&[handle('a'), handle('b')]).await;
        run.stop().await;
    }
}

/// The later sign-in signs out while industry works on a question about it, and
/// industry then no longer knows its handle. The older one, in another browser,
/// stays, and whoever asked is answered as nobody.
#[tokio::test]
async fn an_answer_about_a_sign_in_that_signed_out_ends_no_other() {
    let landing = "href=\"/auth/signin?back=";
    for (host, path, call, says) in [
        (LANDING, "/", "/v1/status", landing),
        (LANDING, "/factory/acme", "/v1/people/reads/acme", landing),
        (LANDING, "/room", "/v1/known", landing),
        (LANDING, "/room", "/v1/annexes", landing),
        (
            CHAT,
            "/api/acme/lines",
            "/v1/people/reads/acme",
            "sign in first",
        ),
    ] {
        let run = Run::start().await;
        run.signs_in("person-1", &handle('a'));
        let old = run.sign_in(CHAT).await;
        run.signs_in("person-1", &handle('b'));
        let new = run.sign_in(LANDING).await;
        let here = match host {
            LANDING => new.clone(),
            _ => run.session_on(host, &new).await,
        };
        let late = signed_out().after(Duration::from_millis(400));
        run.fake().record("GET", call, late);
        let out = async {
            let asked = || run.fake().requests().iter().any(|c| c.path == call);
            until(call, asked).await;
            run.sign_out(LANDING, &new).await;
        };
        let (got, ()) = tokio::join!(run.get(host, path, Some(&here)), out);
        assert!(got.body.contains(says), "{path}: {}", got.body);
        assert!(!got.body.contains("person-1"), "{path}: {}", got.body);
        assert!(run.is_in(CHAT, &old).await, "{path}");
        run.hears_of(&[handle('b')]).await;
        run.stop().await;
    }
}

/// Nobody says of a later sign-in that it is over: industry is never asked, or
/// never answers. It is used all the time and is gone all the same, on every
/// site at once, a day after it began or at the end industry named with it.
#[tokio::test]
async fn a_sign_in_nobody_speaks_of_is_gone_at_its_last_hour() {
    for (ends_at, last) in [(people::ENDS_AT, SESSION_MAX), (NOW + 40_000, 39_999)] {
        for answers in [true, false] {
            let run = Run::start().await;
            run.signs_in("person-1", &handle('a'));
            let old = run.sign_in(LANDING).await;
            run.signs_in_until("person-1", &handle('b'), ends_at);
            let landing = run.sign_in(LANDING).await;
            let chat = run.session_on(CHAT, &landing).await;
            let host = run.session_on(HOST, &landing).await;
            let ours = [(LANDING, &landing), (CHAT, &chat), (HOST, &host)];
            run.ride("person-1", &old, signed_out()).await;
            assert!(!run.is_in(LANDING, &old).await);
            if !answers {
                run.fake().record("DELETE", "/v1/people", Answer::never());
                run.fake().record("GET", "/v1/status", Answer::never());
            }
            while run.clock.load(Ordering::SeqCst) < NOW + last {
                let left = NOW + last - run.clock.load(Ordering::SeqCst);
                run.clock.fetch_add(left.min(3600), Ordering::SeqCst);
                for (site, cookie) in ours {
                    assert!(run.is_in(site, cookie).await, "{ends_at} {site}");
                }
            }
            run.hears_of(&[handle('a')]).await;
            run.clock.fetch_add(1, Ordering::SeqCst);
            for (site, cookie) in ours {
                assert!(!run.is_in(site, cookie).await, "{ends_at} {site}");
            }
            run.hears_of(&[handle('a'), handle('b')]).await;
            run.stop().await;
        }
    }
}

/// Signing in again where the old session was, when industry answers
/// `signed-out` for the old handle.
#[tokio::test]
async fn a_new_sign_in_outlives_the_answer_about_the_old_handle() {
    let run = Run::start().await;
    run.signs_in("person-1", &handle('a'));
    let old = run.sign_in(LANDING).await;
    run.signs_in("person-1", &handle('b'));
    let (state, nonce) = run.begin(LANDING).await;
    run.fake()
        .record("DELETE", "/v1/people", signed_out().odd());
    let begun = (state, format!("{old}; {nonce}"));
    let got = run.come_back(LANDING, "made-up-code", &begun).await;
    assert_eq!(got.status, 303, "{}", got.body);
    run.hears_of(&[handle('a')]).await;
    assert!(run.is_in(LANDING, &got.cookie(COOKIE)).await);
    assert!(!run.is_in(LANDING, &old).await);
    run.stop().await;
}

/// The provider refuses a person whose login has changed since an earlier sign-in:
/// that one ends too, by the account that industry named for both. Whoever had the
/// new login before them stays signed in.
#[tokio::test]
async fn a_refusal_finds_the_person_under_an_earlier_login() {
    let run = Run::start().await;
    let mut cookies = Vec::new();
    for (login, account, of) in [
        ("person-1", "7", 'a'),
        ("person-2", "8", 'b'),
        ("person-2", "7", 'c'),
    ] {
        let who = json!({"login": login, "handle": handle(of), "ends_at": people::ENDS_AT, "account": account});
        run.fake()
            .record("POST", "/v1/people/exchange", Answer::json(&who));
        cookies.push(run.sign_in(LANDING).await);
    }
    run.fake()
        .record("DELETE", "/v1/people", signed_out().odd());
    run.sign_out(LANDING, &cookies[2]).await;
    run.hears_of(&[handle('a'), handle('c')]).await;
    assert!(!run.is_in(LANDING, &cookies[0]).await);
    assert!(run.is_in(LANDING, &cookies[1]).await);
    run.stop().await;
}

/// The browser closes its connection while industry works on the code: the
/// handle of the answer that comes later is given back.
#[tokio::test]
async fn a_handle_nobody_waited_for_is_given_back() {
    let run = Run::start().await;
    let who = json!({"login": people::LOGIN, "handle": handle('a'),
        "ends_at": people::ENDS_AT, "account": people::ACCOUNT});
    let late = Answer::json(&who).after(Duration::from_millis(400));
    run.fake().record("POST", "/v1/people/exchange", late);
    let begun = run.begin(LANDING).await;
    let mut browser = TcpStream::connect(("127.0.0.1", run.port)).await.unwrap();
    let request = format!(
        "GET /auth/callback?code=made-up-code&state={} HTTP/1.1\r\nHost: {LANDING}\r\nCookie: {}\r\n\r\n",
        begun.0, begun.1
    );
    browser.write_all(request.as_bytes()).await.unwrap();
    let asked = || !run.asked("/v1/people/exchange").is_empty();
    until("the exchange", asked).await;
    drop(browser);
    run.hears_of(&[handle('a')]).await;
    run.stop().await;
}

/// Reads until what came ends with `end`, or nothing more comes.
async fn read_until(s: &mut TcpStream, end: &[u8]) -> Vec<u8> {
    let mut all = Vec::new();
    while !all.ends_with(end) {
        let mut some = [0u8; 4096];
        match s.read(&mut some).await {
            Ok(n) if n > 0 => all.extend_from_slice(&some[..n]),
            _ => break,
        }
    }
    all
}

/// A quiet stream says a comment now and then, so that nothing between closes
/// it, though its session is asked for more often than that.
#[tokio::test]
async fn a_quiet_stream_says_that_it_is_there() {
    let run = Run::start().await;
    run.is_quiet();
    let cookie = run.sign_in(LANDING).await;
    let mut s = run.stream(&cookie, "/live").await;
    read_until(&mut s, b": keep\n\n\r\n").await;
    for _ in 0..2 {
        let from = Instant::now();
        tokio::time::pause();
        let next = tokio::time::timeout(
            Duration::from_secs(40),
            read_until(&mut s, b": keep\n\n\r\n"),
        );
        assert!(next.await.is_ok(), "no comment came");
        tokio::time::resume();
        assert!(
            from.elapsed() >= Duration::from_secs(14),
            "{:?}",
            from.elapsed()
        );
    }
    drop(s);
    run.stop().await;
}

/// A stream whose read of the numbers is not answered ends with its session all
/// the same.
#[tokio::test]
async fn a_stream_that_waits_for_industry_ends_with_its_session() {
    let run = Run::start().await;
    run.is_quiet();
    let cookie = run.sign_in(LANDING).await;
    let mut s = run.stream(&cookie, "/live").await;
    run.fake().record("GET", "/v1/usage", Answer::never());
    let reads = || {
        let calls = run.fake().requests().into_iter();
        calls.filter(|c| c.path == "/v1/usage").count()
    };
    let before = reads();
    tokio::time::pause();
    // The stream has no numbers, so it reads them again after five.
    for _ in 0..8 {
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    tokio::time::resume();
    assert_eq!(reads(), before + 1, "the stream waits for this one");
    run.sign_out(LANDING, &cookie).await;
    assert!(ends(&mut s).await);
    run.stop().await;
}

/// A stream that began with no numbers reads them again after five seconds, and
/// one that has some after fifteen.
#[tokio::test]
async fn a_stream_with_no_numbers_reads_them_again_soon() {
    let run = Run::start().await;
    run.is_quiet();
    let cookie = run.sign_in(LANDING).await;
    let reads = || {
        let calls = run.fake().requests().into_iter();
        calls.filter(|c| c.path == "/v1/usage").count()
    };
    let s = run.stream(&cookie, "/live").await;
    let before = reads();
    tokio::time::pause();
    for (seconds, more) in [(4, 0), (2, 1)] {
        for _ in 0..seconds {
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        assert_eq!(reads(), before + more, "{seconds}");
    }
    tokio::time::resume();
    drop(s);
    run.stop().await;
}

/// A window that closes ends its stream, also while industry is slow: nothing
/// is left open at industry for it.
#[tokio::test]
async fn a_closed_window_leaves_nothing_open_at_industry() {
    let run = Run::start().await;
    run.is_quiet();
    let cookie = run.sign_in(LANDING).await;
    let s = run.stream(&cookie, "/live").await;
    run.fake().record("GET", "/v1/usage", Answer::never());
    let reads = || {
        let calls = run.fake().requests().into_iter();
        calls.filter(|c| c.path == "/v1/usage").count()
    };
    let before = reads();
    tokio::time::pause();
    // The stream has no numbers, so it reads them again after five.
    for _ in 0..8 {
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    tokio::time::resume();
    assert_eq!(reads(), before + 1, "the stream waits for this one");
    // The stream's own connection, and the one of the read.
    let open = run.fake().open();
    drop(s);
    for _ in 0..300 {
        if run.fake().open() + 2 <= open {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(run.fake().open() + 2 <= open, "{open}");
    run.stop().await;
}

/// One cookie of the browser's that does not read takes none of ours with it: a
/// sign-in, a session and a sign-out go as without it. A name that is ours but
/// for a space of another alphabet before it is not ours.
#[tokio::test]
async fn a_cookie_that_does_not_read_is_left_out_alone() {
    let run = Run::start().await;
    run.signs_in("person-2", &handle('b'));
    let theirs = run.sign_in(LANDING).await;
    run.signs_in("person-1", &handle('a'));
    for odd in ["a=\u{e9}", "\u{e9}=1", &format!("\u{2000}{theirs}")] {
        let (state, nonce) = run.begin(LANDING).await;
        let begun = (state, format!("{odd}; {nonce}"));
        let got = run.come_back(LANDING, "made-up-code", &begun).await;
        assert_eq!(got.status, 303, "{odd}: {}", got.body);
        let mine = got.cookie(COOKIE);
        assert!(!run.is_in(LANDING, odd).await, "{odd}");
        for with in [format!("{odd}; {mine}"), format!("{mine}; {odd}")] {
            let page = run.get(LANDING, "/", Some(&with)).await;
            assert!(page.body.contains("person-1"), "{with}");
        }
        run.sign_out(LANDING, &format!("{mine}; {odd}")).await;
        assert!(!run.is_in(LANDING, &mine).await, "{odd}");
    }
    assert!(run.is_in(LANDING, &theirs).await);
    run.hears_of(&[handle('a'), handle('a'), handle('a')]).await;
    run.stop().await;
}

/// A start after one that failed goes by the `hello` it read itself: people are
/// sent to the code host that one names.
#[tokio::test]
async fn a_later_start_goes_by_its_own_code_host() {
    let taken = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = taken.local_addr().expect("an address").to_string();
    let fake = FakeIndustry::start().await.expect("no fake ui.sock");
    fake.record("GET", "/v1/hello", Answer::json(&hello(&at)));
    let mount = through_industry(fake.path());
    let first = run_with(fake.path(), &BindsItself, std::future::pending(), mount).await;
    assert!(matches!(first, Err(Error::Bind(_))), "{first:?}");

    let run = Run::on("other.example.org").await;
    let link = "https://other.example.org/sign-in";
    let link = json!({ "url": link });
    run.fake()
        .record("POST", "/v1/people/link", Answer::json(&link));
    let got = run.get(LANDING, "/auth/signin", None).await;
    assert_eq!(got.header("location"), link["url"].as_str(), "{}", got.body);
    run.stop().await;
}

/// Each live stream ends with the session it was opened in: at a sign-out, at
/// the end of the login, at the end of the sign-in at the provider, and a day
/// after the sign-in. Another's goes on.
#[tokio::test]
async fn a_live_stream_ends_with_its_session() {
    let run = Run::start().await;
    run.is_quiet();
    let known = json!({"factories": ["acme"], "repos": {}, "endpoints": []});
    run.fake().record("GET", "/v1/known", Answer::json(&known));
    let day = NOW + SESSION_MAX + 1;
    let open = async |login: &str, d: char, path: &str| {
        // One of them has a sign-in that ends a minute into the second day.
        let end = if d == 'f' { day + 60 } else { people::ENDS_AT };
        run.signs_in_until(login, &handle(d), end);
        let cookie = run.sign_in(LANDING).await;
        let s = run.stream(&cookie, path).await;
        (cookie, s)
    };
    // The day is over for these two, and not for who signs in later.
    let (_, mut old) = open("person-3", 'c', "/live").await;
    let (_, mut old_of_factory) = open("person-4", 'd', "/factory/acme/live").await;
    run.clock.fetch_add(SESSION_MAX + 1, Ordering::SeqCst);
    let (out, mut left) = open("person-1", 'a', "/live").await;
    let (gone, mut ended) = open("person-2", 'b', "/factory/acme/live").await;
    let (_, mut over) = open("person-6", 'f', "/live").await;
    let (_, mut stays) = open("person-5", 'e', "/live").await;
    run.sign_out(LANDING, &out).await;
    run.ride("person-2", &gone, signed_out()).await;
    run.clock.fetch_add(60, Ordering::SeqCst);
    let all = tokio::join!(
        ends(&mut over),
        ends(&mut old),
        ends(&mut old_of_factory),
        ends(&mut left),
        ends(&mut ended),
        ends(&mut stays),
    );
    assert_eq!(all, (true, true, true, true, true, false));
    // The program waits at its stop for a stream that is open.
    drop(stays);
    run.stop().await;
}

/// The end that industry names with the person is the end of their sessions,
/// on each site, and one that has passed is a failed sign-in.
#[tokio::test]
async fn a_session_ends_when_industry_said_it_would() {
    let run = Run::start().await;
    run.signs_in_until("person-1", &handle('a'), NOW + 100);
    let landing = run.sign_in(LANDING).await;
    let chat = run.session_on(CHAT, &landing).await;
    let host = run.session_on(HOST, &landing).await;
    run.clock.fetch_add(99, Ordering::SeqCst);
    for (site, cookie) in [(LANDING, &landing), (CHAT, &chat), (HOST, &host)] {
        assert!(run.is_in(site, cookie).await, "{site}");
    }
    run.clock.fetch_add(1, Ordering::SeqCst);
    for (site, cookie) in [(LANDING, &landing), (CHAT, &chat), (HOST, &host)] {
        assert!(!run.is_in(site, cookie).await, "{site}");
    }
    run.hears_of(&[handle('a')]).await;
    let begun = run.begin(CHAT).await;
    let got = run.come_back(CHAT, "made-up-code", &begun).await;
    hold_refusal(&got, 400, "the sign-in is over at the provider already");
    run.hears_of(&[handle('a'), handle('a')]).await;
    run.stop().await;
}

/// Industry hears of the handle of a session that is past its time, also when
/// nobody comes back with it.
#[tokio::test]
async fn industry_hears_of_a_session_nobody_comes_back_with() {
    let run = Run::start().await;
    run.sign_in(LANDING).await;
    run.clock.fetch_add(SESSION_MAX + 1, Ordering::SeqCst);
    // The runtime's time goes on by itself while everybody waits.
    tokio::time::pause();
    for _ in 0..70 {
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    tokio::time::resume();
    run.hears_of(&[people::HANDLE.to_owned()]).await;
    run.stop().await;
}

/// 27 over the seam: asked anew each time, for the person's own handle and the
/// one factory. What is not known refuses, and `signed-out` ends the login.
#[tokio::test]
async fn who_may_read_is_asked_each_time_for_one_person_and_factory() {
    let fake = FakeIndustry::start().await.expect("no fake ui.sock");
    fake.record_people("acme");
    let industry = Industry::at(fake.path(), super::ADAPTER_HOST);
    let origin = "http://industry.example".to_owned();
    let sign_in = SignIn::new(
        Given {
            auth: Arc::new(Auth::new(Sites {
                origin: origin.clone(),
            })),
            exchange: industry.clone(),
            log: Box::new(|_| {}),
            bar: default_bar(),
            clock: Arc::new(|| NOW),
        },
        tehas_interface_auth::places::Size::WHOLE,
    );
    let given = tehas_interface_server::Given {
        origin,
        apis: axum::http::HeaderValue::from_static("door=1.0"),
        headers: axum::http::HeaderMap::new(),
        clock: Arc::new(|| NOW),
        limits: tehas_interface_server::Limits::default(),
    };
    let on = SiteSessions::new(
        Arc::clone(&sign_in),
        Site::Industry,
        industry.clone(),
        &given,
    );
    let on = on.expect("the site's own origin");
    let mut sessions = Vec::new();
    for (login, d) in [("person-1", 'a'), ("person-2", 'b')] {
        let person = Person::new(login.to_owned(), Secret::new(handle(d)), None);
        let id = sign_in.auth().open_session(person, NOW).unwrap();
        let mut headers = axum::http::HeaderMap::new();
        headers.insert("cookie", format!("{COOKIE}={id}").parse().unwrap());
        sessions.push(on.signed_in(&headers).await.unwrap().unwrap());
    }
    let says = |word: &str| {
        let answer = Answer::json(&json!({ "reads": word }));
        fake.record("GET", "/v1/people/reads/acme", answer);
    };
    let (one, two) = (&sessions[0], &sessions[1]);
    for (word, reads) in [("yes", Some(true)), ("no", Some(false)), ("unsure", None)] {
        says(word);
        for session in [one, two] {
            assert_eq!(on.reads(session, "acme").await.ok(), reads, "{word}");
        }
    }
    assert_eq!(
        on.reads(one, "other").await.ok(),
        Some(false),
        "no such factory"
    );
    let asked = fake.requests().into_iter();
    let who: Vec<_> = asked
        .map(|c| c.header("x-industry-person").unwrap()[..1].to_owned())
        .collect();
    assert_eq!(who.concat(), "abababa");
    let reads = tehas_interface_auth::Readers::reads;
    let gone = signed_out();
    fake.record("GET", "/v1/people/reads/acme", gone);
    assert_eq!(
        reads(&industry, &one.person, "acme").await,
        Reads::SignedOut
    );
    assert!(on.reads(one, "acme").await.is_err());
    assert!(!on.live(one) && on.live(two));
}
