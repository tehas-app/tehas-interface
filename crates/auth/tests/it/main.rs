//! The sign-in's integration tests, one binary: each file here is a module.
//! What industry supplies is faked here: the provider, who reads what, the
//! clock, and the server that picks the site and asks the gate first, as
//! industry's door does.

mod another_website;
mod auth;
mod door;
mod endings;
mod frame;
mod host_site;
mod kept;
mod limits;
mod places;
mod secrets;
mod sign_in;
mod snapshots;
mod under_way;

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::{HeaderMap, Request, Response, StatusCode};
use axum::routing::{MethodRouter, any};
use http_body_util::BodyExt;
use interface_pages::pages::{MenuEntry, Shell, asset, ticket_asset};
use serde_json::Value;
use tehas_interface_auth::Told;
use tehas_interface_auth::places::Who;
use tehas_interface_auth::{
    Auth, Exchange, Framed, Given, Person, Readers, Reads, Secret, SignIn, Site, Sites, callback,
    cookie_names, form,
};
use tower_service::Service;

const FACTORY: &str = "acme-web";
const OBEYA: &str = "http://obeya.tehas";
/// The origin of another annex.
const MEMO: &str = "https://memo.example.org:8443";
/// A SHA-256 as an annex's page sends one.
const CHALLENGE: &str = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
const NOW: i64 = 1_800_000_000;
/// What the pages' foot says: industry's version where it was copied from, as
/// the route snapshots hold a page's length.
const VERSION: &str = "2.1.0-rc.1";
/// The handle the fake provider gives everyone.
const HANDLE: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

/// A provider that signs in whoever brings the code `good`, as `jules` unless
/// told otherwise. It notes each code it was asked, with its site.
#[derive(Clone, Default)]
struct Provider {
    /// What `link` refuses with.
    closed: Option<&'static str>,
    login: Option<&'static str>,
    asked: Arc<Mutex<Vec<(String, String)>>>,
    /// The handles it was told are used no more.
    told: Arc<Mutex<Vec<String>>>,
    /// What such a word waits for, if it is to wait.
    told_held: Option<Arc<tokio::sync::Semaphore>>,
    /// The first letters of the handles at which it breaks when told.
    breaks_at: Option<&'static str>,
    /// How many still waited at the stop.
    left: Arc<std::sync::atomic::AtomicUsize>,
    /// How many handles it was not told of.
    not_told: Arc<std::sync::atomic::AtomicUsize>,
    /// Whether it says then that the login is signed out.
    gone: bool,
    /// What a start waits for, if it is to wait.
    link_held: Option<Arc<tokio::sync::Semaphore>>,
    /// What a trade waits for, if it is to wait.
    held: Option<Arc<tokio::sync::Semaphore>>,
    /// The end of the sign-in it answers.
    ends_at: Option<i64>,
    /// The origins of the annexes it gives codes for.
    annexes: Vec<&'static str>,
    /// Each code it was asked for: the handle, the origin and the challenge.
    frames: Arc<Mutex<Vec<[String; 3]>>>,
}

/// What the provider says of an origin that is no annex's, as recorded.
const STRANGER: &str = "the origin is not Obeya's";

const REFUSED: &str = "the provider refused the sign-in";

impl Exchange for Provider {
    async fn link(&self, site: &str, state: &Secret) -> Result<String, String> {
        tokio::task::yield_now().await;
        if let Some(held) = &self.link_held {
            held.acquire().await.unwrap().forget();
        }
        let state = state.expose();
        match self.closed {
            Some(why) => Err(why.to_owned()),
            None => Ok(format!(
                "https://provider.example/sign-in?back={}&state={state}&more=1",
                form(&callback(site))
            )),
        }
    }

