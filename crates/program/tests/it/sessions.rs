//! N6a: the people's sessions and the gate in the program (the design's
//! 3.1 and 3.2). The program runs over `run_with` with a fake provider
//! of the auth tests' kind, and the recording fake industry of N2a
//! stands at `ui.sock`: it answers `hello` and the public family, and
//! remembers every call. The people come to the listener as Caddy
//! writes it, with the `Host` and the cookies they would bring, and the
//! questions are U3a's: who meets the gate, who trades a code for a
//! session, who carries a sign-in between the sites, and who ends when
//! industry says the provider no longer takes the credential (the
//! design's 2.6). The words of every answer are the crate's, copied
//! from industry: the tests hold them as they are.

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, Ordering};

use serde_json::Value;
use tehas_interface_auth::{COOKIE, Exchange, Framed, NONCE, Person, Secret, Told, callback, form};
use tehas_interface_fake_industry::{Answer, FakeIndustry};
use tehas_interface_pages::routes::{Site, core_routes};
use tehas_interface_program::sessions::Mount;
use tehas_interface_program::{Error, run_with};
use tehas_interface_routes::{Audience, Method, Methods};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpSocket, TcpStream};
use tokio::sync::oneshot;

use super::{Answer as Line, hello, own_port, wait_for};

/// The time the clock keeps, until a test moves it.
const NOW: i64 = 1_800_000_000;
/// The handle the fake provider gives everyone. It never reaches an
/// answer: the crate keeps it in the session alone.
const HANDLE: &str = "made-up-handle";
/// The sentence the fake provider refuses a bad code with. It is the
/// person's word, shown as it is (the crate's rule for refusals).
const REFUSED: &str = "the provider refused the sign-in";

/// A provider that signs in whoever brings `good` as the person the
/// tests' own making, `person-1`, and whoever brings `again` as their
/// second, `person-2`. It notes each site and code it was asked for, so
/// a test can tell a traded code from one that never left.
#[derive(Clone, Default)]
struct Provider {
    asked: Arc<Mutex<Vec<(String, String)>>>,
}

impl Provider {
    /// The trades this provider was asked for, in their order.
    fn asked(&self) -> Vec<(String, String)> {
        self.asked.lock().expect("the lock is never held").clone()
    }
}

impl Exchange for Provider {
    async fn link(&self, site: &str, state: &Secret) -> Result<String, String> {
        let state = state.expose();
        Ok(format!(
            "https://provider.example/sign-in?back={}&state={state}&more=1",
            form(&callback(site))
        ))
    }

    async fn person(&self, site: &str, code: &Secret) -> Result<Person, String> {
        tokio::task::yield_now().await;
        self.asked
            .lock()
            .expect("the lock is never held")
            .push((site.to_owned(), code.expose().to_owned()));
        let login = match code.expose() {
            "good" => "person-1",
            "again" => "person-2",
            _ => return Err(REFUSED.to_owned()),
        };
        Ok(Person::new(login.to_owned(), Secret::new(HANDLE), None))
    }

    async fn sign_out(&self, _: &Person) -> Told {
        Told::Done
    }

    /// Nobody asks this one for a code: tests/it/frame.rs asks industry.
    async fn frame(&self, _: &Person, _: &str, _: &str) -> Framed {
        Framed::SignedOut
    }
}

/// The `hello` of a whole release at `port`: a landing, a chat, one
/// factory with its host site, and one annex view.
fn hello_at(port: u16) -> Value {
    hello(&format!("127.0.0.1:{port}"))
}

/// The program, run with its sessions mounted: the same start the
/// binary takes (`run_with`), over a recording fake industry that has
/// been shown its `hello`, and over the test's own provider and clock.
pub struct Seated {
    port: u16,
    _held: TcpSocket,
    pub fake: FakeIndustry,
    provider: Provider,
    stop: Option<oneshot::Sender<()>>,
    life: Option<tokio::task::JoinHandle<Result<(), Error>>>,
}

impl Seated {
    /// Start with the default provider: `good` signs in `person-1`.
    pub async fn start() -> Seated {
        Seated::with(Provider::default()).await
    }

    async fn with(provider: Provider) -> Seated {
        Seated::with_hello(provider, hello_at).await
    }

    async fn with_hello(provider: Provider, hello_at: impl Fn(u16) -> Value) -> Seated {
        for _ in 0..3 {
            let (port, held) = own_port();
            let fake = FakeIndustry::start().await.expect("no fake ui.sock");
            fake.record("GET", "/v1/hello", Answer::json(&hello_at(port)));
            let (stop, stopped) = oneshot::channel();
            let path = fake.path().to_owned();
            let clock = Arc::new(AtomicI64::new(NOW));
            let told = Arc::clone(&clock);
            let mount = Mount {
                exchange: {
                    let provider = provider.clone();
                    Box::new(move |_| provider)
                },
                bar: tehas_interface_program::sessions::default_bar(),
                clock: Arc::new(move || told.load(Ordering::SeqCst)),
            };
            let life = tokio::spawn(async move {
                run_with(
                    &path,
                    &tehas_interface_program::Listener::BindsItself,
                    async move {
                        let _ = stopped.await;
                    },
                    mount,
                )
                .await
            });
            // The port opens after the `hello` round and the bind, and
            // the word on `/health` says the one who opened it is our
            // program.
            if wait_for(port).await && super::answers_our_health(port).await {
                return Seated {
                    port,
                    _held: held,
                    fake,
                    provider,
                    stop: Some(stop),
                    life: Some(life),
                };
            }
            let _ = stop.send(());
            let _ = life.await;
        }
        panic!("the people's listener never opened");
    }

