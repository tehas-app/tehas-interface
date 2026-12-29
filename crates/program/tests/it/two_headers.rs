//! The two headers by which the program tells industry who asks and from which
//! window. They are the program's own word: a browser that sends them is taken for
//! its session's person and for the window that its page names, and for nobody where
//! it has no session. Each test looks at every call that industry is sent.

use tehas_interface_fake_industry::{Answer, Seen};
use tehas_interface_pages::routes::Site;

use super::by_proxy::but_for_the_new;
use super::press::presses_of;
use super::sessions::{Got, ask_with, hold_refusal};
use super::through_industry::{CHAT, HOST, LANDING, Run, handle};
use super::whose::{self, HIDDEN, addresses, answers};
use super::{frame, relay};

const PERSON: &str = "x-industry-person";
const VIEWER: &str = "x-industry-viewer";
/// The window that the header names, and the one that the page names.
const FORGED: &str = "window-of-the-header";
const OWN: &str = "w1";

type Headers<'a> = Vec<(&'a str, &'a str)>;

/// The ways a browser sends the two, with `handle` for the person's: once, in
/// other letters, and twice.
fn forms(handle: &str) -> [Headers<'_>; 3] {
    let once = vec![(PERSON, handle), (VIEWER, FORGED)];
    let other = vec![("X-Industry-Person", handle), ("X-INDUSTRY-VIEWER", FORGED)];
    let twice = [once.clone(), other.clone()].concat();
    [once, other, twice]
}

/// A request of a page, without its cookie and without the two headers.
struct Asks {
    host: &'static str,
    method: &'static str,
    path: String,
    with: Vec<(&'static str, String)>,
    body: &'static str,
}

impl Asks {
    fn get(host: &'static str, path: &str) -> Asks {
        let (path, with) = (path.to_owned(), Vec::new());
        Asks {
            host,
            method: "GET",
            path,
            with,
            body: "",
        }
    }

    fn post(host: &'static str, path: &str) -> Asks {
        let with = [
            ("origin", format!("http://{host}")),
            ("content-type", "application/json".to_owned()),
            ("x-industry-login", "person-1".to_owned()),
        ];
        Asks {
            method: "POST",
            with: with.into(),
            // Taking control has no body.
            body: if path.ends_with("/control") { "" } else { "{}" },
            ..Asks::get(host, path)
        }
    }

