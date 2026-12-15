//! The server's integration tests, one binary: each file here is a module.
//! The plant is a fake one on a socket of its own, which writes the bytes a
//! test says, so it can also break HTTP's rules.

mod answers;
mod files;
mod gzip;
mod headers;
mod modules;
mod refusals;
mod signature;
mod socket;
mod streams;
mod table;

use std::collections::BTreeMap;
use std::convert::Infallible;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::Body;
use axum::http::{HeaderMap, HeaderValue, Request, StatusCode};
use axum::response::Response;
use http_body_util::BodyExt;
use hyper_util::client::legacy::connect::HttpConnector;
use serde_json::Value;
use tehas_interface_routes::{DoorDocument, Part, Registration, build};
use tehas_interface_server::{
    DoorKey, Given, Handlers, Limits, Plant, Plants, Refusal, Sessions, Site, Unsure,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tower_service::Service;

const ORIGIN: &str = "https://industry.example";
const NOW: i64 = 1_800_000_000;
const ANNEX_KEY: &str = "annex-key-0123456789abcdef-0123456789";

/// One request as it reached the plant.
#[derive(Clone, Debug)]
struct Seen {
    method: String,
    target: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Seen {
    fn header(&self, name: &str) -> Option<&str> {
        let found = self.headers.iter().find(|(n, _)| n == name);
        found.map(|(_, v)| v.as_str())
    }
}

type Told = Pin<Box<dyn Future<Output = ()> + Send>>;
type Script = Arc<dyn Fn(Seen, TcpStream) -> Told + Send + Sync>;

/// A plant that does with each request what its script says.
struct FakePlant {
    url: String,
    seen: Arc<Mutex<Vec<Seen>>>,
}

impl FakePlant {
    async fn does<F>(script: impl Fn(Seen, TcpStream) -> F + Send + Sync + 'static) -> FakePlant
    where
        F: Future<Output = ()> + Send + 'static,
    {
        let script: Script = Arc::new(move |seen, stream| Box::pin(script(seen, stream)));
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let url = format!("http://{}", listener.local_addr().expect("its address"));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&seen);
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let (script, kept) = (Arc::clone(&script), Arc::clone(&kept));
                tokio::spawn(async move {
                    let Some(request) = read(&mut stream).await else {
                        return;
                    };
                    kept.lock().expect("the list").push(request.clone());
                    script(request, stream).await;
                });
            }
        });
        FakePlant { url, seen }
    }

    /// A plant that answers every request with these bytes and hangs up.
    async fn says(answer: impl Into<Vec<u8>>) -> FakePlant {
        let answer = Arc::new(answer.into());
        FakePlant::does(move |_, mut stream| {
            let answer = Arc::clone(&answer);
            async move {
                // The door may have hung up first, on a head it refuses.
                let _ = stream.write_all(&answer).await;
                let _ = stream.shutdown().await;
            }
        })
        .await
    }

    fn seen(&self) -> Vec<Seen> {
        self.seen.lock().expect("the list").clone()
    }

    /// A plant that takes every request and never answers.
    async fn silent() -> FakePlant {
        FakePlant::does(|_, stream| async move {
            let _open = stream;
            tokio::time::sleep(Duration::from_secs(600)).await;
        })
        .await
    }

    /// The only request the plant got.
    fn only(&self) -> Seen {
        let seen = self.seen();
        assert_eq!(seen.len(), 1, "{seen:?}");
        seen[0].clone()
    }
}

async fn read(stream: &mut TcpStream) -> Option<Seen> {
    let mut bytes = Vec::new();
    while !bytes.ends_with(b"\r\n\r\n") {
        bytes.push(stream.read_u8().await.ok()?);
    }
    let text = String::from_utf8(bytes).expect("a plain head");
    let mut lines = text.lines();
    let mut first = lines.next()?.split(' ');
    let (method, target) = (first.next()?.to_owned(), first.next()?.to_owned());
    let headers: Vec<(String, String)> = lines
        .filter_map(|l| l.split_once(": "))
        .map(|(n, v)| (n.to_ascii_lowercase(), v.to_owned()))
        .collect();
    let length = headers.iter().find(|(n, _)| n == "content-length");
    let length = length.map_or(0, |(_, v)| v.parse().expect("a length"));
    let mut body = vec![0; length];
    stream.read_exact(&mut body).await.ok()?;
    Some(Seen {
        method,
        target,
        headers,
        body,
    })
}