    async fn person(&self, site: &str, code: &Secret) -> Result<Person, String> {
        tokio::task::yield_now().await;
        let asked = (site.to_owned(), code.expose().to_owned());
        self.asked.lock().unwrap().push(asked);
        if let Some(held) = &self.held {
            held.acquire().await.unwrap().forget();
        }
        if code.expose() == "good" {
            let login = self.login.unwrap_or("jules");
            Ok(Person::new(login.into(), Secret::new(HANDLE), self.ends_at))
        } else {
            Err(REFUSED.to_owned())
        }
    }

    async fn sign_out(&self, person: &Person) -> Told {
        let handle = person.handle().expose().to_owned();
        let breaks = self.breaks_at.is_some_and(|at| handle.starts_with(at));
        self.told.lock().unwrap().push(handle);
        assert!(!breaks, "made up");
        if let Some(held) = &self.told_held {
            held.acquire().await.unwrap().forget();
        }
        if self.gone {
            Told::SignedOut
        } else {
            Told::Done
        }
    }

    fn not_told(&self) {
        self.not_told.fetch_add(1, Ordering::SeqCst);
    }

    fn left_at_stop(&self, left: usize) {
        self.left.store(left, Ordering::SeqCst);
    }

    async fn frame(&self, person: &Person, origin: &str, challenge: &str) -> Framed {
        let handle = person.handle().expose();
        let asked = [handle, origin, challenge].map(str::to_owned);
        let count = {
            let mut frames = self.frames.lock().unwrap();
            frames.push(asked);
            frames.len()
        };
        if let Some(held) = &self.held {
            held.acquire().await.unwrap().forget();
        }
        if self.gone {
            Framed::SignedOut
        } else if self.annexes.contains(&origin) {
            Framed::Code(Secret::new(format!("{count:064x}")))
        } else {
            Framed::Refused {
                status: StatusCode::BAD_REQUEST,
                why: STRANGER.to_owned(),
            }
        }
    }
}

/// `jules` reads the factory, unless told otherwise.
#[derive(Clone)]
struct Read(Arc<Mutex<Reads>>);

impl Readers for Read {
    async fn reads(&self, person: &Person, factory: &str) -> Reads {
        if person.login == "jules" && factory == FACTORY {
            *self.0.lock().unwrap()
        } else {
            Reads::No
        }
    }
}

/// The landing site's bar for nobody signed in, as industry makes it.
fn bar(path: &str) -> Shell {
    let menu = [
        ("Industry", "/"),
        ("Sign in", "/signin"),
        ("Chat", "/chat"),
        ("Room", "/room"),
    ];
    let entries = menu.map(|(label, href)| MenuEntry {
        label: label.to_owned(),
        href: href.to_owned(),
        current: path == href,
        annex: None,
        view: None,
    });
    Shell::bar(None, entries.into())
}

/// The sites under test, under one suffix.
struct Rig {
    scheme: &'static str,
    suffix: &'static str,
    sign_in: Arc<SignIn<Provider>>,
    provider: Provider,
    clock: Arc<AtomicI64>,
    /// The steps at which the crate said it refused a sign-in.
    log: Arc<Mutex<Vec<&'static str>>>,
}

struct Got {
    status: u16,
    headers: HeaderMap,
    body: String,
}

impl Got {
    fn location(&self) -> &str {
        let to = self.headers.get("location");
        to.map_or("", |l| l.to_str().unwrap())
    }

    /// The path and query of where it leads.
    fn path(&self) -> String {
        let rest = self.location().split_once("://").expect("an address").1;
        rest[rest.find('/').unwrap()..].to_owned()
    }

    /// Each `Set-Cookie`, whole.
    fn set(&self) -> Vec<String> {
        let all = self.headers.get_all("set-cookie").iter();
        all.map(|c| c.to_str().unwrap().to_owned()).collect()
    }

    /// The cookie `name` it sets, as a browser sends it back.
    fn cookie(&self, name: &str) -> String {
        let set = self.set();
        let pairs = set.iter().map(|c| c.split(';').next().unwrap());
        let mut ours = pairs.filter(|c| c.starts_with(&format!("{name}=")) && !c.ends_with('='));
        ours.next()
            .unwrap_or_else(|| panic!("no {name} in {set:?}"))
            .to_owned()
    }
}

