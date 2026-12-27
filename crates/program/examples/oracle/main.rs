//! `cargo run -p tehas-interface-program --example oracle -- <folder>`: the
//! program in process on a free port, over a made-up industry that has the
//! prototype's sample world, for the scenarios of `prototype/oracle`. No
//! release has it.
//!
//! The scenarios know one address, and the program has a site to a host. So a
//! small proxy stands before it, as the people's does: it names the site that a
//! path is of, and keeps the cookies of each site, as a browser would.
//! `POST /__oracle/reset` starts the program anew over a new world; its body may
//! name a sample: `default`, `empty-chat`, `unread`, `signed-out`,
//! `not-a-reader`, `not-answered`, `other-person`, `part-350`, `obeyas-room`. In
//! all but `signed-out` a person has signed in on both sites, by the program's own way.
//! `<folder>` holds the views' copies. The world has one in `obeyas-room` alone.

use std::collections::BTreeMap;
use std::os::unix::process::parent_id;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::time::Duration;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::{Request, State};
use axum::http::header::{COOKIE, HOST, LOCATION, ORIGIN, SET_COOKIE};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioExecutor;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tehas_interface_fake_industry::{Answer, FakeIndustry, Frame, people};
use tehas_interface_program::Listener::BindsItself;
use tehas_interface_program::sessions::{system_clock, through_industry};
use tehas_interface_program::{API_VERSION, INTERFACE_TAG, run_with_copies};
use tokio::net::{TcpListener, TcpSocket, TcpStream};
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::oneshot;

type Failed = Box<dyn std::error::Error + Send + Sync>;

const WORLD: &str = include_str!("world.json");
const USAGE: &[u8] = include_bytes!("../../../pages/tests/fixtures/usage.json");

const LANDING: &str = "industry.example.org";
const CHAT: &str = "chat.example.org";
const WEB: &str = "acme-web";
const API: &str = "acme-api";

/// Where the made-up industry says that people sign in, and where the proxy
/// sends them instead.
const CODE_HOST: &str = "https://github.com/login/oauth/authorize";
const SIGN_IN: &str = "/__oracle/sign-in";

/// The cookies of each site, by their names.
type Jars = BTreeMap<&'static str, BTreeMap<String, String>>;

/// The program as it runs now, over its world.
struct Running {
    port: u16,
    _held: TcpSocket,
    industry: FakeIndustry,
    /// The browser's cookies when it asks for a page.
    pages: Mutex<Jars>,
    /// Its cookies for a press, in the sample `other-person`: there somebody else
    /// has signed in after each page was drawn and its stream was open.
    other: Option<Mutex<Jars>>,
    client: Client<HttpConnector, Body>,
    /// What a window of each factory's chat is sent as it opens.
    opening: Mutex<BTreeMap<String, Vec<Frame>>>,
    _stop: oneshot::Sender<()>,
}

struct Oracle {
    copies: PathBuf,
    port: u16,
    running: RwLock<Arc<Running>>,
}

#[tokio::main]
async fn main() -> Result<(), Failed> {
    let copies = std::env::args().nth(1).ok_or("usage: oracle <folder>")?;
    let copies = PathBuf::from(copies);
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let port = listener.local_addr()?.port();
    let running = RwLock::new(Arc::new(start(&copies, "default").await?));
    let oracle = Arc::new(Oracle {
        copies,
        port,
        running,
    });
    let app = Router::new().fallback(answer).with_state(oracle);
    eprintln!("oracle: listening on http://127.0.0.1:{port}");
    let mut end = signal(SignalKind::terminate())?;
    tokio::select! {
        served = axum::serve(listener, app) => served?,
        _ = end.recv() => {}
        () = left_alone() => {}
    }
    // The runtime ends with this, and so does the made-up industry's socket.
    Ok(())
}