/// A JSON answer, whole.
fn json(status: &str, more: &str, body: &str) -> String {
    let length = body.len();
    format!(
        "HTTP/1.1 {status}\r\ncontent-type: application/json\r\n{more}\
         content-length: {length}\r\n\r\n{body}"
    )
}

/// Who is signed in: the cookie `session=<login>` is a live session of that
/// login. `alice` reads the factory `f1`, and `root` is the admin.
#[derive(Clone, Default)]
struct People {
    /// The session ended.
    gone: Arc<AtomicBool>,
    /// The person may read nothing any more.
    barred: Arc<AtomicBool>,
    /// Nobody can tell.
    unsure: Arc<AtomicBool>,
}

impl Sessions for People {
    type Session = String;

    async fn signed_in(&self, headers: &HeaderMap) -> Result<Option<String>, Unsure> {
        let cookie = headers.get("cookie").and_then(|c| c.to_str().ok());
        let login = cookie.and_then(|c| c.strip_prefix("session="));
        Ok(login
            .filter(|_| self.live(&String::new()))
            .map(str::to_owned))
    }

    fn login<'a>(&self, session: &'a String) -> &'a str {
        session
    }

    fn live(&self, _: &String) -> bool {
        !self.gone.load(Ordering::SeqCst)
    }

    async fn reads(&self, session: &String, factory: &str) -> Result<bool, Unsure> {
        if self.unsure.load(Ordering::SeqCst) {
            return Err(Unsure);
        }
        let barred = self.barred.load(Ordering::SeqCst);
        Ok(!barred && session == "alice" && factory == "f1")
    }

    async fn admin(&self, session: &String) -> Result<bool, Unsure> {
        Ok(session == "root")
    }
}

#[derive(Clone, Default)]
struct Registered(Arc<Mutex<BTreeMap<Part, Plant>>>);

impl Plants for Registered {
    fn plant(&self, part: &Part) -> Option<Plant> {
        self.0.lock().expect("the plants").get(part).cloned()
    }
}

type FakeSite = Site<People, Registered, HttpConnector>;

/// A site under test, and the hands on what industry supplies.
struct Bench {
    site: Arc<FakeSite>,
    people: People,
    plants: Registered,
}

fn part(name: &str) -> Part {
    Part::parse(name).expect("a part's name")
}

/// The routes every fake annex opens.
fn door_of(name: &str) -> Vec<Registration> {
    let document = format!(
        r#"{{"door": 1, "part": "{name}", "routes": [
            {{"prefix": "/f/{{factory}}/", "methods": ["GET", "POST"],
              "for": "repository-readers", "stream": false}},
            {{"prefix": "/live/{{factory}}/", "methods": ["GET", "HEAD"],
              "for": "repository-readers", "stream": true}},
            {{"prefix": "/me", "methods": ["GET", "HEAD", "DELETE", "PUT", "PATCH"],
              "for": "signed-in", "stream": false}},
            {{"prefix": "/admin/", "methods": ["GET"],
              "for": "admins", "stream": false}}]}}"#
    );
    let document = DoorDocument::read(&part(name), document.as_bytes());
    document.expect("a door document").registrations()
}

/// Small sizes, and times no test waits for.
fn limits() -> Limits {
    Limits {
        request: 1000,
        request_wait: Duration::from_secs(30),
        answer_wait: Duration::from_secs(30),
        head: 8 << 10,
        answer: 2000,
        event: 100,
        idle: Duration::from_secs(60),
        check: Duration::from_secs(60),
        spare: Duration::from_secs(60),
    }
}