impl Rig {
    fn new(scheme: &'static str, suffix: &'static str) -> Rig {
        let provider = Provider {
            annexes: vec![OBEYA, MEMO],
            ..Provider::default()
        };
        Rig::with(scheme, suffix, provider)
    }

    fn with(scheme: &'static str, suffix: &'static str, provider: Provider) -> Rig {
        interface_pages::pages::set_version(VERSION);
        // Industry hands the adapter in beside the version; its sign-in is
        // GitHub's.
        interface_pages::pages::set_adapter("GitHub", "github.com");
        let auth = Auth::new(Sites {
            origin: format!("{scheme}://industry.{suffix}"),
        });
        let auth = auth
            .with_factories([FACTORY.to_owned()])
            .with_host_sites(true);
        let clock = Arc::new(AtomicI64::new(NOW));
        let told = Arc::clone(&clock);
        let log = Arc::new(Mutex::new(Vec::new()));
        let written = Arc::clone(&log);
        let sign_in = SignIn::new(
            Given {
                auth: Arc::new(auth),
                exchange: provider.clone(),
                bar: Box::new(bar),
                clock: Arc::new(move || told.load(Ordering::SeqCst)),
                log: Box::new(move |step| written.lock().unwrap().push(step)),
            },
            tehas_interface_auth::places::Size::WHOLE,
        );
        Rig {
            scheme,
            suffix,
            sign_in,
            provider,
            clock,
            log,
        }
    }

    fn now(&self) -> i64 {
        self.clock.load(Ordering::SeqCst)
    }

    fn pass_time(&self, seconds: i64) {
        self.clock.fetch_add(seconds, Ordering::SeqCst);
    }

    /// A landing session of `login`, as its cookie.
    fn landing(&self, login: &str) -> String {
        self.landing_as(login, HANDLE)
    }

    /// [`Rig::landing`], under a handle of its own.
    fn landing_as(&self, login: &str, handle: &str) -> String {
        let person = Person::new(login.to_owned(), Secret::new(handle), None);
        let id = self.sign_in.auth().session_for(person, self.now());
        let name = cookie_names(&self.origin("industry")).0;
        format!("{name}={}", id.unwrap())
    }

    /// The handles industry was told of, once what goes on beside the
    /// requests is done.
    async fn told(&self) -> Vec<String> {
        for _ in 0..40 {
            tokio::task::yield_now().await;
        }
        self.provider.told.lock().unwrap().clone()
    }

    fn host(&self, first: &str) -> String {
        format!("{first}.{}", self.suffix)
    }

    fn origin(&self, first: &str) -> String {
        format!("{}://{first}.{}", self.scheme, self.suffix)
    }

    fn site_of(&self, host: &str) -> Option<Site> {
        let first = host.strip_suffix(self.suffix)?.strip_suffix('.')?;
        match first {
            "chat" => Some(Site::Chat),
            "industry" => Some(Site::Industry),
            FACTORY => Some(Site::Factory(FACTORY.to_owned())),
            "obeya-view" => Some(Site::AnnexView("obeya".to_owned())),
            other => {
                let factory = self.sign_in.auth().host_factory(other)?;
                Some(Site::Host(factory.to_owned()))
            }
        }
    }