/// Until the run that started this is gone, also one that was killed.
async fn left_alone() {
    let run = parent_id();
    while parent_id() == run {
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

fn now_running(oracle: &Oracle) -> Arc<Running> {
    let running = oracle.running.read();
    Arc::clone(&running.unwrap_or_else(PoisonError::into_inner))
}

async fn answer(State(oracle): State<Arc<Oracle>>, request: Request) -> Response {
    match answered(&oracle, request).await {
        Ok(answer) => answer,
        Err(e) => (StatusCode::BAD_GATEWAY, format!("oracle: {e}")).into_response(),
    }
}

async fn answered(oracle: &Oracle, request: Request) -> Result<Response, Failed> {
    let path = request.uri().path().to_owned();
    if path == "/__oracle/reset" {
        let body = to_bytes(request.into_body(), 1 << 16).await?;
        let asked: Value = serde_json::from_slice(&body)?;
        let sample = asked["sample"].as_str().unwrap_or("default");
        let next = Arc::new(start(&oracle.copies, sample).await?);
        let running = oracle.running.write();
        *running.unwrap_or_else(PoisonError::into_inner) = next;
        return Ok("ok".into_response());
    }
    if path == SIGN_IN {
        // The person agrees at the code host, which sends them back.
        let to = agreed(&format!("?{}", request.uri().query().unwrap_or("")));
        return Ok((StatusCode::SEE_OTHER, [(LOCATION, to)]).into_response());
    }
    let running = now_running(oracle);
    // The kit wants a base for the pages: `/w/chat` is `/chat`.
    let path = match path.strip_prefix("/w") {
        Some("") => "/",
        Some(rest) if rest.starts_with('/') => rest,
        _ => &path,
    };
    let query = request.uri().query().map(|q| format!("?{q}"));
    let to = format!("{path}{}", query.unwrap_or_default());
    let said = said_in(&request, path);
    let mut answer = running.ask(site_of(path), &to, request).await?;
    if let Some(location) = answer.headers().get(LOCATION) {
        let location = running.here(location.to_str()?)?;
        let location = format!("http://127.0.0.1:{}{location}", oracle.port);
        answer.headers_mut().insert(LOCATION, location.parse()?);
    }
    if let (Some(factory), StatusCode::OK) = (said, answer.status()) {
        running.hear(&factory)?;
    }
    Ok(answer)
}

/// Where the code host sends a person who agreed, with the query it was given.
fn agreed(query: &str) -> String {
    format!("/auth/callback{query}&code=made-up-code")
}

/// The site that the prototype's address `path` is of. The chat's own address
/// is the chat site's, and so is the data of its pages and of the tickets'.
fn site_of(path: &str) -> &'static str {
    let first = path.split('/').nth(1).unwrap_or("");
    if ["chat", "api"].contains(&first) || path == "/auth/take" {
        CHAT
    } else {
        LANDING
    }
}

/// The factory whose chat `request` posts a message to.
fn said_in(request: &Request, path: &str) -> Option<String> {
    let factory = path.strip_prefix("/api/")?.strip_suffix("/say")?;
    (request.method() == Method::POST).then(|| factory.to_owned())
}

impl Running {
    /// A redirect as a path of the one address: the sites and the code host are
    /// all here. The code host gives the state back that industry was given for
    /// the link.
    fn here(&self, location: &str) -> Result<String, Failed> {
        if location == CODE_HOST {
            let calls = self.industry.requests();
            let asked = calls.iter().rev().find(|c| c.path == "/v1/people/link");
            let asked: Value = serde_json::from_slice(&asked.ok_or("no link was asked for")?.body)?;
            let state = asked["state"].as_str().ok_or("a link with no state")?;
            return Ok(format!("{SIGN_IN}?state={state}"));
        }
        let Some((_, rest)) = location.split_once("://") else {
            return Ok(location.to_owned());
        };
        Ok(rest.find('/').map_or("/", |at| &rest[at..]).to_owned())
    }

    /// The cookies that go with a call of `path` by `method`.
    fn jars(&self, method: &Method, path: &str) -> &Mutex<Jars> {
        match &self.other {
            Some(other) if path.starts_with("/api/") && *method != Method::GET => other,
            _ => &self.pages,
        }
    }

    /// `request` at `site`, with the cookies the browser has there.
    async fn ask(
        &self,
        site: &'static str,
        to: &str,
        request: Request,
    ) -> Result<Response, Failed> {
        self.ask_as(self.jars(request.method(), to), site, to, request)
            .await
    }

    async fn ask_as(
        &self,
        jars: &Mutex<Jars>,
        site: &'static str,
        to: &str,
        request: Request,
    ) -> Result<Response, Failed> {
        let (mut head, body) = request.into_parts();
        head.uri = Uri::try_from(format!("http://127.0.0.1:{}{to}", self.port))?;
        head.headers.insert(HOST, HeaderValue::from_static(site));
        if head.headers.contains_key(ORIGIN) {
            let origin = format!("https://{site}");
            head.headers.insert(ORIGIN, origin.parse()?);
        }
        let cookies: Vec<_> = {
            let mut jars = jars.lock().unwrap_or_else(PoisonError::into_inner);
            let jar = jars.entry(site).or_default().iter();
            jar.map(|(name, value)| format!("{name}={value}")).collect()
        };
        head.headers.remove(COOKIE);
        if !cookies.is_empty() {
            head.headers.insert(COOKIE, cookies.join("; ").parse()?);
        }
        let answer = self.client.request(Request::from_parts(head, body)).await?;
        let mut jars = jars.lock().unwrap_or_else(PoisonError::into_inner);
        keep(jars.entry(site).or_default(), answer.headers())?;
        Ok(answer.map(Body::new))
    }

    /// Signs somebody in on both sites, as a browser goes: through the button of
    /// the landing site, and then to the chat, which asks that site.
    async fn sign_in(&self, jars: &Mutex<Jars>) -> Result<(), Failed> {
        for (mut site, to) in [(LANDING, "/auth/signin?back=%2F"), (CHAT, "/chat")] {
            let mut to = to.to_owned();
            let mut hops = 0;
            loop {
                let request = Request::builder().body(Body::empty())?;
                let answer = self.ask_as(jars, site, &to, request).await?;
                if answer.status().is_success() {
                    break;
                }
                let location = answer.headers().get(LOCATION).map(|l| l.to_str());
                hops += 1;
                let Some(location) = location.filter(|_| hops < 9) else {
                    return Err(format!("no sign-in: {} at {to}", answer.status()).into());
                };
                let location = location?;
                if location.contains(CHAT) {
                    site = CHAT;
                } else if location.contains(LANDING) {
                    site = LANDING;
                }
                to = self.here(location)?;
                if let Some(query) = to.strip_prefix(SIGN_IN) {
                    to = agreed(query);
                }
            }
        }
        Ok(())
    }

    /// The message that industry has just got for `factory` comes to every window
    /// of its chat, as its next line.
    fn hear(&self, factory: &str) -> Result<(), Failed> {
        let call = format!("/v1/f/{factory}/say");
        let calls = self.industry.requests();
        let last = calls.iter().rev().find(|c| c.path == call);
        let body: Value = serde_json::from_slice(&last.ok_or("industry got no message")?.body)?;
        let text = body["text"].as_str().ok_or("a message with no text")?;
        let seq = 100 + self.industry.messages(factory);
        let plain = text.replace('&', "&amp;").replace('<', "&lt;");
        let line = json!({"kind": "admin", "text": text, "links": [], "at": system_clock()()});
        let line = json!({"seq": seq, "line": line, "html": format!("<p>{plain}</p>")});
        let line = event(Some(seq.to_string()), "line", &line);
        let path = format!("/v1/f/{factory}/events");
        let mut opening = self.opening.lock().unwrap_or_else(PoisonError::into_inner);
        let events = opening.entry(factory.to_owned()).or_default();
        events.push(line.clone());
        let events = Answer::sse(events).left_open();
        self.industry.record("GET", &path, events);
        self.industry.send(&path, &[line]);
        Ok(())
    }
}

/// What an answer does to the cookies of its site.
fn keep(jar: &mut BTreeMap<String, String>, headers: &HeaderMap) -> Result<(), Failed> {
    for cookie in headers.get_all(SET_COOKIE) {
        let cookie = cookie.to_str()?;
        let (pair, more) = cookie.split_once(';').unwrap_or((cookie, ""));
        let (name, value) = pair.split_once('=').ok_or("a cookie with no value")?;
        if more.to_ascii_lowercase().contains("max-age=0") {
            jar.remove(name);
        } else {
            jar.insert(name.to_owned(), value.to_owned());
        }
    }
    Ok(())
}

fn event(id: Option<String>, name: &str, data: &Value) -> Frame {
    Frame::Event {
        id,
        event: Some(name.to_owned()),
        data: data.to_string(),
    }
}

/// `value` with its times put as of `now` (world.json says how it writes them).
fn as_of(value: &mut Value, now: i64) {
    match value {
        Value::Array(all) => all.iter_mut().for_each(|v| as_of(v, now)),
        Value::Object(all) => all.values_mut().for_each(|v| as_of(v, now)),
        Value::String(text) if text.starts_with("@now") => {
            let ago = text.strip_prefix("@now-").map_or(Ok(0), str::parse::<i64>);
            *value = json!(now - ago.expect("the seconds after @now-"));
        }
        Value::String(text) => *text = text.replace("@now", &now.to_string()),
        _ => {}
    }
}

/// The program over a new world of `sample`, and who has signed in there.
async fn start(copies: &Path, sample: &str) -> Result<Running, Failed> {
    const SAMPLES: [&str; 9] = [
        "default",
        "empty-chat",
        "unread",
        "signed-out",
        "not-a-reader",
        "not-answered",
        "other-person",
        "part-350",
        ROOM_SAMPLE,
    ];
    if !SAMPLES.contains(&sample) {
        return Err(format!("there is no sample {sample}").into());
    }
    let mut world: Value = serde_json::from_str(WORLD)?;
    as_of(&mut world, system_clock()());
    if sample == ROOM_SAMPLE {
        room_in(copies)?;
    }
    // A free port may go to another program before this one opens it.
    let mut why = String::new();
    for _ in 0..3 {
        let held = TcpSocket::new_v4()?;
        held.set_reuseaddr(true)?;
        held.bind("127.0.0.1:0".parse()?)?;
        let port = held.local_addr()?.port();
        let industry = FakeIndustry::start().await?;
        let opening = record(&industry, &world, sample, port);
        let (stop, stopped) = oneshot::channel::<()>();
        let path = industry.path().to_owned();
        let folder = copies.to_owned();
        let mount = through_industry(&path);
        let life = tokio::spawn(async move {
            let stopped = async move {
                let _ = stopped.await;
            };
            run_with_copies(&path, &BindsItself, stopped, mount, &folder).await
        });
        if !opened(port, &life).await {
            life.abort();
            why = match life.await {
                Ok(Err(e)) => e.to_string(),
                ended => format!("{ended:?}"),
            };
            continue;
        }
        let client = Client::builder(TokioExecutor::new()).build_http();
        let mut running = Running {
            port,
            _held: held,
            industry,
            pages: Mutex::default(),
            other: None,
            client,
            opening: Mutex::new(opening),
            _stop: stop,
        };
        if sample != "signed-out" {
            running.sign_in(&running.pages).await?;
        }
        if sample == "other-person" {
            person(&running.industry, "person-2", 'b');
            let other = Mutex::default();
            running.sign_in(&other).await?;
            running.other = Some(other);
        }
        return Ok(running);
    }
    Err(format!("the program did not open its address: {why}").into())
}

/// Whether the program that `life` is opens `port`, ten seconds at the most.
async fn opened<T>(port: u16, life: &tokio::task::JoinHandle<T>) -> bool {
    for _ in 0..1000 {
        if life.is_finished() {
            return false;
        }
        if TcpStream::connect(("127.0.0.1", port)).await.is_ok() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    false
}

/// Whoever signs in from here on is `login`.
fn person(industry: &FakeIndustry, login: &str, digit: char) {
    let who = json!({
        "login": login, "handle": digit.to_string().repeat(64), "ends_at": people::ENDS_AT,
        "account": login,
    });
    industry.record("POST", "/v1/people/exchange", Answer::json(&who));
}

/// Takes each row, key and column of `factory` out of `answer`.
fn leave_out(answer: &mut Value, factory: &str) {
    let is = |v: &Value| v == factory || v["name"] == factory || v["factory"] == factory;
    // The line's cells stand in the order of its columns.
    let columns = answer["columns"].as_array();
    if let Some(at) = columns.and_then(|all| all.iter().position(is)) {
        for row in answer["rows"].as_array_mut().into_iter().flatten() {
            row[1].as_array_mut().map(|cells| cells.remove(at));
        }
    }
    match answer {
        Value::Array(all) => {
            all.retain(|v| !is(v));
            all.iter_mut().for_each(|v| leave_out(v, factory));
        }
        Value::Object(all) => {
            all.remove(factory);
            all.values_mut().for_each(|v| leave_out(v, factory));
        }
        _ => {}
    }
}

/// Takes the name of `factory` from the numbers of `usage`, which stay.
fn nameless(usage: &mut Value, factory: &str) {
    if usage["factory"] == factory {
        usage["factory"] = json!("");
        for (field, none) in [("person", json!("-")), ("issue", Value::Null)] {
            if usage.get(field).is_some() {
                usage[field] = none;
            }
        }
    }
    match usage {
        Value::Array(all) => all.iter_mut().for_each(|v| nameless(v, factory)),
        Value::Object(all) => all.values_mut().for_each(|v| nameless(v, factory)),
        _ => {}
    }
}

/// The sample in which Obeya's room is there, and the tag its copy is of.
const ROOM_SAMPLE: &str = "obeyas-room";
const ROOM_TAG: &str = "v1.0.0";

/// Writes the copy of Obeya's room into `copies`, as the apply lays one: the view
/// and its manifest, the index that names both, and the set beside the copy.
fn room_in(copies: &Path) -> Result<(), Failed> {
    const PAGE: &str = "<!doctype html>\n<title>Room</title>\n";
    const MANIFEST: &str = r#"{"label":"Room","views":[{"id":"room","entry":"dist/view/index.html","open":"page","order":455}]}"#;
    let digest = |text: &str| -> String {
        let bytes = Sha256::digest(text.as_bytes());
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    };
    let index = format!(
        "{}  dist/view/index.html\n{}  tehas-plugin.json\n",
        digest(PAGE),
        digest(MANIFEST)
    );
    let set = json!({
        "annex": "obeya", "tag": ROOM_TAG, "annex_release": "1.0",
        "plugins": [{"name": "room", "package_sha256": digest(&index)}],
    });
    let room = copies.join("obeya/plugin/room");
    std::fs::create_dir_all(room.join("dist/view"))?;
    for (name, text) in [
        ("dist/view/index.html", PAGE),
        ("tehas-plugin.json", MANIFEST),
        ("tehas-package.sha256", index.as_str()),
    ] {
        std::fs::write(room.join(name), text)?;
    }
    for name in ["obeya/vouched.json", "obeya.set.json"] {
        std::fs::write(copies.join(name), set.to_string())?;
    }
    Ok(())
}

/// Records what industry answers in `sample`, and gives what a window of each
/// factory's chat is sent as it opens.
fn record(
    industry: &FakeIndustry,
    world: &Value,
    sample: &str,
    port: u16,
) -> BTreeMap<String, Vec<Frame>> {
    let site = |host: &str, site: &str, factory: Option<&str>| {
        let origin = format!("https://{host}");
        let mut site = json!({"host": host, "origin": origin, "site": site});
        if let Some(factory) = factory {
            site["factory"] = json!(factory);
        }
        site
    };
    let mut origins = vec![site(LANDING, "landing", None), site(CHAT, "chat", None)];
    for factory in [WEB, API] {
        let host = format!("{factory}.example.org");
        origins.push(site(&host, "factory", Some(factory)));
    }
    let hello = json!({
        "industry": "2.3.0", "interface": INTERFACE_TAG, "api": API_VERSION,
        "listen": format!("127.0.0.1:{port}"),
        "origins": origins,
        "factories": [API, WEB], "milestones": [WEB],
        "adapter": {"label": "GitHub", "web_host": "github.com"},
    });
    let get = |path: &str, answer: &Value| industry.record("GET", path, Answer::json(answer));
    get("/v1/hello", &hello);
    industry.record_people(WEB);
    let link = Answer::json(&json!({"url": CODE_HOST}));
    industry.record("POST", "/v1/people/link", link);
    person(industry, "snap-person", 'a');
    // What is of all factories is given without those the person may not read.
    let mut usage: Value = serde_json::from_slice(USAGE).unwrap_or_default();
    let mut theirs = world.clone();
    if sample == "not-a-reader" {
        leave_out(&mut theirs, API);
        nameless(&mut usage, API);
    }
    let world = &theirs;
    let reads = |yes| json!({"reads": if yes { "yes" } else { "no" }});
    get(&format!("/v1/people/reads/{WEB}"), &reads(true));
    let api = reads(sample != "not-a-reader");
    get(&format!("/v1/people/reads/{API}"), &api);

    for (path, name) in [
        ("/v1/known", "known"),
        ("/v1/line", "line"),
        ("/v1/factories", "factories"),
        ("/v1/f/acme-web/milestones", "milestones"),
        ("/v1/f/acme-web/releases", "releases"),
        ("/v1/f/acme-web/ticket/1", "ticket"),
    ] {
        get(path, &world[name]);
    }
    let mut annexes = world["annexes"].clone();
    if sample == "part-350"
        && let Some(all) = annexes["annexes"].as_array_mut()
    {
        all.push(world["part_350"].clone());
    }
    if sample == ROOM_SAMPLE {
        let obeya = &mut annexes["annexes"][0];
        obeya["view_origin"] = json!("https://obeya-view.example.org");
        obeya["served"] = json!(true);
        obeya["pinned"] = json!(ROOM_TAG);
    }
    get("/v1/annexes", &annexes);
    industry.record("GET", "/v1/activity", Answer::not_read_yet());
    if sample == "unread" {
        industry.record("GET", "/v1/status", Answer::not_read_yet());
        industry.record("GET", "/v1/usage", Answer::not_read_yet());
    } else {
        get("/v1/status", &world["status"]);
        let usage = Answer::json(&usage);
        industry.record("GET", "/v1/usage", usage.header("age", "0"));
    }
    let quiet = Answer::sse(&[]).left_open();
    industry.record("GET", "/v1/live", quiet);

    let mut said = world["lines"].clone();
    if sample == "not-answered"
        && let (Some(said), Some(left)) = (said.as_array_mut(), world["left_lines"].as_array())
    {
        said.extend_from_slice(left);
    }
    let mut opening = BTreeMap::new();
    let empty = json!([]);
    for factory in [WEB, API] {
        let talks = factory == WEB && sample != "empty-chat";
        let (lines, waits, queue) = if talks {
            (&said, &world["waits"], &world["queue"])
        } else {
            (&empty, &empty, &world["empty_queue"])
        };
        get(&format!("/v1/f/{factory}/lines"), lines);
        get(&format!("/v1/f/{factory}/waits"), waits);
        get(&format!("/v1/f/{factory}/queue"), queue);
        let here = json!({"here": 1, "holder": "Viewer 1", "you": "Viewer 1"});
        let mut events = vec![
            event(None, "presence", &here),
            event(None, "queue", queue),
            event(None, "waits", waits),
        ];
        for line in lines.as_array().into_iter().flatten() {
            events.push(event(Some(line["seq"].to_string()), "line", line));
        }
        let path = format!("/v1/f/{factory}/events");
        industry.record("GET", &path, Answer::sse(&events).left_open());
        industry.record_presses(factory, 1);
        // The one press of the milestones that a scenario makes, in the prototype's words.
        let patch = json!({"ok": true, "said": "A pull request bumps the version to 0.9.2."});
        let of = format!("/v1/f/{factory}/milestones");
        industry.record("POST", &of, Answer::json(&patch));
        opening.insert(factory.to_owned(), events);
    }
    let parts = world["ticket_events"].as_array().into_iter().flatten();
    let parts: Vec<_> = parts
        .map(|part| event(None, part[0].as_str().unwrap_or(""), &part[1]))
        .collect();
    let path = "/v1/f/acme-web/ticket/1/events";
    industry.record("GET", path, Answer::sse(&parts).left_open());
    opening
}