    fn with(mut self, more: &[(&'static str, &str)]) -> Asks {
        let more = more
            .iter()
            .map(|(name, value)| (*name, (*value).to_owned()));
        self.with.extend(more);
        self
    }
}

/// Where the browser stands: signed in on each site as person-1, or nowhere.
struct Browser {
    run: Run,
    cookies: Option<[String; 3]>,
}

impl Browser {
    /// Industry has something for each address, and more of it for person-2, whose
    /// handle is `b`.
    async fn start(is_in: bool) -> Browser {
        let run = whose::start().await;
        for (path, answer) in answers(None) {
            run.fake().record("GET", path, answer);
        }
        for (path, answer) in answers(Some(HIDDEN)) {
            run.fake().record_for(&handle('b'), "GET", path, answer);
        }
        run.fake().record_presses("acme", 7);
        for method in ["GET", "POST"] {
            let answer = Answer::of_annex(200, "application/json", "{}");
            let of = format!("{method} /v1/relay/green/");
            run.fake().record_prefix(&of, answer);
        }
        let answer = Answer::bytes(200, "application/json", "{}");
        run.fake().record_prefix("GET /v1/public/host/", answer);
        run.signs_in("person-1", &handle('a'));
        let mut cookies = None;
        if is_in {
            let landing = run.sign_in(LANDING).await;
            let chat = run.session_on(CHAT, &landing).await;
            let host = run.session_on(HOST, &landing).await;
            cookies = Some([landing, chat, host]);
        }
        Browser { run, cookies }
    }

    /// The answer to `asks` with `more`, and what industry was sent for it: each call
    /// is for the browser's own person, or for nobody, and names the page's window
    /// where it is to name one.
    async fn told(&self, asks: &Asks, more: &[(&str, &str)]) -> (Got, Vec<Seen>) {
        let before = self.run.fake().requests().len();
        let mut with: Headers = asks.with.iter().map(|(n, v)| (*n, v.as_str())).collect();
        if let Some([landing, chat, host]) = &self.cookies {
            let cookie = match asks.host {
                CHAT => chat,
                HOST => host,
                _ => landing,
            };
            with.push(("cookie", cookie));
        }
        with.extend(more);
        let to = (asks.host, asks.method, asks.path.as_str());
        let got = ask_with(self.run.port, to, &with, asks.body).await;
        let calls = self.run.fake().requests().split_off(before);
        let at = format!("{to:?} {more:?}");
        let (me, them) = (handle('a'), handle('b'));
        for call in &calls {
            let for_nobody = whose::FOR_NOBODY.contains(&&*call.path)
                || call.path.starts_with("/v1/public/")
                || self.cookies.is_none();
            let person: &[&str] = if for_nobody { &[] } else { &[&me] };
            assert_eq!(all(call, PERSON), person, "{at}: {}", call.path);
            let window: &[&str] = if names_a_window(call) { &[OWN] } else { &[] };
            assert_eq!(all(call, VIEWER), window, "{at}: {}", call.path);
            let sent = sent(call);
            assert!(
                !sent.contains(&them) && !sent.contains(FORGED),
                "{at}: {sent}"
            );
        }
        let said = format!("{got:?}");
        assert!(
            !said.contains(&them) && !said.contains(FORGED),
            "{at}: {said}"
        );
        (got, calls)
    }

    /// The answer to `asks` without the two headers, and what industry was sent. It
    /// is the same answer with them, in each of their forms. Industry is asked
    /// something then too, or nothing, and is sent as many presses.
    async fn alike(&self, asks: &Asks) -> (Got, Vec<Seen>) {
        let (plain, calls) = self.told(asks, &[]).await;
        let own = but_for_the_new(&plain);
        for form in forms(&handle('b')) {
            let at = format!("{} {}{} {form:?}", asks.method, asks.host, asks.path);
            let (got, sent) = self.told(asks, &form).await;
            assert_eq!(but_for_the_new(&got), own, "{at}");
            assert_eq!(sent.is_empty(), calls.is_empty(), "{at}");
            assert_eq!(presses(&sent), presses(&calls), "{at}");
        }
        (plain, calls)
    }
}

/// How many of `calls` are more than a read.
fn presses(calls: &[Seen]) -> usize {
    calls.iter().filter(|call| call.method != "GET").count()
}

/// Every value that `call` has under `name`.
fn all<'a>(call: &'a Seen, name: &str) -> Vec<&'a str> {
    let named = call.headers.iter().filter(|(n, _)| n == name);
    let values = named.map(|(_, value)| std::str::from_utf8(value).expect("text"));
    values.collect()
}

/// The whole of `call` as text.
fn sent(call: &Seen) -> String {
    let mut text = format!("{} {} {:?}\n", call.method, call.path, call.query);
    for (name, value) in &call.headers {
        text += &format!("{name}: {}\n", String::from_utf8_lossy(value));
    }
    text + &String::from_utf8_lossy(&call.body)
}

/// Whether `call` is one that says its window: the chat's stream and its presses.
fn names_a_window(call: &Seen) -> bool {
    let rest = call.path.strip_prefix("/v1/f/acme/").unwrap_or_default();
    rest == "events"
        || call.method == "POST" && ["say", "waits", "queue", "control"].contains(&rest)
}

/// Every address of a page, a read or a stream, by the tables, and the ones that are
/// in no table: a framed view's read, a code for an annex and what is passed on.
fn reads() -> Vec<Asks> {
    let mut all: Vec<Asks> = addresses()
        .into_iter()
        .map(|(host, path)| Asks::get(host, &path))
        .collect();
    all.push(Asks::get(LANDING, "/relay/green/x").with(&relay::own("")[1..]));
    all.push(Asks::get(LANDING, &frame::path(frame::MEMO)));
    all.push(Asks::get("acme.example", "/host/x.json"));
    all
}

/// Whether anybody may ask for it: the sign-in's own steps, the program's health
/// and what programs ask for. Without more they have no answer of a person's.
fn is_open(asks: &Asks) -> bool {
    let path = asks.path.as_str();
    let step = path.starts_with("/auth") && !path.contains('?');
    step || path == "/health" || path.contains("/messages/")
}

/// Who is signed in reads each page, each file and each stream as themselves, and
/// the chat's stream is of the window in its address.
#[tokio::test]
async fn a_person_reads_the_same_with_the_two_headers() {
    let browser = Browser::start(true).await;
    let mut asks_nothing = Vec::new();
    for asks in reads() {
        let (got, calls) = browser.alike(&asks).await;
        if is_open(&asks) {
            continue;
        }
        let at = format!("{}{}", asks.host, asks.path);
        // No file of a view is here, so its page is none, once industry was asked.
        let is_none = asks.path == "/v/green/main";
        let good = if is_none { [404, 404] } else { [200, 303] };
        assert!(good.contains(&got.status), "{at}: {got:?}");
        if calls.is_empty() {
            asks_nothing.push(at);
        }
    }
    // It leads to the chat's site and says nothing.
    assert_eq!(asks_nothing, [format!("{LANDING}/chat")]);

    // The window of the header does not stand in for the one that is not named.
    let asks = Asks::get(CHAT, "/api/acme/events?tail=1");
    let (got, _) = browser.alike(&asks).await;
    hold_refusal(&got, 400, "viewer is missing or not a viewer id");
    assert_eq!(browser.run.fake().arrived("GET", "/v1/f/acme/events"), 4);
    browser.run.stop().await;
}

/// Who is not signed in stays nobody: what is public is read for nobody, and all
/// else asks for a sign-in, with nothing asked of industry.
#[tokio::test]
async fn nobody_reads_the_same_with_the_two_headers() {
    let browser = Browser::start(false).await;
    let mut public = 0;
    for asks in reads() {
        let (got, calls) = browser.alike(&asks).await;
        if is_open(&asks) {
            continue;
        }
        if !calls.is_empty() {
            assert_eq!(got.status, 200, "{}{}: {got:?}", asks.host, asks.path);
            public += 1;
        }
    }
    // The ten of a public repository, and what is passed on.
    assert_eq!(public, 11);
    browser.run.stop().await;
}

/// Every press goes out once, for the session's person and from the window that the
/// page names, and with no session none does. One of the chat that names no window is
/// refused, though the header has one.
#[tokio::test]
async fn a_press_is_the_same_with_the_two_headers() {
    for is_in in [true, false] {
        let browser = Browser::start(is_in).await;
        let relayed = Asks::post(LANDING, "/relay/green/x");
        let relayed = relayed.with(&relay::own("")[2..]);
        let mut all = vec![relayed.with(&[("x-industry-method", "POST")])];
        for (site, host) in [
            (Site::Landing, LANDING),
            (Site::Chat, CHAT),
            (Site::Host, HOST),
        ] {
            all.extend(presses_of(site).iter().map(|path| Asks::post(host, path)));
        }
        assert_eq!(all.len(), 9);
        let mut refused = 0;
        for asks in all {
            let at = format!("{}{}", asks.host, asks.path);
            let (without, sent) = browser.alike(&asks).await;
            let (got, calls) = browser.alike(&asks.with(&[("x-viewer", OWN)])).await;
            if !is_in {
                for got in [without, got] {
                    hold_refusal(&got, 401, "sign in first");
                }
                assert_eq!((sent.len(), calls.len()), (0, 0), "{at}");
                continue;
            }
            assert_eq!(got.status, 200, "{at}: {got:?}");
            assert_eq!(presses(&calls), 1, "{at}: {calls:?}");
            if calls.iter().any(names_a_window) {
                hold_refusal(&without, 400, "X-Viewer is missing");
                assert_eq!(sent.len(), 0, "{at}: {sent:?}");
                refused += 1;
            } else {
                assert_eq!((without.status, presses(&sent)), (200, 1), "{at}");
            }
        }
        assert_eq!(refused, if is_in { 4 } else { 0 });
        browser.run.stop().await;
    }
}

/// A sign-out ends the sign-in of the session, and not the one of the header.
#[tokio::test]
async fn a_sign_out_is_the_same_with_the_two_headers() {
    let run = Run::start().await;
    run.signs_in("person-2", &handle('b'));
    let theirs = run.sign_in(LANDING).await;
    run.signs_in("person-1", &handle('a'));
    for form in forms(&handle('b')) {
        let mine = run.sign_in(LANDING).await;
        let mut with = vec![
            ("cookie", mine.as_str()),
            ("origin", "http://industry.example"),
        ];
        with.extend(form);
        let got = ask_with(run.port, (LANDING, "POST", "/auth/signout"), &with, "").await;
        assert_eq!(got.status, 303, "{}", got.body);
        assert!(!run.is_in(LANDING, &mine).await);
        assert!(run.is_in(LANDING, &theirs).await);
    }
    run.hears_of(&[handle('a'), handle('a'), handle('a')]).await;
    run.stop().await;
}