/// [`limits`] with the waits short, for a test that waits for them.
fn hasty() -> Limits {
    Limits {
        request_wait: Duration::from_millis(500),
        answer_wait: Duration::from_millis(500),
        ..limits()
    }
}

fn given(limits: Limits) -> Given {
    let mut headers = HeaderMap::new();
    let policy = HeaderValue::from_static("no-referrer");
    headers.insert("referrer-policy", policy);
    // Two that the door writes itself, over these too.
    let (html, public) = ("text/html", "public, max-age=900");
    headers.insert("content-type", HeaderValue::from_static(html));
    headers.insert("cache-control", HeaderValue::from_static(public));
    Given {
        origin: ORIGIN.to_owned(),
        apis: HeaderValue::from_static("annex=1.0,door=1.0"),
        headers,
        clock: Arc::new(|| NOW),
        limits,
    }
}

fn plant_at(url: &str) -> Plant {
    let key = DoorKey::derive(ANNEX_KEY.as_bytes()).expect("a long key");
    Plant::new(url, key).expect("an origin")
}

/// The site with the door of `obeya` at `plant`.
fn bench_with(plant: &FakePlant, limits: Limits) -> Bench {
    let people = People::default();
    let plants = Registered::default();
    let site = Site::new(
        people.clone(),
        plants.clone(),
        HttpConnector::new(),
        given(limits),
        Handlers::new(),
    );
    let bench = Bench {
        site: Arc::new(site.expect("the site's origin")),
        people,
        plants,
    };
    bench.register("obeya", &plant.url);
    let table = build(door_of("obeya")).expect("a table");
    bench.site.serve(table).expect("a good table");
    bench
}

fn bench(plant: &FakePlant) -> Bench {
    bench_with(plant, limits())
}

impl Bench {
    fn register(&self, name: &str, url: &str) {
        self.put(name, plant_at(url));
    }

    fn put(&self, name: &str, plant: Plant) {
        let mut plants = self.plants.0.lock().expect("the plants");
        plants.insert(part(name), plant);
    }

    async fn ask(&self, request: Request<Body>) -> Response {
        let answer: Result<Response, Infallible> = self.site.router().call(request).await;
        let Ok(answer) = answer;
        answer
    }

    /// `GET path` as alice.
    async fn get(&self, path: &str) -> Response {
        self.ask(asks("GET", path, "alice", "")).await
    }
}

/// A request of `login`'s browser from the site's own page.
fn asks(method: &str, path: &str, login: &str, body: &'static str) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(path)
        .header("cookie", format!("session={login}"))
        .header("origin", ORIGIN)
        .body(Body::from(body))
        .expect("a request")
}

async fn text(answer: Response) -> String {
    let body = answer.into_body().collect().await.expect("a whole body");
    String::from_utf8(body.to_bytes().to_vec()).expect("text")
}

/// The answer is the door's own: `refusal`'s problem, in the one shape.
async fn refused(answer: Response, refusal: Refusal, status: u16, kind: &str) {
    assert_eq!(answer.status(), StatusCode::from_u16(status).expect("one"));
    assert_eq!(answer.extensions().get::<Refusal>(), Some(&refusal));
    let header = |name: &str| answer.headers().get(name).map(HeaderValue::as_bytes);
    let problem = "application/problem+json".as_bytes();
    assert_eq!(header("content-type"), Some(problem));
    assert_eq!(header("cache-control"), Some(&b"no-store"[..]));
    assert_eq!(header("x-content-type-options"), Some(&b"nosniff"[..]));
    assert_eq!(header("referrer-policy"), Some(&b"no-referrer"[..]));
    let body: Value = serde_json::from_str(&text(answer).await).expect("JSON");
    let wanted = serde_json::json!({
        "type": format!("urn:tehas:industry:{kind}"),
        "title": refusal.title(),
        "status": status,
    });
    assert_eq!(body, wanted);
}
