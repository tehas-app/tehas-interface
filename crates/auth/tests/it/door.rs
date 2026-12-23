//! The sessions under the server crate's router: one session for the core's
//! routes and for an annex's door, and the sign-in's own routes beside them.

use std::convert::Infallible;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Body;
use axum::extract::Request;
use axum::http::{HeaderMap, HeaderValue};
use axum::response::Response;
use axum::routing::{any, any_service};
use hyper_util::client::legacy::connect::HttpConnector;
use tehas_interface_auth::{
    COOKIE, IDLE, OtherOrigin, Reads, Session, Site, SiteSessions, auth_routes,
};
use tehas_interface_routes::{
    Audience, DoorDocument, Kind, Methods, Part, Prefix, Registration, build,
};
use tehas_interface_server::{
    self as server, DoorKey, Handlers, Limits, Plant, Plants, Refusal, Sessions,
};
use tokio::net::TcpListener;
use tower_service::Service;

use crate::{FACTORY, Provider, Read, Rig, past, read};

const SITE: Site = Site::Industry;

fn part(name: &str) -> Part {
    Part::parse(name).unwrap()
}

fn headers(cookie: &str) -> HeaderMap {
    let mut h = HeaderMap::new();
    h.insert("cookie", HeaderValue::from_str(cookie).unwrap());
    h
}

/// A plant that counts who connects and hangs up, so a request that passes
/// every check answers [`Refusal::Broke`].
struct Closed(Plant);

impl Closed {
    async fn listen() -> (Closed, Arc<AtomicUsize>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let reached = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&reached);
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                count.fetch_add(1, Ordering::SeqCst);
                drop(stream);
            }
        });
        let key = DoorKey::derive(&[b'k'; 32]).unwrap();
        (Closed(Plant::new(&url, key).unwrap()), reached)
    }
}

impl Plants for Closed {
    fn plant(&self, _: &Part) -> Option<Plant> {
        Some(self.0.clone())
    }
}

struct Bench {
    reads: Arc<Mutex<Reads>>,
    router: Router,
    /// How many connections the plant got.
    reached: Arc<AtomicUsize>,
}

pub(crate) fn sessions(rig: &Rig, reads: &Arc<Mutex<Reads>>) -> SiteSessions<Provider, Read> {
    let readers = Read(Arc::clone(reads));
    let given = given(rig.origin("industry"));
    SiteSessions::new(Arc::clone(&rig.sign_in), SITE, readers, &given).unwrap()
}

/// What the server crate's site of `origin` is handed.
pub(crate) fn given(origin: String) -> server::Given {
    server::Given {
        origin,
        apis: HeaderValue::from_static("door=1.0"),
        headers: HeaderMap::new(),
        clock: Arc::new(|| crate::NOW),
        limits: Limits::default(),
    }
}

/// The landing site on the server crate: `/auth`, a page for who is signed
/// in, and Obeya's door.
async fn bench() -> Bench {
    let rig = Rig::new("http", "tehas");
    let reads = Arc::new(Mutex::new(Reads::Yes));
    let core = part("core");
    let page = Registration {
        prefix: Prefix::parse("/page").unwrap(),
        part: core.clone(),
        kind: Kind::Core,
        methods: Methods::Any,
        audience: Audience::SignedIn,
        stream: false,
    };
    let door = br#"{"door": 1, "part": "obeya", "routes": [
        {"prefix": "/me", "methods": ["GET"], "for": "signed-in", "stream": false},
        {"prefix": "/f/{factory}/", "methods": ["GET"], "for": "repository-readers", "stream": false},
        {"prefix": "/admin", "methods": ["GET"], "for": "admins", "stream": false}]}"#;
    let door = DoorDocument::read(&part("obeya"), door).unwrap();

    let auth = any_service(rig.sign_in.router(SITE, past()));
    let gate = Arc::clone(&rig.sign_in);
    let refused = any(move |req: Request| {
        let gate = Arc::clone(&gate);
        async move {
            let answer = gate.gate(&SITE, req.uri().path(), req.headers());
            answer.unwrap_or_else(|| Response::new(Body::empty()))
        }
    });
    let handlers = auth_routes(&core)
        .into_iter()
        .fold(Handlers::new(), |h, route| h.bind(route, auth.clone()))
        .bind(page.clone(), any(async || "the page"))
        .refused(refused);
    let mut routes = auth_routes(&core);
    routes.push(page);
    routes.extend(door.registrations());

    let (plant, reached) = Closed::listen().await;
    let site = server::Site::new(
        sessions(&rig, &reads),
        plant,
        HttpConnector::new(),
        given(rig.origin("industry")),
        handlers,
    );
    let site = Arc::new(site.unwrap());
    site.serve(build(routes).unwrap()).unwrap();
    Bench {
        router: site.router(),
        reads,
        reached,
    }
}

impl Bench {
    async fn get(&self, path: &str, cookie: Option<&str>) -> Response {
        let mut req = Request::builder().uri(path);
        if let Some(c) = cookie {
            req = req.header("cookie", c);
        }
        let req = req.body(Body::empty()).unwrap();
        let got: Result<Response, Infallible> = self.router.clone().call(req).await;
        let Ok(got) = got;
        got
    }