    /// One request as Caddy writes it: raw HTTP/1.1, the named headers,
    /// closed at the answer.
    pub async fn ask(&self, host: &str, method: &str, path: &str, with: &[(&str, &str)]) -> Got {
        ask(self.port, host, method, path, with).await
    }
    async fn get(&self, host: &str, path: &str, with: &[(&str, &str)]) -> Got {
        self.ask(host, "GET", path, with).await
    }

    /// Ask it to stop, and hold it to the answer: a clean end.
    pub async fn stop(mut self) {
        let _ = self.stop.take().expect("already stopped").send(());
        let life = self.life.take().expect("already stopped");
        life.await
            .expect("the program died")
            .expect("the program stopped badly");
        self.fake.stop();
    }

    /// The button on `host`: the state the provider is sent, and the
    /// nonce cookie as the browser holds it.
    async fn start_sign_in(&self, host: &str) -> (String, String) {
        let got = self.get(host, "/auth/signin?back=%2F", &[]).await;
        assert_eq!(got.status, 303, "the button redirects: {}", got.body);
        let location = got.header("location").unwrap_or_default().to_owned();
        assert!(
            location.starts_with("https://provider.example/sign-in?"),
            "{location} is nobody's sign-in"
        );
        (state_in(&location), got.cookie(NONCE))
    }

    /// A whole sign-in on `host` with `code`: the session cookie it set.
    pub async fn sign_in(&self, host: &str, code: &str) -> String {
        let (state, nonce) = self.start_sign_in(host).await;
        let got = self
            .get(
                host,
                &format!("/auth/callback?code={code}&state={state}"),
                &[("cookie", &nonce)],
            )
            .await;
        assert_eq!(got.status, 303, "the sign-in opens: {}", got.body);
        got.cookie(COOKIE)
    }
}

/// One request as Caddy writes it: raw HTTP/1.1, the named headers,
/// closed at the answer.
pub async fn ask(port: u16, host: &str, method: &str, path: &str, with: &[(&str, &str)]) -> Got {
    ask_with(port, (host, method, path), with, "").await
}

/// [`ask`], with `body` after the headers.
pub async fn ask_with(
    port: u16,
    (host, method, path): (&str, &str, &str),
    with: &[(&str, &str)],
    body: &str,
) -> Got {
    let mut stream = TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("no people's listener");
    let mut request = format!("{method} {path} HTTP/1.1\r\nHost: {host}\r\n").into_bytes();
    for (name, value) in with {
        request.extend_from_slice(format!("{name}: {value}\r\n").as_bytes());
    }
    if !body.is_empty() {
        request.extend_from_slice(format!("Content-Length: {}\r\n", body.len()).as_bytes());
    }
    request.extend_from_slice(b"Connection: close\r\n\r\n");
    request.extend_from_slice(body.as_bytes());
    stream.write_all(&request).await.expect("no write");
    answer_on(stream).await
}

/// The answer that comes on `stream`, which ends with it.
pub async fn answer_on(mut stream: TcpStream) -> Got {
    let mut bytes = Vec::new();
    stream.read_to_end(&mut bytes).await.expect("no read");
    let at = bytes
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("no end of headers");
    let head = String::from_utf8_lossy(&bytes[..at]).into_owned();
    let body = String::from_utf8_lossy(&bytes[at + 4..]).into_owned();
    let status: u16 = head
        .split_whitespace()
        .nth(1)
        .expect("no status line")
        .parse()
        .expect("no status code");
    let headers = head
        .lines()
        .skip(1)
        .filter_map(|line| {
            let (name, value) = line.split_once(':')?;
            Some((name.trim().to_ascii_lowercase(), value.trim().to_owned()))
        })
        .collect();
    Got {
        status,
        headers,
        body,
    }
}

/// One answer of the listener: the status, every header in its order,
/// and the body as text.
#[derive(Debug)]
pub struct Got {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl Got {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// Each `Set-Cookie`, whole.
    fn set(&self) -> Vec<String> {
        self.headers
            .iter()
            .filter(|(name, _)| name == "set-cookie")
            .map(|(_, value)| value.clone())
            .collect()
    }