    /// The server in front of the sign-in. Past the gate a page says whose
    /// it is, a write asks for its origin, and the sign-in's own paths have
    /// nothing left.
    async fn answer(&self, req: Request<Body>) -> Response<Body> {
        let plain = |status: StatusCode, text: String| {
            let mut r = Response::new(Body::from(text));
            *r.status_mut() = status;
            r
        };
        let host = req.headers()["host"].to_str().unwrap();
        let Some(site) = self.site_of(host) else {
            return plain(StatusCode::NOT_FOUND, "no site".to_owned());
        };
        let path = req.uri().path().to_owned();
        let open = match &site {
            Site::Host(_) => ticket_asset(&path).is_some(),
            _ => asset(&path).is_some(),
        };
        if open {
            return plain(StatusCode::OK, String::new());
        }
        if path == "/auth" || path.starts_with("/auth/") {
            let mut router = self.sign_in.router(site, past());
            let Ok(r) = router.call(req).await;
            return r;
        }
        if let Some(r) = self.sign_in.gate(&site, &path, req.headers()) {
            return r;
        }
        if req.method() != "GET"
            && let Err(r) = self.sign_in.check_origin(&site, req.headers())
        {
            return *r;
        }
        let person = self.sign_in.person(&site, req.headers()).unwrap();
        plain(StatusCode::OK, person.login)
    }

    async fn on(&self, host: &str, method: &str, path: &str, with: &[(&str, &str)]) -> Got {
        self.of(Who::Unnamed, host, method, path, with).await
    }

    /// [`Rig::on`] of a visitor whose address the caller of the router names.
    async fn of(
        &self,
        who: Who,
        host: &str,
        method: &str,
        path: &str,
        with: &[(&str, &str)],
    ) -> Got {
        let mut req = Request::builder().method(method).uri(path);
        req = req.header("host", self.host(host)).extension(who);
        for (name, value) in with {
            req = req.header(*name, *value);
        }
        read(self.answer(req.body(Body::empty()).unwrap()).await).await
    }

    /// `GET path` as a browser with these cookies sends it.
    async fn get(&self, host: &str, path: &str, cookie: Option<&str>) -> Got {
        let cookie = cookie.map(|c| ("cookie", c));
        self.on(host, "GET", path, cookie.as_slice()).await
    }

    /// The button on `host`: the state the provider is sent, and the nonce
    /// cookie as the browser sends it back.
    async fn start_sign_in(&self, host: &str) -> (String, String) {
        let got = self.get(host, "/auth/signin?back=%2F", None).await;
        assert_eq!(got.status, 303, "{}", got.body);
        let back = format!("back={}", form(&callback(&self.origin(host))));
        assert!(got.location().contains(&back), "{}", got.location());
        (
            state_in(got.location()),
            got.cookie(cookie_names(&self.origin(host)).1),
        )
    }

    /// A whole sign-in on `host` with `code`: its answer.
    async fn sign_in_on(&self, host: &str, code: &str) -> Got {
        let (state, nonce) = self.start_sign_in(host).await;
        let path = format!("/auth/callback?code={code}&state={state}");
        self.get(host, &path, Some(&nonce)).await
    }
}

async fn read(r: Response<Body>) -> Got {
    let (parts, body) = r.into_parts();
    let body = body.collect().await.unwrap().to_bytes();
    Got {
        status: parts.status.as_u16(),
        headers: parts.headers,
        body: String::from_utf8(body.to_vec()).unwrap(),
    }
}

/// What is past the sign-in under `/auth`: industry's plain 404.
fn past() -> MethodRouter {
    async fn nothing() -> impl axum::response::IntoResponse {
        let headers = [
            ("content-type", "text/plain; charset=utf-8"),
            ("cache-control", "no-cache"),
            ("x-content-type-options", "nosniff"),
        ];
        (StatusCode::NOT_FOUND, headers, "Not found.\n")
    }
    any(nothing)
}

/// The state in an address.
fn state_in(url: &str) -> String {
    let rest = url.split("state=").nth(1).expect("a state");
    rest.split('&').next().unwrap().to_owned()
}

fn frame_path(origin: &str, challenge: &str) -> String {
    format!("/auth/frame?origin={}&challenge={challenge}", form(origin))
}

/// The sentence of a refusal, in the one error shape.
fn title(got: &Got) -> String {
    assert_eq!(got.headers["content-type"], "application/problem+json");
    let v: Value = serde_json::from_str(&got.body).expect("a problem");
    assert_eq!(v["status"], got.status);
    v["title"].as_str().unwrap().to_owned()
}