    async fn refusal(&self, path: &str, cookie: Option<&str>) -> Option<Refusal> {
        self.get(path, cookie).await.extensions().get().copied()
    }
}

#[tokio::test]
async fn one_session_opens_the_core_s_routes_and_the_door() {
    let b = bench().await;
    // Nobody yet: a page is the sign-in's, a door's route is a 401.
    let got = read(b.get("/page", None).await).await;
    assert!(got.body.contains("href=\"/auth/signin?back=%2Fpage\""));
    let me = b.refusal("/annex/obeya/me", None).await;
    assert_eq!(me, Some(Refusal::SignIn));

    // The sign-in through the same router.
    let got = read(b.get("/auth/signin?back=%2Fpage", None).await).await;
    let nonce = got.cookie(tehas_interface_auth::NONCE);
    let state = crate::state_in(got.location());
    let path = format!("/auth/callback?code=good&state={state}");
    let got = read(b.get(&path, Some(&nonce)).await).await;
    assert_eq!(got.location(), "http://industry.tehas/page");
    let cookie = got.cookie(COOKIE);

    let signed = Some(cookie.as_str());
    assert_eq!(read(b.get("/page", signed).await).await.body, "the page");
    let mine = format!("/annex/obeya/f/{FACTORY}/x");
    for (path, refusal) in [
        ("/annex/obeya/me", Refusal::Broke),
        (mine.as_str(), Refusal::Broke),
        ("/annex/obeya/f/other/x", Refusal::NotReader),
        ("/annex/obeya/admin", Refusal::NotAdmin),
    ] {
        assert_eq!(b.refusal(path, signed).await, Some(refusal), "{path}");
    }
    let reached = b.reached.load(Ordering::SeqCst);
    assert!(reached > 0, "the plant was asked what was let through");
    *b.reads.lock().unwrap() = Reads::Unsure;
    assert_eq!(b.refusal(&mine, signed).await, Some(Refusal::Unsure));

    // The provider takes the person's credential no longer: they are
    // refused, the plant is not asked, and they are signed out of both.
    *b.reads.lock().unwrap() = Reads::SignedOut;
    assert_eq!(b.refusal(&mine, signed).await, Some(Refusal::Unsure));
    assert_eq!(b.reached.load(Ordering::SeqCst), reached);
    let me = b.refusal("/annex/obeya/me", signed).await;
    assert_eq!(me, Some(Refusal::SignIn));
}

/// An open stream asks whether its session is live, and that keeps nobody
/// signed in.
#[tokio::test]
async fn to_ask_whether_a_session_is_live_is_no_use_of_it() {
    let rig = Rig::new("http", "tehas");
    let s = sessions(&rig, &Arc::new(Mutex::new(Reads::Yes)));
    let cookie = headers(&rig.landing("jules"));
    let session: Session = s.signed_in(&cookie).await.unwrap().expect("a session");
    assert_eq!(s.login(&session), "jules");
    rig.pass_time(IDLE);
    assert!(s.live(&session));
    rig.pass_time(1);
    assert!(!s.live(&session), "the question before did not refresh it");
    assert!(s.signed_in(&cookie).await.unwrap().is_none());

    // A request does, for the same session.
    let cookie = headers(&rig.landing("jules"));
    let session = s.signed_in(&cookie).await.unwrap().expect("a session");
    rig.pass_time(IDLE);
    assert!(s.signed_in(&cookie).await.unwrap().is_some());
    rig.pass_time(IDLE);
    assert!(s.live(&session));
    rig.sign_in.end_login("jules", rig.sign_in.asked());
    assert!(!s.live(&session), "a session that was ended");
}

#[tokio::test]
async fn a_session_is_of_its_site_and_is_never_printed() {
    let rig = Rig::new("https", "example.org");
    let read = || Read(Arc::new(Mutex::new(Reads::Yes)));
    let on = |site, first| {
        let given = given(rig.origin(first));
        SiteSessions::new(Arc::clone(&rig.sign_in), site, read(), &given)
    };
    let cookie = rig.landing("jules");
    let sent = headers(&cookie);
    let session = on(SITE, "industry")
        .unwrap()
        .signed_in(&sent)
        .await
        .unwrap()
        .unwrap();
    let shown = format!("{session:?}");
    let id = cookie.split_once('=').unwrap().1;
    assert!(!shown.contains(id) && !shown.contains(crate::HANDLE));
    assert!(shown.contains("jules"), "{shown}");
    // A cookie without the prefix, as another name could set it, is no
    // session on any site.
    let plain = headers(&format!("{COOKIE}={id}"));
    for (site, first) in [
        (SITE, "industry"),
        (Site::Chat, "chat"),
        (Site::Host(FACTORY.to_owned()), "acme-web-host"),
    ] {
        let on = on(site, first).unwrap();
        assert!(on.signed_in(&plain).await.unwrap().is_none(), "{first}");
    }
    // The sessions are of the origin the server crate's site has, and of a
    // site that holds any.
    for (site, first) in [
        (SITE, "chat"),
        (Site::Chat, "industry"),
        (Site::Host(FACTORY.to_owned()), FACTORY),
        (Site::Factory(FACTORY.to_owned()), FACTORY),
        (Site::Host("other".to_owned()), "other-host"),
    ] {
        assert_eq!(on(site.clone(), first).err(), Some(OtherOrigin), "{site:?}");
    }
}