    /// The cookie `name` it sets, as a whole pair. No cookie that names
    /// itself empty: an ended session is a cleared one, and a test that
    /// wants the pair wants a live one.
    ///
    /// On https the name has the `__Host-` prefix.
    pub fn cookie(&self, name: &str) -> String {
        let set = self.set();
        set.iter()
            .filter_map(|c| c.split(';').next())
            .find(|pair| {
                let plain = pair.strip_prefix("__Host-").unwrap_or(pair);
                plain.starts_with(&format!("{name}=")) && !pair.ends_with('=')
            })
            .unwrap_or_else(|| panic!("no live {name} in {set:?}"))
            .to_owned()
    }

    /// Whether it set a live cookie under `name` at all.
    pub fn sets_cookie(&self, name: &str) -> bool {
        self.set()
            .iter()
            .filter_map(|c| c.split(';').next())
            .any(|pair| pair.starts_with(&format!("{name}=")) && !pair.ends_with('='))
    }

    /// The answer as `hold_problem` reads one.
    pub(super) fn line(&self) -> Line {
        Line {
            status: self.status,
            content_type: self.header("content-type").unwrap_or_default().to_owned(),
            body: self.body.clone(),
        }
    }
}

/// The state in a sign-in or hand-off address.
pub fn state_in(url: &str) -> String {
    let rest = url.split("state=").nth(1).expect("a state");
    rest.split('&').next().expect("a state end").to_owned()
}

/// Hold a refusal of the crate or of the program to its shape and its
/// word: the one problem shape, the title as it was written. The type
/// of the crate's refusals names industry on purpose (the 2.x contract
/// keeps them), so it is not held to the program's own prefix.
pub fn hold_refusal(got: &Got, status: u16, title: &str) {
    assert_eq!(got.status, status, "wrong status: {}", got.body);
    assert_eq!(
        got.header("content-type"),
        Some("application/problem+json"),
        "a refusal that is not a problem: {}",
        got.body
    );
    let problem: Value = serde_json::from_str(&got.body).expect("a problem reads as JSON");
    assert_eq!(problem["title"], title, "{}", got.body);
    assert_eq!(problem["status"], status);
}

/// A personless page on the landing site meets the gate where the gate
/// answers (the design's 3.2, U3a): the sign-in page, its words the
/// crate's, with the button to the provider through the site's own
/// sign-in path.
#[tokio::test]
async fn a_personless_page_on_the_landing_answers_the_sign_in_page() {
    let seated = Seated::start().await;
    let got = seated.get("industry.example", "/", &[]).await;
    assert_eq!(got.status, 200, "{}", got.body);
    assert_eq!(got.header("content-type"), Some("text/html; charset=utf-8"));
    assert!(
        got.body.contains("Sign in with Example Forge"),
        "the page says how to sign in: {}",
        got.body
    );
    assert!(
        got.body.contains("/auth/signin?back="),
        "the button goes through the site's own sign-in: {}",
        got.body
    );
    seated.stop().await;
}

/// A chat page for nobody signed in is handed to the landing site, as
/// the crate gives the hand-offs: a 303 to the landing's `/auth/pass`
/// for a fresh state, with the nonce cookie the browser must bring back.
#[tokio::test]
async fn a_chat_page_without_a_session_is_handed_to_the_landing_site() {
    let seated = Seated::start().await;
    let got = seated.get("chat.example", "/room", &[]).await;
    assert_eq!(got.status, 303, "the chat hands off: {}", got.body);
    let location = got.header("location").unwrap_or_default().to_owned();
    assert!(
        location.starts_with("http://industry.example/auth/pass?state="),
        "{location} is not the landing's pass"
    );
    assert!(got.sets_cookie(NONCE), "the browser keeps a nonce");
    seated.stop().await;
}

/// The data paths answer 401 where a page meets the sign-in: the gate's
/// own word, "sign in first", on the chat's lines and on a landing
/// document alike (the crate's rule for what wants data).
#[tokio::test]
async fn a_data_path_without_a_session_says_sign_in_first() {
    let seated = Seated::start().await;
    let got = seated.get("chat.example", "/api/acme/lines", &[]).await;
    hold_refusal(&got, 401, "sign in first");
    let got = seated.get("industry.example", "/status.json", &[]).await;
    hold_refusal(&got, 401, "sign in first");
    seated.stop().await;
}

/// A good state and a good code open the session: the callback trades
/// the code with the provider once, sets the session cookie as the crate
/// writes it, and after it the person is read by name, past the gate:
/// the same page that answered the sign-in now waits with its site's
/// pages, and a second person, signed in beside the first, holds a
/// session of their own (their names part at the ending, held by the
/// `signed-out` test).
#[tokio::test]
async fn a_good_state_and_code_open_the_session_and_the_person_is_read_by_name() {
    let seated = Seated::start().await;
    let (state, nonce) = seated.start_sign_in("industry.example").await;
    let got = seated
        .get(
            "industry.example",
            &format!("/auth/callback?code=good&state={state}"),
            &[("cookie", &nonce)],
        )
        .await;
    assert_eq!(got.status, 303, "the sign-in opens: {}", got.body);
    let cookie = got.cookie(COOKIE);
    let (_, id) = cookie.split_once('=').expect("a session pair");
    assert_eq!(id.len(), 64, "the id is the crate's 64 hex characters");
    assert!(
        id.bytes().all(|b| b.is_ascii_hexdigit()),
        "the id is hex: {id}"
    );
    // The provider was asked for the code alone, on the landing's own
    // site, and for nothing that was not handed to it.
    assert_eq!(
        seated.provider.asked(),
        vec![("http://industry.example".to_owned(), "good".to_owned())]
    );
    // The person is read by name: past the gate, no longer nobody, the
    // landing answers the person, and the bar holds the person's name
    // beside Sign out (the shell's, as industry draws it). The reads the
    // page asks for are not recorded on this fake, and the page stands
    // anyway, each unread panel as the pages crate draws an unread one.
    let got = seated
        .get("industry.example", "/", &[("cookie", &cookie)])
        .await;
    assert_eq!(
        got.status, 200,
        "the person meets the landing: {}",
        got.body
    );
    assert_eq!(got.header("content-type"), Some("text/html; charset=utf-8"));
    assert!(
        got.body.contains("person-1"),
        "the bar reads the person by name: {}",
        got.body
    );
    // A second person signs in beside them, of their own name and their
    // own session id.
    let other = seated.sign_in("industry.example", "again").await;
    assert_ne!(other, cookie, "two people, two session ids");
    seated.stop().await;
}

/// A bad state or a bad code opens nothing: 400, no cookie to call a
/// session, and the reason of the failure carried in the answer for the
/// person to read (the crate's own sentence, or the provider's).
#[tokio::test]
async fn a_bad_state_or_code_opens_no_session_and_carries_the_reason() {
    let seated = Seated::start().await;
    // A state the program never gave out.
    let got = seated
        .get(
            "industry.example",
            "/auth/callback?code=good&state=0000000000000000000000000000000000000000000000000000000000000000",
            &[],
        )
        .await;
    hold_refusal(
        &got,
        400,
        "the sign-in is not one this browser started, or it took too long",
    );
    assert!(!got.sets_cookie(COOKIE), "no session for a forged state");
    // A state that is one of ours, with a code the provider refuses.
    let (state, nonce) = seated.start_sign_in("industry.example").await;
    let got = seated
        .get(
            "industry.example",
            &format!("/auth/callback?code=bad&state={state}"),
            &[("cookie", &nonce)],
        )
        .await;
    hold_refusal(&got, 400, REFUSED);
    assert!(
        got.body.contains(REFUSED),
        "the reason rides to the person: {}",
        got.body
    );
    assert!(!got.sets_cookie(COOKIE), "no session for a refused code");
    seated.stop().await;
}

/// The hand-off carries a sign-in made on the landing to the chat's own
/// cookie, as the crate gives it: the chat's 303 to the landing's pass,
/// the pass answered to the signed-in browser with a one-use code, the
/// chat trading it in the browser that holds its nonce, and after it the
/// chat reads its person by its own cookie.
#[tokio::test]
async fn the_hand_off_carries_a_sign_in_made_on_the_landing_to_the_chat() {
    let seated = Seated::start().await;
    let landing = seated.sign_in("industry.example", "good").await;
    // The chat, for nobody signed in there: the hand-off starts.
    let got = seated.get("chat.example", "/room", &[]).await;
    assert_eq!(got.status, 303, "the chat hands off: {}", got.body);
    let state = state_in(got.header("location").unwrap_or_default());
    let nonce = got.cookie(NONCE);
    // The landing site trades the state for a code, for the browser it
    // was started in, which is the one holding the landing session.
    let pass = seated
        .get(
            "industry.example",
            &format!("/auth/pass?state={state}"),
            &[("cookie", &landing)],
        )
        .await;
    assert_eq!(pass.status, 303, "the pass answers: {}", pass.body);
    let location = pass.header("location").unwrap_or_default().to_owned();
    assert!(
        location.starts_with("http://chat.example/auth/take?code="),
        "{location} is not the chat's take"
    );
    let code = location.split("code=").nth(1).expect("a code").to_owned();
    // The chat takes it once, in the browser that asked, and opens its
    // own session of the same person.
    let got = seated
        .get(
            "chat.example",
            &format!("/auth/take?code={code}"),
            &[("cookie", &nonce)],
        )
        .await;
    assert_eq!(got.status, 303, "the take answers: {}", got.body);
    let chat = got.cookie(COOKIE);
    assert_ne!(chat, landing, "the chat holds a cookie of its own");
    // And it is the same person: the chat's own cookie passes its gate, to
    // the answer of a path that is no page of the site.
    let got = seated
        .get("chat.example", "/room", &[("cookie", &chat)])
        .await;
    assert_eq!((got.status, got.body.as_str()), (404, "Not found.\n"));
    seated.stop().await;
}

/// Sign-out ends the sessions: the site clears its cookie and the
/// person is nobody again, and the sessions handed from that sign-in
/// end with it, so the chat's cookie meets the gate too (the family
/// rule, as `Auth::sign_out` holds it).
#[tokio::test]
async fn sign_out_ends_the_session_and_the_same_cookie_meets_the_gate_again() {
    let seated = Seated::start().await;
    let landing = seated.sign_in("industry.example", "good").await;
    let chat = hand_off(&seated, &landing).await;
    let got = seated
        .ask(
            "industry.example",
            "POST",
            "/auth/signout",
            &[("origin", "http://industry.example"), ("cookie", &landing)],
        )
        .await;
    assert_eq!(got.status, 303, "sign-out redirects home: {}", got.body);
    // The same cookies now meet the gate where they passed it.
    let got = seated
        .get("industry.example", "/", &[("cookie", &landing)])
        .await;
    assert!(
        got.body.contains("Sign in with Example Forge"),
        "the landing cookie is nobody again: {}",
        got.body
    );
    let got = seated
        .get("chat.example", "/room", &[("cookie", &chat)])
        .await;
    assert_eq!(
        got.status,
        303,
        "the family ended with it: {}",
        got.header("location").unwrap_or_default()
    );
    seated.stop().await;
}

/// The chat's cookie, traded for the code the landing handed it.
async fn hand_off(seated: &Seated, landing: &str) -> String {
    let got = seated.get("chat.example", "/room", &[]).await;
    assert_eq!(got.status, 303, "the chat hands off: {}", got.body);
    let state = state_in(got.header("location").unwrap_or_default());
    let nonce = got.cookie(NONCE);
    let pass = seated
        .get(
            "industry.example",
            &format!("/auth/pass?state={state}"),
            &[("cookie", landing)],
        )
        .await;
    assert_eq!(pass.status, 303, "the pass answers: {}", pass.body);
    let code = pass
        .header("location")
        .unwrap_or_default()
        .split("code=")
        .nth(1)
        .expect("a code")
        .to_owned();
    let got = seated
        .get(
            "chat.example",
            &format!("/auth/take?code={code}"),
            &[("cookie", &nonce)],
        )
        .await;
    assert_eq!(got.status, 303, "the take answers: {}", got.body);
    got.cookie(COOKIE)
}

/// A `signed-out` answer from industry ends every session of that login
/// on every site, the way industry's `end_login` does today (the
/// design's 2.6): after the person's call that got it the landing cookie
/// is nobody, the second site's cookie is dead too, and the other
/// person's sessions ride on, untouched, because it was that login and
/// no other that the provider let go. The answer itself is not edited:
/// the family is byte for byte, and the ending is added beside it. Where
/// no session rode, nothing ended: the 401 that came for a stranger
/// passed as it came and took nothing from anyone signed in.
#[tokio::test]
async fn a_signed_out_answer_ends_every_session_of_that_login() {
    let seated = Seated::start().await;
    let one = seated.sign_in("industry.example", "good").await;
    let one_chat = hand_off(&seated, &one).await;
    let two = seated.sign_in("industry.example", "again").await;
    seated.fake.record(
        "GET",
        "/v1/public/host/quiet.json",
        Answer::problem(
            401,
            "signed-out",
            "the provider no longer takes this credential",
        ),
    );
    // A call with no one riding: the family is byte for byte, the 401
    // of the route passes as industry wrote it, and it ends nothing.
    // Both people's sessions are the proof it stood.
    let got = seated
        .get("acme-host.example", "/host/quiet.json", &[])
        .await;
    assert_eq!(got.status, 401, "the route's own 401: {}", got.body);
    assert!(
        got.body.contains("signed-out"),
        "the words are industry's: {}",
        got.body
    );
    let got = seated
        .get("industry.example", "/", &[("cookie", &one)])
        .await;
    assert_eq!(
        got.status, 200,
        "the first person's session still rides: {}",
        got.body
    );
    let got = seated
        .get("industry.example", "/", &[("cookie", &two)])
        .await;
    assert_eq!(
        got.status, 200,
        "the second person's sessions stand too: {}",
        got.body
    );
    // A factory's own site reads no session, whatever cookie comes: the
    // same answer there ends nothing.
    let got = seated
        .get("acme.example", "/host/quiet.json", &[("cookie", &one)])
        .await;
    assert_eq!(got.status, 401, "the route's own 401: {}", got.body);
    let got = seated
        .get("industry.example", "/", &[("cookie", &one)])
        .await;
    assert!(got.body.contains("person-1"), "nobody rode there");
    // The person's own call: they rode on it, the provider let go, and
    // the answer still carries back as industry wrote it.
    let got = seated
        .get("acme-host.example", "/host/quiet.json", &[("cookie", &one)])
        .await;
    assert_eq!(got.status, 401, "the answer is not edited: {}", got.body);
    assert!(got.body.contains("signed-out"), "{}", got.body);
    // Every session of that login is gone, on every site: the landing
    // cookie meets the sign-in page again, and the second site's cookie
    // is dead too.
    let got = seated
        .get("industry.example", "/", &[("cookie", &one)])
        .await;
    assert!(
        got.body.contains("Sign in with Example Forge"),
        "the landing cookie ended with the login: {}",
        got.body
    );
    let got = seated
        .get("chat.example", "/api/acme/lines", &[("cookie", &one_chat)])
        .await;
    hold_refusal(&got, 401, "sign in first");
    // And it was that login alone: the second person's sessions ride on.
    let got = seated
        .get("industry.example", "/", &[("cookie", &two)])
        .await;
    assert_eq!(
        got.status, 200,
        "the second person still meets the landing: {}",
        got.body
    );
    assert!(
        got.body.contains("person-2"),
        "and it is their own page: {}",
        got.body
    );
    seated.stop().await;
}

/// What the files answer is held by the files test; this is the one
/// word the sessions must not disturb: `/health` is the word `ok` from
/// any `Host`, signed in or not, and never meets the gate (the design's
/// 2.5).
#[tokio::test]
async fn health_stands_outside_the_gate() {
    let seated = Seated::start().await;
    let landing = seated.sign_in("industry.example", "good").await;
    let got = seated.ask("chat.example", "GET", "/health", &[]).await;
    assert_eq!(got.status, 200, "the health word answers: {}", got.body);
    assert_eq!(
        got.header("content-type"),
        Some("text/plain; charset=utf-8")
    );
    assert_eq!(got.body, "ok");
    let with = [("cookie", landing.as_str())];
    let got = seated.ask("chat.example", "GET", "/health", &with).await;
    assert_eq!(
        got.status, 200,
        "the health word answers the signed-in too: {}",
        got.body
    );
    assert_eq!(got.body, "ok");
    seated.stop().await;
}

/// A path that is not plain is refused before anything else of the
/// site: a path that climbs, or hides a slash, a dot or a percent,
/// meets 400 on its way to no route, files, public family and gate
/// alike (the rule of industry's own site, and the caller duty the
/// mounted sign-in takes on). Industry never sees a disguised path, and
/// a stranger's `Host` stays nobody's first of all: the `Host` is
/// judged before the path, and plain calls of the same shapes ride on.
#[tokio::test]
async fn a_path_that_is_not_plain_is_refused_before_anything() {
    let seated = Seated::start().await;
    seated.fake.record(
        "GET",
        "/v1/public/host/plain.json",
        Answer::json(&serde_json::json!({"ok": true})),
    );
    let asked = seated.fake.requests().len();
    for path in [
        "/%2e%2e/admin",
        "/%2E%2E/admin",
        "/host/%2fsecret",
        "/a/../b",
        "/./secret",
        "/auth/%252e/callback",
    ] {
        let got = seated.get("industry.example", path, &[]).await;
        super::hold_problem(
            &got.line(),
            400,
            "bad-request",
            "the path is not a plain one",
        );
    }
    assert_eq!(
        seated.fake.requests().len(),
        asked,
        "industry never saw a disguised path, public family among them"
    );
    // A stranger's Host is nobody's site before the path is read at all.
    let got = seated.get("stranger.example", "/%2e%2e/admin", &[]).await;
    super::hold_problem(
        &got.line(),
        404,
        "no-site",
        "no site of this listener answers that Host",
    );
    // The plain shape the disguises mimic still rides on: the refusal
    // holds disguises, not routes.
    let got = seated
        .get("acme-host.example", "/host/plain.json", &[])
        .await;
    assert_eq!(got.status, 200, "the plain call still passes: {}", got.body);
    seated.stop().await;
}

/// The family's answers end a login by the client's one rule: a riding 401
/// that is a problem of the kind `signed-out`, in industry's spelling. What
/// only comes near it rides back as industry wrote it and ends nothing.
#[tokio::test]
async fn only_the_exact_signed_out_ends_a_riding_login() {
    let seated = Seated::start().await;
    let one = seated.sign_in("industry.example", "good").await;
    let riding = [("cookie", one.as_str())];
    let problem = "application/problem+json";
    let near = [
        (401, "text/plain", "signed-out, says nobody"),
        (
            401,
            problem,
            r#"{"type":"urn:tehas:industry:x-signed-out"}"#,
        ),
        (
            401,
            problem,
            r#"{"type":"urn:tehas:industry:signed-out/more"}"#,
        ),
        (401, problem, r#"{"type":"urn:x:y","title":"signed-out"}"#),
        (403, problem, r#"{"type":"urn:tehas:industry:signed-out"}"#),
        (200, "application/json", r#"{"note":"signed-out"}"#),
    ];
    let path = "/host/quiet.json";
    let record = |status, content_type: &str, body: &str| {
        let answer = Answer::bytes(status, content_type, body.to_owned());
        seated
            .fake
            .record("GET", "/v1/public/host/quiet.json", answer);
    };
    for (status, content_type, body) in near {
        record(status, content_type, body);
        let got = seated.get("acme-host.example", path, &riding).await;
        assert_eq!((got.status, got.body.as_str()), (status, body));
        let got = seated.get("industry.example", "/", &riding).await;
        assert!(got.body.contains("person-1"), "{body} ended the login");
    }
    let gone = r#"{"type":"urn:tehas:industry:signed-out","title":"Sign in again."}"#;
    record(401, problem, gone);
    let got = seated.get("acme-host.example", path, &riding).await;
    assert_eq!((got.status, got.body.as_str()), (401, gone));
    let got = seated.get("industry.example", "/", &riding).await;
    assert!(got.body.contains("Sign in with Example Forge"));
    seated.stop().await;
}

/// The sign-in and the redirects go by the whole origins of `hello`: with
/// http and a port, the port is in each address and no cookie is `Secure`;
/// with https and none, each cookie is, and has the `__Host-` prefix on
/// every site. Industry's own rule, by the scheme alone.
#[tokio::test]
async fn the_sign_in_goes_by_the_whole_origin() {
    for (scheme, at) in [("http", ":8490"), ("https", "")] {
        let hello = move |port| super::hello_under(&format!("127.0.0.1:{port}"), scheme, at);
        let seated = Seated::with_hello(Provider::default(), hello).await;
        let secure = scheme == "https";
        let marked = |got: &Got| {
            let set = got.header("set-cookie").expect("a cookie");
            assert_eq!(set.contains("; Secure"), secure, "{set}");
            assert_eq!(set.starts_with("__Host-"), secure, "{set}");
        };
        let (landing, chat, host) = (
            format!("industry.example{at}"),
            format!("chat.example{at}"),
            format!("acme-host.example{at}"),
        );
        let got = seated.get(&landing, "/auth/signin?back=%2F", &[]).await;
        marked(&got);
        let back = form(&callback(&format!("{scheme}://{landing}")));
        let to = got.header("location").unwrap_or_default();
        assert!(to.contains(&format!("back={back}&")), "{to}");
        let one = seated.sign_in(&landing, "good").await;
        for site in [&chat, &host] {
            let got = seated.get(site, "/room", &[]).await;
            marked(&got);
            let to = got.header("location").unwrap_or_default().to_owned();
            assert!(
                to.starts_with(&format!("{scheme}://{landing}/auth/pass?")),
                "{to}"
            );
            let pass = format!("/auth/pass?state={}", state_in(&to));
            let got = seated.get(&landing, &pass, &[("cookie", &one)]).await;
            let to = got.header("location").unwrap_or_default();
            assert!(
                to.starts_with(&format!("{scheme}://{site}/auth/take?")),
                "{to}"
            );
        }
        // A press is the site's own by the whole origin too.
        let out = |origin: String| {
            let (seated, landing, one) = (&seated, &landing, &one);
            async move {
                let with = [("origin", origin.as_str()), ("cookie", one.as_str())];
                seated
                    .ask(landing, "POST", "/auth/signout", &with)
                    .await
                    .status
            }
        };
        assert_eq!(out(format!("{scheme}://industry.example:1")).await, 403);
        assert_eq!(out(format!("{scheme}://{landing}")).await, 303);
        seated.stop().await;
    }
}

/// The peek holds its head to the cap, and what it read rides back
/// whole before the rest of the body: a 401 longer than the cap is no
/// `signed-out`, and the person still reads every byte of what
/// industry wrote, the head neither swallowed nor doubled. The fake
/// records a body as one chunk, so the answer comes whole; the seam
/// between the read head and the streamed rest, where a live stream
/// would be read frame by frame, is the fake's limit, the same one the
/// family's SSE test names (the pile).
#[tokio::test]
async fn a_401_longer_than_the_head_cap_rides_back_whole() {
    let seated = Seated::start().await;
    let one = seated.sign_in("industry.example", "good").await;
    let long: Vec<u8> = vec![b'x'; (64 << 10) + 4096];
    seated.fake.record(
        "GET",
        "/v1/public/host/long-401",
        Answer::bytes(401, "text/plain; charset=utf-8", long),
    );
    let got = seated
        .get("acme-host.example", "/host/long-401", &[("cookie", &one)])
        .await;
    assert_eq!(got.status, 401, "the long 401 rides: {}", &got.body[..80]);
    assert_eq!(
        got.body.len(),
        (64 << 10) + 4096,
        "every byte of what the peek read rides back"
    );
    assert!(
        got.body.bytes().all(|b| b == b'x'),
        "and as the bytes that came, none doubled"
    );
    // And it ended nothing: the head that was read says nothing of the
    // credential, and the person still meets the landing.
    let got = seated
        .get("industry.example", "/", &[("cookie", &one)])
        .await;
    assert_eq!(
        got.status, 200,
        "the person still rides their session: {}",
        got.body
    );
    seated.stop().await;
}

/// The person's handle is the session's private word: the crate keeps
/// it in its table alone (the design's 3.2), so no answer the person
/// reads ever speaks it, in a body or in a header, and no public
/// call it passes on carries it either. A whole sign-in, a signed-in page,
/// a riding public call and a sign-out, held to that word by word.
#[tokio::test]
async fn the_person_s_handle_never_rides_on_an_answer() {
    let seated = Seated::start().await;
    let got = seated
        .get("industry.example", "/auth/signin?back=%2F", &[])
        .await;
    assert_eq!(got.status, 303, "the button redirects: {}", got.body);
    says_no_handle(&got);
    let state = state_in(got.header("location").unwrap_or_default());
    let nonce = got.cookie(NONCE);
    let got = seated
        .get(
            "industry.example",
            &format!("/auth/callback?code=good&state={state}"),
            &[("cookie", &nonce)],
        )
        .await;
    assert_eq!(got.status, 303, "the sign-in opens: {}", got.body);
    says_no_handle(&got);
    let cookie = got.cookie(COOKIE);
    let got = seated
        .get("industry.example", "/", &[("cookie", &cookie)])
        .await;
    says_no_handle(&got);
    seated.fake.record(
        "GET",
        "/v1/public/host/token.json",
        Answer::json(&serde_json::json!({"ok": true})),
    );
    let got = seated
        .get(
            "acme-host.example",
            "/host/token.json",
            &[("cookie", &cookie)],
        )
        .await;
    assert_eq!(got.status, 200, "the call rides: {}", got.body);
    says_no_handle(&got);
    let got = seated
        .ask(
            "industry.example",
            "POST",
            "/auth/signout",
            &[("origin", "http://industry.example"), ("cookie", &cookie)],
        )
        .await;
    assert_eq!(got.status, 303, "sign-out redirects home: {}", got.body);
    says_no_handle(&got);
    // Industry got the word where the design has it alone: in the person's
    // header of the question whether they may read a factory (call 27), which
    // the bar asks. No other header and no body of any call carries it.
    let mut named = 0;
    let needle = HANDLE.as_bytes();
    for seen in seated.fake.requests() {
        assert!(
            !seen
                .body
                .as_ref()
                .windows(needle.len())
                .any(|w| w == needle),
            "the handle reached industry on a call body of {}",
            seen.path
        );
        for (name, value) in &seen.headers {
            if name == "x-industry-person" && seen.path == "/v1/people/reads/acme" {
                assert_eq!(value.as_ref() as &[u8], needle);
                named += 1;
                continue;
            }
            assert!(
                !value.windows(needle.len()).any(|w| w == needle),
                "the handle reached industry on a {} of {}",
                name,
                seen.path
            );
        }
    }
    assert_eq!(named, 1, "the one page asked once");
    seated.stop().await;
}

/// An annex view holds no session: since N5 its own site answers every
/// path the copy does not vouch for with the views' plain 404 and one
/// body, never a gate word and never a cookie — the same shape the
/// crate's gate gave this site before the views landed, which is why
/// this test holds across the landing (the comment at the view arm of
/// `serve.rs`).
#[tokio::test]
async fn a_view_site_that_holds_no_session_answers_the_crate_404() {
    let seated = Seated::start().await;
    let got = seated.get("green-view.example", "/board", &[]).await;
    assert_eq!(
        got.status, 404,
        "the crate's 404, not the 501: {}",
        got.body
    );
    assert_eq!(
        got.header("content-type"),
        Some("text/plain; charset=utf-8")
    );
    assert_eq!(got.body, "Not found.\n");
    seated.stop().await;
}

/// No part of an answer speaks the person's handle, in a body or in a
/// header: the crate keeps it in the session table alone, and the
/// browser holds the session's own cookie, never the handle
/// (the design's 3.2).
fn says_no_handle(got: &Got) {
    assert!(
        !got.body.contains(HANDLE),
        "the handle rides on a body: {}",
        got.body
    );
    for (name, value) in &got.headers {
        assert!(
            !value.contains(HANDLE),
            "the handle rides on a {name}: {value}"
        );
    }
}

/// Without industry's word that a factory's repository is public, a route that
/// follows its repository is no more open than one for the signed in: on every
/// site, who has no session gets the sign-in's answer, the same as for a name
/// that is no factory's. The chat's queue, in the table as public for one
/// program alone, is held here too.
#[tokio::test]
async fn without_industry_s_word_every_page_asks_for_a_sign_in() {
    let seated = Seated::start().await;
    let get = Methods::from_iter([Method::Get]);
    let mut followed = 0;
    for (site, host) in [
        (Site::Landing, "industry.example"),
        (Site::Chat, "chat.example"),
        (Site::Host, "acme-host.example"),
    ] {
        for route in core_routes(site) {
            let is = &route.registration;
            let follows = is.audience == Audience::FollowsRepository;
            let held = follows || is.audience == Audience::SignedIn;
            if is.methods != get || !(held) {
                continue;
            }
            followed += usize::from(follows);
            for factory in ["acme", "nosuch"] {
                let path = is.prefix.as_str();
                let path = path.replace("{factory}", factory).replace("{n}", "7");
                let path = path.replace("{part}", "green").replace("{view}", "main");
                let got = seated.get(host, &path, &[]).await;
                let to = got.header("location").unwrap_or_default();
                let asks = match got.status {
                    200 => got.body.contains("href=\"/auth/signin?back="),
                    303 => to.contains("/auth/pass?state="),
                    401 => got.body.contains("\"title\":\"sign in first\""),
                    _ => false,
                };
                assert!(asks, "{host}{path}: {} {}", got.status, got.body);
            }
        }
    }
    assert_eq!(followed, 22);
    seated.stop().await;
}
