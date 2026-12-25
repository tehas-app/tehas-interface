//! N5: the views, in the program. The views crate (U2a) draws its annex
//! view sites and its bar's plugin views over the two seams; this file
//! runs the program over the recording fake industry of N2a, answered
//! from the `annexes.json` fixture at endpoint 30, and over a temp
//! folder holding an annex's copy with its vouched set written beside
//! it — the U2a checks, asked of the people's listener with a `Host` as
//! Caddy writes it, against the program's own `Registry` and `Vouched`
//! rather than the crate's testing fakes. Where an answer is a page the
//! views draw, it is held to what the views crate renders of the very
//! same inputs: the program composes no view answer of its own (rule 1,
//! AGENTS.md).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, Ordering};

use serde_json::{Value, json};
use sha2::Digest as _;
use tehas_interface_auth::{COOKIE, Exchange, Framed, NONCE, Person, Secret, Told, callback, form};
use tehas_interface_fake_industry::{Answer, FakeIndustry};
use tehas_interface_program::sessions::Mount;
use tehas_interface_program::views::{Copies, Read};
use tehas_interface_program::{Error, run_with_copies};
use tehas_interface_views::annex_view;
use tehas_interface_views::view_lists::Kept;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpSocket, TcpStream};
use tokio::sync::oneshot;

use super::{Answer as Line, hello, hold_problem, own_port, wait_for};

/// The time the clock keeps: a fixed second, so a drawn page says the
/// same words twice.
const NOW: i64 = 1_800_000_000;
/// The landing's host and the annex's view site, as the release's
/// `hello` names them.
pub(super) const LANDING: &str = "industry.example";
const VIEW_HOST: &str = "green-view.example";
/// The annex of the fixture and of the copies: the same one `hello`
/// names a view site for.
pub(super) const ANNEX: &str = "green";
/// The tag the fixture pins the annex at, and the plugin of its copy.
pub(super) const PINNED: &str = "v1.1.0-beta.2";
pub(super) const PLUGIN: &str = "room";

/// The view's page, which loads its script by a relative URL, and its
/// script, which imports another by a relative URL (the bytes U2a's own
/// copies are made of, held at the same names).
pub(super) const PAGE: &[u8] =
    b"<!doctype html>\n<script type=\"module\" src=\"./app.js\"></script>\n";
const APP: &[u8] = b"import { room } from \"../main.js\";\nimport \"./lib/util.js\";\n";
const UTIL: &[u8] = b"export {};\n";
const SCRIPT: &[u8] = b"export const room = 1;\n";
const WASM: &[u8] = b"\0asm\x01\0\0\0";
/// The manifest, with the one view the bar frames.
const MANIFEST: &[u8] =
    b"{\"label\":\"Room\",\"views\":[{\"id\":\"main\",\"entry\":\"dist/view/index.html\"}]}";
/// A second manifest, for the bar's ordering: two views of one plugin,
/// numbered apart so the bar's order is the numbers' and not the ids'.
const MANIFEST_TWO: &[u8] = b"{\"label\":\"Room\",\"views\":[{\"id\":\"main\",\"entry\":\"dist/view/index.html\",\"order\":5},{\"id\":\"second\",\"entry\":\"dist/view/second.html\",\"order\":2}]}";
/// The plugin's index and the set the apply writes, by their names.
const INDEX: &str = "tehas-package.sha256";
const SET_INSIDE: &str = "vouched.json";

/// The files of `room` its index names, with their bytes. The manifest
/// is not among them: the copy lays it from the bytes it vouches by,
/// so that the index digests the very manifest the bar reads.
const FILES: [(&str, &[u8]); 6] = [
    ("dist/main.js", SCRIPT),
    ("dist/view/app.js", APP),
    ("dist/view/index.html", PAGE),
    ("dist/view/second.html", PAGE),
    ("dist/view/lib/util.js", UTIL),
    ("dist/view/wasm/main.wasm", WASM),
];

/// The `hello` of a whole release at `port`, as `hello` must name the
/// address and the program binds exactly what it says.
fn hello_at(port: u16) -> Value {
    hello(&format!("127.0.0.1:{port}"))
}

/// The fixture as the unit keeps it: endpoint 30's answer, one annex,
/// served and pinned.
pub(super) fn fixture(name: &str) -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/");
    let text = std::fs::read_to_string(format!("{path}{name}"))
        .unwrap_or_else(|e| panic!("no fixture {name}: {e}"));
    serde_json::from_str(&text).expect("the fixture is JSON")
}

/// A fixture of the pages crate, as the pages tests read it: the bar's
/// pages ask the same reads the pages tests seat the fake with, and the
/// answers here are those same bytes.
pub(super) fn pages_fixture(name: &str) -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../pages/tests/fixtures/");
    let text = std::fs::read_to_string(format!("{path}{name}"))
        .unwrap_or_else(|e| panic!("no fixture {name}: {e}"));
    serde_json::from_str(&text).expect("the fixture is JSON")
}

/// The lowercase hex of the SHA-256 of `bytes`, as `sha256sum` writes it
/// (the same reading the views crate checks the digests with).
fn hex(bytes: &[u8]) -> String {
    sha2::Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A fresh, empty directory under the temp dir, removed with all it
/// holds when the value drops (the shape the views crate's tests use,
/// so a test leaves nothing behind whether it passes or panics).
pub(super) struct TestDir(PathBuf);

impl TestDir {
    pub(super) fn new(prefix: &str) -> TestDir {
        static NEXT: AtomicI64 = AtomicI64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("{prefix}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("TestDir: cannot make the directory");
        TestDir(path)
    }

    pub(super) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A copy as the apply writes it, in `dir`: the folder named for the
/// annex, its `plugin/room` files with their index, the copy's own set
/// inside it, and the same set written **beside** the copy in the swap.
/// A `stray.js` the index does not name rides in the plugin folder.
fn copy_in(dir: &Path) -> PathBuf {
    copy_in_manifest(dir, MANIFEST)
}

/// The same, with the manifest of the caller's word: the two-view
/// ordering case lays the same copy with [`MANIFEST_TWO`], and the
/// bytes it is vouched by move with the manifest they name.
pub(super) fn copy_in_manifest(dir: &Path, manifest: &'static [u8]) -> PathBuf {
    let copy = dir.join(ANNEX);
    let room = copy.join("plugin").join(PLUGIN);
    for (p, bytes) in FILES {
        let at = room.join(p);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, bytes).unwrap();
    }
    std::fs::write(room.join("stray.js"), b"stray").unwrap();
    std::fs::write(room.join("tehas-plugin.json"), manifest).unwrap();
    std::fs::write(room.join(INDEX), index_body(manifest)).unwrap();
    let set = set_body(manifest);
    std::fs::write(copy.join(SET_INSIDE), &set).unwrap();
    std::fs::write(dir.join(format!("{ANNEX}.set.json")), set).unwrap();
    copy
}

/// The index of `room` over the files of [`FILES`] and the manifest
/// bytes it names, as the plugin standard writes it: one `sha256sum`
/// line each.
fn index_body(manifest: &[u8]) -> String {
    FILES
        .iter()
        .map(|(p, bytes)| format!("{}  {p}\n", hex(bytes)))
        .chain(std::iter::once(format!(
            "{}  tehas-plugin.json\n",
            hex(manifest)
        )))
        .collect()
}

/// The set the apply writes beside the copy: the annex, the tag it was
/// vouched at, and the one plugin with the digest of its index.
fn set_body(manifest: &[u8]) -> String {
    json!({
        "annex": ANNEX,
        "tag": PINNED,
        "annex_release": "1.1",
        "plugins": [{"name": PLUGIN, "package_sha256": hex(index_body(manifest).as_bytes())}],
    })
    .to_string()
}

/// The version `room` is served under: the first 16 hex digits of its
/// package digest in the set beside the copy.
pub(super) fn version(manifest: &[u8]) -> String {
    hex(index_body(manifest).as_bytes())[..16].to_owned()
}

/// The one origin that may frame a view: the landing site, as `hello` names it
/// (what the answers' policy is held to).
fn ancestors() -> Vec<String> {
    vec!["http://industry.example".to_owned()]
}

/// The endpoint-30 read of the same inputs the program reads: for
/// holding what the views draw to what the views crate renders.
fn read_fixture() -> Read {
    let answer = serde_json::from_value(fixture("annexes.json")).expect("the fixture is an answer");
    Read::new(answer)
}

/// A provider that signs in whoever brings `good` as `person-1` and
/// whoever brings `again` as `person-2` — the names of every test here.
#[derive(Clone, Default)]
struct Provider {
    asked: Arc<Mutex<Vec<(String, String)>>>,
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
            _ => return Err("the provider refused the sign-in".to_owned()),
        };
        Ok(Person::new(
            login.to_owned(),
            Secret::new("made-up-handle"),
            None,
        ))
    }

    async fn sign_out(&self, _: &Person) -> Told {
        Told::Done
    }

    /// Nobody asks this one for a code: tests/it/frame.rs asks industry.
    async fn frame(&self, _: &Person, _: &str, _: &str) -> Framed {
        Framed::SignedOut
    }
}

/// The program, seated as the pages tests seat it: `run_with_copies`
/// over a recording fake industry shown its `hello`, the endpoint-30
/// fixture and the reads the bar's page asks, and over a temp folder
/// holding the annex's copy with its set beside it.
pub(super) struct Seated {
    pub(super) port: u16,
    _held: TcpSocket,
    pub(super) fake: FakeIndustry,
    stop: Option<oneshot::Sender<()>>,
    life: Option<tokio::task::JoinHandle<Result<(), Error>>>,
}

impl Seated {
    /// Start against the copies in `copies`.
    pub(super) async fn start(copies: &Path) -> Seated {
        Seated::with(copies, &["acme"], Answer::json(&fixture("annexes.json"))).await
    }

    /// The same, where `hello` names `factories` as the ones with a chat and
    /// endpoint 30 answers `annexes`.
    pub(super) async fn with(copies: &Path, factories: &[&str], annexes: Answer) -> Seated {
        for _ in 0..3 {
            let (port, held) = own_port();
            let fake = FakeIndustry::start().await.expect("no fake ui.sock");
            let mut hello = hello_at(port);
            hello["factories"] = json!(factories);
            hello["proxy"] = super::proxy();
            fake.record("GET", "/v1/hello", Answer::json(&hello));
            fake.record("GET", "/v1/annexes", annexes.clone());
            let none = Answer::json(&json!({"reads": "none"}));
            fake.record_prefix("GET /v1/people/reads/", none);
            // Everybody may read them, so a page's bar names them.
            for factory in factories {
                let reads = format!("/v1/people/reads/{factory}");
                fake.record("GET", &reads, Answer::json(&json!({"reads": "yes"})));
            }
            // The reads the bar's pages ask, the same bytes the pages
            // tests seat the fake with.
            fake.record(
                "GET",
                "/v1/status",
                Answer::json(&pages_fixture("status.json")),
            );
            fake.record(
                "GET",
                "/v1/known",
                Answer::json(&json!({
                    "factories": factories,
                    "repos": {},
                    "endpoints": [],
                })),
            );
            fake.record(
                "GET",
                "/v1/usage",
                Answer::json(&pages_fixture("usage.json")),
            );
            fake.record("GET", "/v1/activity", Answer::json(&json!([])));
            fake.record(
                "GET",
                "/v1/line",
                Answer::json(&json!({
                    "head": "all current",
                    "columns": ["acme"],
                    "rows": [["requests", [["acme", "3", false]]]],
                })),
            );
            let (stop, stopped) = oneshot::channel();
            let path = fake.path().to_owned();
            let copies = copies.to_path_buf();
            let clock = Arc::new(AtomicI64::new(NOW));
            let told = Arc::clone(&clock);
            let mount = Mount {
                exchange: Box::new(|_| Provider::default()),
                bar: tehas_interface_program::sessions::default_bar(),
                clock: Arc::new(move || told.load(Ordering::SeqCst)),
            };
            let life = tokio::spawn(async move {
                run_with_copies(
                    &path,
                    &tehas_interface_program::Listener::BindsItself,
                    async move {
                        let _ = stopped.await;
                    },
                    mount,
                    &copies,
                )
                .await
            });
            if wait_for(port).await && super::answers_our_health(port).await {
                return Seated {
                    port,
                    _held: held,
                    fake,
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
    pub(super) async fn ask(
        &self,
        host: &str,
        method: &str,
        path: &str,
        with: &[(&str, &str)],
    ) -> Got {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port))
            .await
            .expect("no people's listener");
        let mut request = format!("{method} {path} HTTP/1.1\r\nHost: {host}\r\n").into_bytes();
        for (name, value) in with {
            request.extend_from_slice(format!("{name}: {value}\r\n").as_bytes());
        }
        request.extend_from_slice(b"Connection: close\r\n\r\n");
        stream.write_all(&request).await.expect("no write");
        let mut bytes = Vec::new();
        stream.read_to_end(&mut bytes).await.expect("no read");
        let at = bytes
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .expect("no end of headers");
        let head = String::from_utf8_lossy(&bytes[..at]).into_owned();
        let status: u16 = head
            .split_whitespace()
            .nth(1)
            .expect("no status line")
            .parse()
            .expect("no status code");
        let headers: Vec<(String, String)> = head
            .lines()
            .skip(1)
            .filter_map(|line| {
                let (name, value) = line.split_once(':')?;
                Some((name.trim().to_ascii_lowercase(), value.trim().to_owned()))
            })
            .collect();
        let chunked = headers
            .iter()
            .any(|(n, v)| n == "transfer-encoding" && v.eq_ignore_ascii_case("chunked"));
        let body = &bytes[at + 4..];
        let body = if chunked {
            dechunk(body)
        } else {
            body.to_vec()
        };
        Got {
            status,
            headers,
            bytes: body,
        }
    }

    pub(super) async fn get(&self, host: &str, path: &str, with: &[(&str, &str)]) -> Got {
        self.ask(host, "GET", path, with).await
    }

    /// A `GET` of the view site: the one host every site test asks.
    async fn view(&self, path: &str, with: &[(&str, &str)]) -> Got {
        self.get(VIEW_HOST, path, with).await
    }

    /// Ask it to stop, and hold it to the answer: a clean end.
    pub(super) async fn stop(mut self) {
        let _ = self.stop.take().expect("already stopped").send(());
        let life = self.life.take().expect("already stopped");
        life.await
            .expect("the program died")
            .expect("the program stopped badly");
        self.fake.stop();
    }

    /// A whole sign-in on the landing: the session cookie it set.
    pub(super) async fn sign_in(&self, code: &str) -> String {
        let got = self.get(LANDING, "/auth/signin?back=%2F", &[]).await;
        assert_eq!(got.status, 303, "the button redirects: {}", got.text());
        let location = got.header("location").unwrap_or_default().to_owned();
        let state = location
            .split("state=")
            .nth(1)
            .expect("a state")
            .split('&')
            .next()
            .expect("a state end")
            .to_owned();
        let nonce = got.cookie(NONCE);
        let got = self
            .get(
                LANDING,
                &format!("/auth/callback?code={code}&state={state}"),
                &[("cookie", &nonce)],
            )
            .await;
        assert_eq!(got.status, 303, "the sign-in opens: {}", got.text());
        got.cookie(COOKIE)
    }

    /// The session of `host` that the one of the landing hands over.
    pub(super) async fn session_on(&self, host: &str, landing: &str) -> String {
        let asked = self.get(host, "/x", &[]).await;
        let to = asked.header("location").expect("the landing").to_owned();
        let pass = to.split_once(LANDING).expect("the landing").1;
        let got = self.get(LANDING, pass, &[("cookie", landing)]).await;
        let to = got.header("location").expect("a take").to_owned();
        let take = to.split_once(host).expect("the site that asked").1;
        let nonce = asked.cookie(NONCE);
        let got = self.get(host, take, &[("cookie", &nonce)]).await;
        got.cookie(COOKIE)
    }
}

/// Undo the chunked framing of an answer: size, bytes, and on to the
/// next, until the zero that ends the body.
fn dechunk(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut rest = bytes;
    loop {
        let nl = rest
            .windows(2)
            .position(|w| w == b"\r\n")
            .expect("a chunked answer ends its framing");
        let size = usize::from_str_radix(
            std::str::from_utf8(&rest[..nl]).expect("a chunk size is hex"),
            16,
        )
        .expect("a chunk size reads");
        if size == 0 {
            return out;
        }
        let body_at = nl + 2;
        assert!(
            rest.len() >= body_at + size + 2,
            "a chunk is cut off mid-frame"
        );
        out.extend_from_slice(&rest[body_at..body_at + size]);
        assert_eq!(
            &rest[body_at + size..body_at + size + 2],
            b"\r\n",
            "no chunk end"
        );
        rest = &rest[body_at + size + 2..];
    }
}

/// One answer of the listener: the status, every header in its order,
/// and the body as bytes.
pub(super) struct Got {
    pub(super) status: u16,
    pub(super) headers: Vec<(String, String)>,
    pub(super) bytes: Vec<u8>,
}

impl Got {
    pub(super) fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    pub(super) fn text(&self) -> String {
        String::from_utf8_lossy(&self.bytes).into_owned()
    }

    /// The `Set-Cookie` of `name` with its attributes cut away, as the
    /// pages tests read one; empty when the answer brings no such cookie.
    fn cookie(&self, name: &str) -> String {
        for (n, value) in &self.headers {
            if n == "set-cookie" {
                let (pair, _) = value.split_once(';').unwrap_or((value.as_str(), ""));
                if let Some(v) = pair.strip_prefix(&format!("{name}=")) {
                    return format!("{name}={v}");
                }
            }
        }
        String::new()
    }

    /// The answer as `hold_problem` reads one.
    fn line(&self) -> Line {
        Line {
            status: self.status,
            content_type: self.header("content-type").unwrap_or_default().to_owned(),
            body: self.text(),
        }
    }
}

/// The one refusal every other path of the site has: the plain 404, no
/// cookie, no opening of the bytes to other origins, and the same body
/// every unknown path is answered with.
fn refused(got: &Got, why: &str) {
    assert_eq!(got.status, 404, "{why}: {} {}", got.status, got.text());
    assert_eq!(
        got.header("content-type"),
        Some("text/plain; charset=utf-8"),
        "{why}"
    );
    assert_eq!(got.text(), "Not found.\n", "{why}: not the one body");
    assert_eq!(got.header("set-cookie"), None, "{why}: a cookie");
    assert_eq!(
        got.header("access-control-allow-origin"),
        None,
        "{why}: only a served file is open to other origins"
    );
}

/// The headers every served file of the site carries, and what none of
/// them carries: no cookie, no credentials, no entity tag (the site
/// serves public bytes and says so in the headers alone).
fn hold_served_headers(got: &Got, kind: &str) {
    assert_eq!(got.header("content-type"), Some(kind));
    assert_eq!(got.header("x-content-type-options"), Some("nosniff"));
    assert_eq!(got.header("access-control-allow-origin"), Some("*"));
    assert_eq!(got.header("access-control-allow-credentials"), None);
    assert_eq!(got.header("set-cookie"), None);
    assert_eq!(got.header("etag"), None, "the site gives no entity tag");
}

/// The whole of the views crate's own answer of the same request over
/// the same inputs: the site's status, body and the headers that carry
/// its rules, read of the copy and the set as the program reads them.
async fn views_render(path: &str, folder: &Path, with: &[(&str, &str)]) -> Got {
    use http_body_util::BodyExt as _;
    let read = read_fixture();
    let copies = Copies::new(folder, &read);
    let mut builder = axum::http::Request::builder().method("GET").uri(path);
    for (name, value) in with {
        builder = builder.header(*name, *value);
    }
    let request = builder.body(axum::body::Body::empty()).unwrap();
    let want = annex_view::site(&read, &copies, ANNEX, &request, &ancestors());
    let status = want.status().as_u16();
    let headers: Vec<(String, String)> = want
        .headers()
        .iter()
        .map(|(n, v)| {
            (
                n.as_str().to_ascii_lowercase(),
                v.to_str().unwrap().to_owned(),
            )
        })
        .collect();
    let bytes = want
        .into_body()
        .collect()
        .await
        .expect("the views crate answers whole")
        .to_bytes()
        .to_vec();
    Got {
        status,
        headers,
        bytes,
    }
}

/// Hold one answer of the listener to the views crate's own answer of
/// the same request, over the same copy and the same endpoint-30
/// answer: the status, the whole body, and every header that carries a
/// rule of the site.
async fn held_to_the_views_crate(got: &Got, path: &str, folder: &Path, with: &[(&str, &str)]) {
    let want = views_render(path, folder, with).await;
    assert_eq!(
        got.status, want.status,
        "{path}: the status is not the views'"
    );
    assert_eq!(got.bytes, want.bytes, "{path}: the body is not the views'");
    for name in [
        "content-type",
        "cache-control",
        "content-security-policy",
        "x-content-type-options",
        "access-control-allow-origin",
        "location",
    ] {
        assert_eq!(
            got.header(name),
            want.header(name),
            "{path}: the {name} is not the views'"
        );
    }
}

/// The served file, whole: the bytes of the copy the set vouches for,
/// the site's headers, and no session read — and the very answer the
/// views crate renders of the same inputs.
#[tokio::test]
async fn a_vouched_file_is_served_as_the_views_crate_renders_it() {
    let d = TestDir::new("n5-view-good");
    copy_in(d.path());
    let seated = Seated::start(d.path()).await;
    let got = seated.view("/plugin/room/dist/main.js", &[]).await;
    assert_eq!(got.status, 200, "{}", got.text());
    assert_eq!(got.bytes, SCRIPT, "the bytes are not the copy's");
    hold_served_headers(&got, "text/javascript; charset=utf-8");
    assert_eq!(got.header("cache-control"), Some("no-store"));
    let csp = got.header("content-security-policy").unwrap_or_default();
    assert!(
        csp.starts_with("default-src 'self' http://green-view.example; connect-src 'none'"),
        "{csp}"
    );
    assert!(
        csp.contains("; frame-ancestors http://industry.example; "),
        "the landing page alone frames the site: {csp}"
    );
    held_to_the_views_crate(&got, "/plugin/room/dist/main.js", d.path(), &[]).await;
    seated.stop().await;
}

/// Only the landing page may frame the files of an annex's view: the header is
/// the same whichever factories the annex is on for, one that everybody may
/// read, one that nobody here may, one that the program does not know, or none,
/// and it names none of them.
#[tokio::test]
async fn the_files_of_a_view_name_the_landing_page_alone() {
    let d = TestDir::new("n5-view-landing-alone");
    copy_in(d.path());
    let wanted = "default-src 'self' http://green-view.example; connect-src 'none'; \
                  frame-ancestors http://industry.example; \
                  form-action 'none'; base-uri 'none'";
    for on in [
        &["acme"][..],
        &["beta"],
        &["unheard-of"],
        &["acme", "beta", "unheard-of"],
        &[],
    ] {
        let mut annexes = fixture("annexes.json");
        annexes["annexes"][0]["factories"] = json!(on);
        let seated = Seated::with(d.path(), &["acme", "beta"], Answer::json(&annexes)).await;
        // Nobody may read beta: endpoint 13 says so.
        let shut = Answer::json(&json!({"reads": "none"}));
        seated.fake.record("GET", "/v1/people/reads/beta", shut);
        for path in [
            "/plugin/room/dist/main.js",
            "/plugin/room/dist/view/index.html",
        ] {
            let got = seated.view(path, &[]).await;
            assert_eq!(got.status, 200, "{on:?} {path}: {}", got.text());
            let said = got.header("content-security-policy");
            assert_eq!(said, Some(wanted), "{on:?} {path}");
            for (name, value) in &got.headers {
                for factory in ["acme", "beta", "unheard-of"] {
                    assert!(!value.contains(factory), "{on:?} {path}: {name}: {value}");
                }
            }
        }
        seated.stop().await;
    }
}

/// The policy of a file of `annex`'s view, by the views crate's own `site` over
/// the copies in `folder`, with `annexes` as endpoint 30's answer.
fn policy_of(folder: &Path, annexes: &Value, annex: &str, with: &[(&str, &str)]) -> String {
    let answer = serde_json::from_value(annexes.clone()).expect("an answer");
    let read = Read::new(answer);
    let request = axum::http::Request::builder().uri("/plugin/room/dist/main.js");
    let request = with.iter().fold(request, |r, (n, v)| r.header(*n, *v));
    let request = request.body(axum::body::Body::empty()).unwrap();
    let copies = Copies::new(folder, &read);
    let got = annex_view::site(&read, &copies, annex, &request, &ancestors());
    assert_eq!(got.status(), 200, "{annexes}");
    let said = got.headers().get_all("content-security-policy");
    let said: Vec<_> = said.iter().map(|v| v.to_str().unwrap()).collect();
    assert_eq!(said.len(), 1, "{said:?}");
    said[0].to_owned()
}

/// The whole policy of a file, whose first words are `first`.
fn whole(first: &str) -> String {
    format!(
        "default-src {first}; connect-src 'none'; \
         frame-ancestors http://industry.example; form-action 'none'; base-uri 'none'"
    )
}

/// The policy of a view's files names the view's own origin as industry says it,
/// scheme and port and all, before the word for WebAssembly. Where industry says
/// none, or what is no plain origin, it has `'self'` alone, and no word more.
#[test]
fn the_files_of_a_view_name_the_view_s_own_origin() {
    const DECLARES: &[u8] =
        br#"{"label":"Room","view_wasm":{"main":{"path":"dist/view/wasm/main.wasm"}},"views":[]}"#;
    for (manifest, wasm) in [(MANIFEST, ""), (DECLARES, " 'wasm-unsafe-eval'")] {
        let d = TestDir::new("n5-view-own-origin");
        copy_in_manifest(d.path(), manifest);
        let said = |origin: Value| {
            let mut annexes = fixture("annexes.json");
            annexes["annexes"][0]["view_origin"] = origin;
            policy_of(d.path(), &annexes, ANNEX, &[])
        };
        for origin in [
            "http://green-view.example",
            "https://green-view.example.org",
            "https://green-view.example.org:8443",
        ] {
            let wanted = whole(&format!("'self' {origin}{wasm}"));
            assert_eq!(said(json!(origin)), wanted);
        }
        let bare = whole(&format!("'self'{wasm}"));
        assert_eq!(said(Value::Null), bare);
        for origin in [
            "",
            "null",
            "*",
            "https:",
            "'unsafe-inline'",
            "http://*.example",
            "http://green-view.example/",
            "http://green-view.example;script-src *",
            "http://green-view.example; script-src *",
            "http://green-view.example http://else.example",
            "http://green-view.example\thttp://else.example",
            "http://green-view.example,http://else.example",
            "http://green-view.example\r\nset-cookie: a=b",
            " http://green-view.example",
        ] {
            assert_eq!(said(json!(origin)), bare, "{origin:?}");
        }
    }
}

/// Of two annexes each view's files name their own origin and never the other's.
#[test]
fn two_annexes_name_each_its_own_origin() {
    let d = TestDir::new("n5-view-two");
    let copy = copy_in(d.path());
    let to = d.path().join("blue/plugin/room");
    for (p, bytes) in FILES {
        let at = to.join(p);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, bytes).unwrap();
    }
    for p in ["tehas-plugin.json", INDEX] {
        std::fs::copy(copy.join("plugin/room").join(p), to.join(p)).unwrap();
    }
    let set = set_body(MANIFEST).replace("\"green\"", "\"blue\"");
    std::fs::write(d.path().join("blue.set.json"), set).unwrap();
    let mut annexes = fixture("annexes.json");
    let mut blue = annexes["annexes"][0].clone();
    blue["name"] = json!("blue");
    blue["view_origin"] = json!("https://blue-view.example:8443");
    annexes["annexes"].as_array_mut().unwrap().push(blue);
    let of = |annex: &str| policy_of(d.path(), &annexes, annex, &[]);
    assert_eq!(of("green"), whole("'self' http://green-view.example"));
    assert_eq!(of("blue"), whole("'self' https://blue-view.example:8443"));
}

/// The origin in the policy is industry's word and nothing of the request: a
/// foreign `Host`, a header of a proxy or an `Origin` changes nothing.
#[tokio::test]
async fn no_header_of_a_request_changes_the_origin_in_the_policy() {
    let d = TestDir::new("n5-view-foreign-host");
    copy_in(d.path());
    let annexes = fixture("annexes.json");
    let wanted = whole("'self' http://green-view.example");
    let seated = Seated::start(d.path()).await;
    let foreign = [
        ("x-forwarded-host", "else.example"),
        ("x-forwarded-proto", "https"),
        ("forwarded", "host=else.example;proto=https"),
        ("origin", "http://else.example"),
        ("x-industry-caller", "192.0.2.1"),
    ];
    for one in foreign.into_iter().chain([("host", "else.example")]) {
        assert_eq!(
            policy_of(d.path(), &annexes, ANNEX, &[one]),
            wanted,
            "{one:?}"
        );
        if one.0 != "host" {
            let got = seated.view("/plugin/room/dist/main.js", &[one]).await;
            let said = got.header("content-security-policy");
            assert_eq!(said, Some(wanted.as_str()), "{one:?}");
        }
    }
    // A `Host` in another writing is the site's still.
    let got = seated
        .get("GREEN-VIEW.example", "/plugin/room/dist/main.js", &[])
        .await;
    assert_eq!(got.status, 200, "{}", got.text());
    let said = got.header("content-security-policy");
    assert_eq!(said, Some(wanted.as_str()));
    seated.stop().await;
}

/// A file asked under its version is kept for good; a page is never
/// kept; and another version is the one 404, never the bytes installed
/// now (#2582).
#[tokio::test]
async fn a_file_under_its_version_is_kept_and_another_version_is_none() {
    let d = TestDir::new("n5-view-version");
    copy_in(d.path());
    let seated = Seated::start(d.path()).await;
    let v = version(MANIFEST);
    let got = seated
        .view(&format!("/_v/{v}/plugin/room/dist/main.js"), &[])
        .await;
    assert_eq!(got.status, 200, "{}", got.text());
    assert_eq!(got.bytes, SCRIPT);
    hold_served_headers(&got, "text/javascript; charset=utf-8");
    assert_eq!(
        got.header("cache-control"),
        Some("public, max-age=31536000, immutable"),
        "a file under its version is kept for good"
    );
    held_to_the_views_crate(
        &got,
        &format!("/_v/{v}/plugin/room/dist/main.js"),
        d.path(),
        &[],
    )
    .await;
    // A page under the version is never kept.
    let page = seated
        .view(&format!("/_v/{v}/plugin/room/dist/view/index.html"), &[])
        .await;
    assert_eq!(page.status, 200);
    assert_eq!(page.header("cache-control"), Some("no-store"));
    held_to_the_views_crate(
        &page,
        &format!("/_v/{v}/plugin/room/dist/view/index.html"),
        d.path(),
        &[],
    )
    .await;
    // Another version is none, and the plain path still serves.
    refused(
        &seated
            .view("/_v/deadbeefdeadbeef/plugin/room/dist/main.js", &[])
            .await,
        "another version",
    );
    seated.stop().await;
}

/// A navigation to a plain path is a 303 to the same path and query
/// under the version, so the view's relative URLs resolve under it.
#[tokio::test]
async fn a_navigation_moves_under_the_version() {
    let d = TestDir::new("n5-view-navigate");
    copy_in(d.path());
    let seated = Seated::start(d.path()).await;
    let v = version(MANIFEST);
    let with = [("sec-fetch-mode", "navigate")];
    let got = seated.view("/plugin/room/dist/main.js?x=1", &with).await;
    assert_eq!(got.status, 303, "{}", got.text());
    assert_eq!(
        got.header("location"),
        Some(&format!("/_v/{v}/plugin/room/dist/main.js?x=1")[..]),
        "the move keeps the path and the query"
    );
    assert_eq!(got.header("cache-control"), Some("no-store"));
    assert_eq!(got.header("set-cookie"), None, "no session is read");
    // And the whole answer, the empty 303 body and all, is the views
    // crate's own word on the same ask, not merely its headers.
    held_to_the_views_crate(&got, "/plugin/room/dist/main.js?x=1", d.path(), &with).await;
    // The same ask with no word of a navigation is the file itself.
    let plain = seated.view("/plugin/room/dist/main.js", &[]).await;
    assert_eq!(plain.status, 200);
    seated.stop().await;
}

/// A byte changed under the vouched index serves nothing: the file is
/// checked against its line in the index at this very read.
#[tokio::test]
async fn a_tampered_byte_is_not_served() {
    let d = TestDir::new("n5-view-tampered");
    let copy = copy_in(d.path());
    let mut bytes = SCRIPT.to_vec();
    bytes[0] ^= 1;
    std::fs::write(copy.join("plugin/room/dist/main.js"), bytes).unwrap();
    let seated = Seated::start(d.path()).await;
    refused(
        &seated.view("/plugin/room/dist/main.js", &[]).await,
        "tampered file",
    );
    seated.stop().await;
}

/// A whole copy as the workshop's user could build it — its own set,
/// index and files agreeing — put where the copy was: the digest the
/// serve checks comes from the set beside the copy, never from the copy
/// (#2528).
#[tokio::test]
async fn a_forged_copy_that_agrees_with_itself_is_not_served() {
    let d = TestDir::new("n5-view-forged");
    let copy = copy_in(d.path());
    std::fs::write(copy.join("plugin/room/dist/main.js"), b"alert(1);\n").unwrap();
    // The index and the set inside are written again over the files as
    // they now are: the copy agrees with itself. The set beside it,
    // which the workshop's user cannot write, still names the old index.
    let room = copy.join("plugin/room");
    let forged: String = FILES
        .iter()
        .map(|(p, _)| format!("{}  {p}\n", hex(&std::fs::read(room.join(p)).unwrap())))
        .collect();
    std::fs::write(room.join(INDEX), &forged).unwrap();
    let set = json!({
        "annex": ANNEX,
        "tag": PINNED,
        "annex_release": "1.1",
        "plugins": [{"name": PLUGIN, "package_sha256": hex(forged.as_bytes())}],
    });
    std::fs::write(copy.join(SET_INSIDE), set.to_string()).unwrap();
    let seated = Seated::start(d.path()).await;
    refused(
        &seated.view("/plugin/room/dist/main.js", &[]).await,
        "forged copy",
    );
    refused(
        &seated.view("/plugin/room/tehas-plugin.json", &[]).await,
        "forged copy",
    );
    seated.stop().await;
}

/// A copy whose set beside it names another tag than the one the answer
/// pins now serves nothing, so a copy of a release the pin moved away
/// from is never served, even one a clear missed (#2528).
#[tokio::test]
async fn a_copy_whose_set_names_another_tag_is_not_served() {
    let d = TestDir::new("n5-view-moved");
    copy_in(d.path());
    let beside = d.path().join(format!("{ANNEX}.set.json"));
    let seated = Seated::start(d.path()).await;
    for other in [json!("v1.1.0-beta.1"), json!(""), Value::Null] {
        let mut set: Value = serde_json::from_str(&set_body(MANIFEST)).unwrap();
        set["tag"] = other.clone();
        std::fs::write(&beside, set.to_string()).unwrap();
        refused(
            &seated.view("/plugin/room/dist/main.js", &[]).await,
            &format!("a set of {other}"),
        );
    }
    seated.stop().await;
}

/// A copy with no set beside it, or a set beside it that is a link or a
/// folder, serves nothing: its own set is never enough (#2528).
#[tokio::test]
async fn a_copy_with_no_set_beside_it_is_not_served() {
    let d = TestDir::new("n5-view-alone");
    let copy = copy_in(d.path());
    std::fs::remove_file(d.path().join(format!("{ANNEX}.set.json"))).unwrap();
    let seated = Seated::start(d.path()).await;
    refused(
        &seated.view("/plugin/room/dist/main.js", &[]).await,
        "no set beside",
    );
    let elsewhere = d.path().join("elsewhere.json");
    std::fs::write(&elsewhere, set_body(MANIFEST)).unwrap();
    std::os::unix::fs::symlink(&elsewhere, d.path().join(format!("{ANNEX}.set.json"))).unwrap();
    refused(
        &seated.view("/plugin/room/dist/main.js", &[]).await,
        "a linked set",
    );
    std::fs::remove_file(d.path().join(format!("{ANNEX}.set.json"))).unwrap();
    std::fs::create_dir(d.path().join(format!("{ANNEX}.set.json"))).unwrap();
    refused(
        &seated.view("/plugin/room/dist/main.js", &[]).await,
        "a folder where the set is",
    );
    drop(copy);
    seated.stop().await;
}

/// An index that is not the vouched one serves nothing, whatever the
/// path asks: the package digest in the set is the index's sha256 at
/// this read, and no line is trusted from an index that is not that one.
#[tokio::test]
async fn an_index_that_is_not_the_vouched_one_serves_nothing() {
    let d = TestDir::new("n5-view-index");
    let copy = copy_in(d.path());
    let at = copy.join("plugin/room").join(INDEX);
    let mut index = std::fs::read(&at).unwrap();
    index.extend_from_slice(format!("{}  stray.js\n", hex(b"stray")).as_bytes());
    std::fs::write(&at, index).unwrap();
    let seated = Seated::start(d.path()).await;
    refused(
        &seated.view("/plugin/room/stray.js", &[]).await,
        "index changed",
    );
    refused(
        &seated.view("/plugin/room/dist/main.js", &[]).await,
        "index changed",
    );
    seated.stop().await;
}

/// A path the index does not name is none, and so is every shape that
/// is no file of a plugin: the plugin's own index, an empty tail, the
/// copy's set inside it, another plugin, a path without the plugin
/// head.
#[tokio::test]
async fn a_path_not_in_the_index_is_not_served() {
    let d = TestDir::new("n5-view-unlisted");
    copy_in(d.path());
    let seated = Seated::start(d.path()).await;
    for path in [
        "/plugin/room/stray.js",
        "/plugin/room/tehas-package.sha256",
        "/plugin/room/",
        "/plugin/room",
        "/plugin/",
        "/",
        "/vouched.json",
        "/plugin/other/dist/main.js",
        "/dist/main.js",
    ] {
        refused(&seated.view(path, &[]).await, path);
    }
    seated.stop().await;
}

/// No link is followed anywhere on the way: not the folder of the
/// copies, not the copy, not a folder on the way, not the file. Each is
/// looked at without following it, a folder must be a folder and the
/// file a regular file, and anything else is the one 404 (the `Vouched`
/// doc, held by its supplier). Every leg points its link at a whole
/// vouched tree placed so that following it would serve: a leg whose
/// target was unreachable either way would answer the 404 with the
/// check removed too, and hold nothing.
#[tokio::test]
async fn no_link_is_followed_anywhere_on_the_way() {
    // The file a link to bytes that are all vouched: still none.
    let d = TestDir::new("n5-view-link-file");
    let copy = copy_in(d.path());
    std::fs::rename(
        copy.join("plugin/room/dist/main.js"),
        d.path().join("elsewhere.js"),
    )
    .unwrap();
    std::os::unix::fs::symlink(
        d.path().join("elsewhere.js"),
        copy.join("plugin/room/dist/main.js"),
    )
    .unwrap();
    let seated = Seated::start(d.path()).await;
    refused(
        &seated.view("/plugin/room/dist/main.js", &[]).await,
        "a linked file",
    );
    seated.stop().await;

    // A folder on the way a link to the vouched one: followed, the
    // whole way under it resolves and the file would serve.
    let d = TestDir::new("n5-view-link-folder");
    let real = TestDir::new("n5-view-link-folder-real");
    let room = real.path().join("room");
    std::fs::create_dir_all(&room).unwrap();
    for (p, bytes) in FILES {
        let at = room.join(p);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, bytes).unwrap();
    }
    std::fs::write(room.join("tehas-plugin.json"), MANIFEST).unwrap();
    std::fs::write(room.join(INDEX), index_body(MANIFEST)).unwrap();
    let copy = d.path().join(ANNEX);
    std::fs::create_dir_all(&copy).unwrap();
    std::fs::write(
        d.path().join(format!("{ANNEX}.set.json")),
        set_body(MANIFEST),
    )
    .unwrap();
    std::os::unix::fs::symlink(real.path(), copy.join("plugin")).unwrap();
    let seated = Seated::start(d.path()).await;
    refused(
        &seated.view("/plugin/room/dist/main.js", &[]).await,
        "a linked folder",
    );
    seated.stop().await;

    // The copy itself a link to a whole vouched tree: still none.
    let d = TestDir::new("n5-view-link-copy");
    let real = TestDir::new("n5-view-link-copy-real");
    copy_in(real.path());
    std::fs::write(
        d.path().join(format!("{ANNEX}.set.json")),
        set_body(MANIFEST),
    )
    .unwrap();
    std::os::unix::fs::symlink(real.path().join(ANNEX), d.path().join(ANNEX)).unwrap();
    let seated = Seated::start(d.path()).await;
    refused(
        &seated.view("/plugin/room/dist/main.js", &[]).await,
        "a linked copy",
    );
    seated.stop().await;

    // The folder of the copies itself a link, to a folder that holds a
    // whole copy with its set beside it: followed, the file and its set
    // would both serve; the folder is a link, so nothing under it is.
    let d = TestDir::new("n5-view-link-copies");
    let real = TestDir::new("n5-view-link-copies-real");
    copy_in(real.path());
    let link = d.path().join("copies");
    std::os::unix::fs::symlink(real.path(), &link).unwrap();
    let seated = Seated::start(&link).await;
    refused(
        &seated.view("/plugin/room/dist/main.js", &[]).await,
        "a linked folder of the copies",
    );
    seated.stop().await;
}

/// A path that hides a part is refused by the listener, before any site is
/// asked: with an escaped slash, dot or percent, or a part that is `.` or `..`,
/// it is a 400 here as on every other site, and the views are not asked. A path
/// that is plain to that rule and still no file's path is the views' own
/// refusal: a backslash, an empty part or an encoded `m` never reaches the disk
/// unchecked, and each is answered with the one 404.
#[tokio::test]
async fn a_path_that_hides_or_climbs_is_refused_before_the_views_are_asked() {
    let d = TestDir::new("n5-view-traversal");
    copy_in(d.path());
    let seated = Seated::start(d.path()).await;
    // The listener's own rule, with its own answer.
    for path in [
        "/plugin/room/../room/dist/main.js",
        "/plugin/room/./dist/main.js",
        "/plugin/room/%2e%2e/room/dist/main.js",
        "/plugin/room/%2E%2E/room/dist/main.js",
        "/plugin/room/dist%2fmain.js",
        "/plugin/room%2F..%2Fwall/dist/main.js",
        "/plugin/../green.set.json",
        "/plugin/room/%25zz",
    ] {
        let got = seated.view(path, &[]).await;
        hold_problem(
            &got.line(),
            400,
            "bad-request",
            "the path is not a plain one",
        );
    }
    // The views' own refusal, for what is plain to the listener and
    // still no path of a copy.
    for path in [
        "/plugin/room/dist\\main.js",
        "/plugin/room//dist/main.js",
        "/plugin/room/dist/%6dain.js",
        "/plugin/room/dist/%zzmain.js",
    ] {
        refused(&seated.view(path, &[]).await, path);
    }
    seated.stop().await;
}

/// An annex the answer does not serve, pins none, or does not name at
/// all serves nothing: the site exists in `hello` alone is not enough,
/// the answer's `served` and `pinned` are what serves (and the copy on
/// the disk cannot say otherwise).
#[tokio::test]
async fn an_annex_not_served_or_unpinned_serves_nothing() {
    let d = TestDir::new("n5-view-off");
    copy_in(d.path());
    let seated = Seated::start(d.path()).await;
    /// One way to bend the fixture's answer, and its name. Each case
    /// bends a fresh copy of the fixture, so a case shows its own bend
    /// and not the ones before it.
    type Edit = fn(&mut Value);
    let edits: [(&str, Edit); 3] = [
        ("off", |a| a["annexes"][0]["served"] = json!(false)),
        ("no pin", |a| a["annexes"][0]["pinned"] = Value::Null),
        ("no annex at all", |a| a["annexes"] = json!([])),
    ];
    for (why, edit) in edits {
        let mut answer = fixture("annexes.json");
        edit(&mut answer);
        seated
            .fake
            .record("GET", "/v1/annexes", Answer::json(&answer));
        refused(
            &seated.view("/plugin/room/dist/main.js", &[]).await,
            &format!("the annex is {why}"),
        );
    }
    seated.stop().await;
}

/// The pin is read when it is asked: an endpoint 30 that stops
/// answering is a pin that cannot be read, and the site serves nothing
/// from what it pinned last — while the people's pages go on drawing,
/// without a frame to draw (the design's 2.6, rule 4).
#[tokio::test]
async fn a_pin_that_cannot_be_read_serves_nothing_and_stops_no_page() {
    let d = TestDir::new("n5-view-quiet");
    copy_in(d.path());
    let seated = Seated::start(d.path()).await;
    let cookie = seated.sign_in("good").await;
    seated.fake.record(
        "GET",
        "/v1/annexes",
        Answer::bytes(500, "text/plain", "down"),
    );
    refused(
        &seated.view("/plugin/room/dist/main.js", &[]).await,
        "an unreadable pin",
    );
    let page = seated.get(LANDING, "/", &[("cookie", &cookie)]).await;
    assert_eq!(page.status, 200, "a page is never stopped: {}", page.text());
    assert!(
        !page.text().contains("tehas-plugin-view"),
        "a page of an unreadable pin frames nothing"
    );
    seated.stop().await;
}

/// The pin is read at every ask, not kept from the first one: the same
/// ask of the same file answers as the endpoint's answer of the moment
/// says. The pair that pins this down is the move itself — serve, bend
/// the answer, ask the very same thing again — which no reading that
/// memoized its first answer of the process survives in either
/// direction.
#[tokio::test]
async fn the_pin_moves_when_the_answer_moves() {
    async fn ask(seated: &Seated, v: &str) -> Got {
        seated
            .view(&format!("/_v/{v}/plugin/room/dist/main.js"), &[])
            .await
    }
    let d = TestDir::new("n5-view-pin-moves");
    copy_in(d.path());
    let seated = Seated::start(d.path()).await;
    let v = version(MANIFEST);
    // The answer of the start pins the tag the copy is vouched at: the
    // versioned file serves.
    let got = ask(&seated, &v).await;
    assert_eq!(
        got.status,
        200,
        "the pin of the start serves: {}",
        got.text()
    );
    // The registry moves the pin away: the very same ask serves
    // nothing, whatever the first answer was.
    let mut moved = fixture("annexes.json");
    moved["annexes"][0]["pinned"] = json!("v9.9.9");
    seated
        .fake
        .record("GET", "/v1/annexes", Answer::json(&moved));
    refused(&ask(&seated, &v).await, "the pin moved away");
    // And back again: a reading that kept the first answer of the
    // process, or the last one it refused, answers wrong here.
    seated
        .fake
        .record("GET", "/v1/annexes", Answer::json(&fixture("annexes.json")));
    let back = ask(&seated, &v).await;
    assert_eq!(
        back.status,
        200,
        "the pin came back and the ask does not see it: {}",
        back.text()
    );
    seated.stop().await;
}

/// Only `GET` is answered: every other method of the site is the one
/// 404, with the one body and no cookie.
#[tokio::test]
async fn only_get_is_answered() {
    let d = TestDir::new("n5-view-method");
    copy_in(d.path());
    let seated = Seated::start(d.path()).await;
    for m in ["POST", "PUT", "DELETE"] {
        refused(
            &seated
                .ask(VIEW_HOST, m, "/plugin/room/dist/main.js", &[])
                .await,
            m,
        );
    }
    // A `HEAD` carries no body by the protocol itself, so its refusal
    // is held to its shape alone: the 404, its type, no cookie.
    let head = seated
        .ask(VIEW_HOST, "HEAD", "/plugin/room/dist/main.js", &[])
        .await;
    assert_eq!(head.status, 404, "HEAD: {}", head.status);
    assert_eq!(
        head.header("content-type"),
        Some("text/plain; charset=utf-8")
    );
    assert_eq!(head.header("set-cookie"), None);
    seated.stop().await;
}

/// A type not in the served list is not served, whatever the index
/// vouches for it: the extension decides, and nothing else.
#[tokio::test]
async fn a_type_not_listed_is_not_served() {
    let d = TestDir::new("n5-view-kind");
    let copy = copy_in(d.path());
    let room = copy.join("plugin/room");
    std::fs::write(room.join("dist/run.sh"), b"echo").unwrap();
    let mut index = index_body(MANIFEST);
    index.push_str(&format!("{}  dist/run.sh\n", hex(b"echo")));
    std::fs::write(room.join(INDEX), &index).unwrap();
    let set = json!({
        "annex": ANNEX,
        "tag": PINNED,
        "annex_release": "1.1",
        "plugins": [{"name": PLUGIN, "package_sha256": hex(index.as_bytes())}],
    });
    std::fs::write(copy.join(SET_INSIDE), set.to_string()).unwrap();
    std::fs::write(d.path().join(format!("{ANNEX}.set.json")), set.to_string()).unwrap();
    let seated = Seated::start(d.path()).await;
    refused(
        &seated.view("/plugin/room/dist/run.sh", &[]).await,
        "no type",
    );
    assert_eq!(
        seated.view("/plugin/room/dist/main.js", &[]).await.status,
        200,
        "a listed type still serves beside it"
    );
    seated.stop().await;
}

/// The view site reads no session and sets no cookie: a file comes to
/// nobody as it comes to a person, the sign-in's own paths of the site
/// are nobody's pages, and no hand-off is asked on the way.
#[tokio::test]
async fn the_view_site_reads_no_session_and_sets_no_cookie() {
    let d = TestDir::new("n5-view-nosession");
    copy_in(d.path());
    let seated = Seated::start(d.path()).await;
    let got = seated.view("/plugin/room/dist/main.js", &[]).await;
    assert_eq!(got.status, 200, "the site is open to all: {}", got.text());
    assert_eq!(got.header("set-cookie"), None, "no cookie is set");
    // The sign-in family is the landing's, not the view site's: it is
    // not mounted here, and the site answers it as every other path.
    refused(
        &seated.view("/auth/signin", &[]).await,
        "the site is no sign-in's",
    );
    seated.stop().await;
}

/// The addresses of industry's public routes are no more on a view site than
/// any other: each has the views' own 404, whatever
/// the method and whoever asks, and industry hears of none.
#[tokio::test]
async fn the_view_site_passes_nothing_on_to_industry() {
    let d = TestDir::new("y5-view-public");
    copy_in(d.path());
    let seated = Seated::start(d.path()).await;
    let paths = [
        "/host/bridge.json",
        "/host/ticket/42",
        "/api/acme/messages",
        "/api/acme/messages/1",
        "/annex/green/who",
    ];
    let methods = ["GET", "HEAD", "POST", "PUT", "DELETE"];
    for method in methods {
        for path in paths {
            let answer = Answer::json(&json!({"from": "industry"}));
            let public = format!("/v1/public{path}");
            seated.fake.record(method, &public, answer);
        }
    }
    let cookie = seated.sign_in("good").await;
    for method in methods {
        for path in paths {
            let named = [
                ("cookie", cookie.as_str()),
                ("x-industry-login", "person-2"),
            ];
            for with in [&[][..], &named[..]] {
                let got = seated.ask(VIEW_HOST, method, path, with).await;
                let what = format!("{method} {path} {with:?}");
                // The answer to a `HEAD` has no body.
                if method == "HEAD" {
                    assert_eq!((got.status, got.text().as_str()), (404, ""), "{what}");
                } else {
                    refused(&got, &what);
                }
            }
        }
    }
    let passed = seated.fake.requests();
    let passed = passed.iter().filter(|c| c.path.starts_with("/v1/public"));
    assert_eq!(passed.count(), 0);
    // The factory's own site of the same program passes its bridge on.
    let got = seated.get("acme.example", "/host/bridge.json", &[]).await;
    assert_eq!(
        (got.status, got.text().as_str()),
        (200, r#"{"from":"industry"}"#)
    );
    seated.stop().await;
}

/// The bar of a signed-in page frames the views of the vouched copy:
/// the element the pages draw, its name, its label, and its address on
/// the annex's view site — the same views, from the same copy and the
/// same endpoint-30 answer, that the views crate's own keeper reads.
/// The page's policy names the versioned path beside it.
#[tokio::test]
async fn the_signed_in_bar_frames_the_vouched_views() {
    let d = TestDir::new("n5-view-bar");
    copy_in_manifest(d.path(), MANIFEST_TWO);
    let seated = Seated::start(d.path()).await;
    let cookie = seated.sign_in("good").await;
    let got = seated.get(LANDING, "/", &[("cookie", &cookie)]).await;
    assert_eq!(got.status, 200, "{}", got.text());
    let body = got.text();
    // What the views crate renders of the same inputs: the plugin's
    // two views, their labels, their version, and their addresses.
    let read = read_fixture();
    let copies = Copies::new(d.path(), &read);
    let views = Kept::default().plugin_views(&read, &copies);
    assert_eq!(views.len(), 2, "the copy holds two views: {views:?}");
    let by_id = |id: &str| {
        views
            .iter()
            .find(|v| v.id == id)
            .unwrap_or_else(|| panic!("no view {id}: {views:?}"))
    };
    let main = by_id("main");
    let second = by_id("second");
    assert_eq!(main.plugin, PLUGIN);
    assert_eq!(main.label, "Room");
    assert_eq!(main.version, version(MANIFEST_TWO));
    assert_eq!(main.origin, "http://green-view.example");
    assert_eq!(
        main.src(),
        format!(
            "http://green-view.example/_v/{}/plugin/room/dist/view/index.html",
            main.version
        )
    );
    let main_src = main.src();
    let second_src = second.src();
    // Two views of one plugin are named by their ids, so a person can
    // tell the frames apart.
    assert!(
        body.contains(&format!(
            "<span class=\"shell-nav-framed\"><tehas-plugin-view class=\"shell-nav-view\" name=\"room\" src=\"{main_src}\" \
             data-annex=\"{}\" view=\"main\" theme=\"beesknees26\" locale=\"en\" \
             aria-label=\"Room · main from green\"></tehas-plugin-view>\
             <small class=\"shell-nav-of\">from green</small></span>",
            main.annex
        )),
        "the bar does not name the main view by its id: {body}"
    );
    assert!(
        body.contains(&format!(
            "<span class=\"shell-nav-framed\"><tehas-plugin-view class=\"shell-nav-view\" name=\"room\" src=\"{second_src}\" \
             data-annex=\"{}\" view=\"second\" theme=\"beesknees26\" locale=\"en\" \
             aria-label=\"Room · second from green\"></tehas-plugin-view>\
             <small class=\"shell-nav-of\">from green</small></span>",
            second.annex
        )),
        "the bar does not name the second view by its id: {body}"
    );
    // The bar keeps the views' numbers, not their ids: the second view
    // carries the smaller number (2 before 5) though its id sorts
    // after main's, so an id-sorted bar fails here.
    let at_main = body.find(&format!("src=\"{main_src}\""));
    let at_second = body.find(&format!("src=\"{second_src}\""));
    assert!(
        at_main.is_some() && at_second.is_some(),
        "a frame is missing from the bar: {body}"
    );
    assert!(
        at_second < at_main,
        "the bar sorted by something but the numbers: main at {at_main:?}, second at {at_second:?}"
    );
    // The policy names the versioned path, version and all: a policy
    // naming another version would not hold here.
    let csp = got.header("content-security-policy").unwrap_or_default();
    assert!(
        csp.contains(&format!(
            "frame-src http://green-view.example/_v/{}/plugin/{PLUGIN}/",
            main.version
        )),
        "the policy does not name the versioned framed path: {csp}"
    );
    // A room page is a page of the bar too.
    let room = seated.get(LANDING, "/room", &[("cookie", &cookie)]).await;
    assert!(
        room.text().contains("tehas-plugin-view"),
        "the room's bar frames it as the landing's does"
    );
    seated.stop().await;
}

/// What an annex's own list puts in the menu is drawn as text and as a link of the
/// landing site, on a page of each site; an answer without the field draws the
/// same page as an empty one.
#[tokio::test]
async fn the_menu_has_the_views_of_the_annexes_own_lists() {
    let d = TestDir::new("n5-view-menu");
    let page = async |menu: Option<Value>| {
        let mut annexes = fixture("annexes.json");
        if let Some(menu) = menu {
            annexes["annexes"][0]["menu"] = menu;
        }
        let seated = Seated::with(d.path(), &["acme"], Answer::json(&annexes)).await;
        let cookie = seated.sign_in("good").await;
        let got = seated.get(LANDING, "/room", &[("cookie", &cookie)]).await;
        seated.stop().await;
        assert_eq!(got.status, 200, "{}", got.text());
        let menu = got.text();
        let menu = menu.lines().filter(|l| l.contains("shell-nav-btn"));
        menu.map(|l| l.trim().to_owned()).collect::<Vec<_>>()
    };
    let with = page(Some(json!([
        {"id": "a", "title": "Memos & <b>more</b>", "order": 1, "path": "/memo/{factory}?a=\"b"},
        {"id": "b", "title": "Off", "order": 2, "path": "//elsewhere.example"},
    ])))
    .await;
    let link = "<a class=\"shell-nav-btn\" href=\"/memo/acme?a=&quot;b\">\
                Memos &amp; &lt;b&gt;more&lt;/b&gt; \
                <small class=\"shell-nav-of\">from green</small></a>";
    assert_eq!(with[1], link);
    let without = page(None).await;
    assert_eq!((&with[..1], &with[2..]), without.split_at(1));
    assert_eq!(page(Some(json!([]))).await, without);
}

/// The landing page links the page an annex has for people beside each factory the
/// annex is on for and the person may read. An annex that says it has none has no
/// link, and neither has one whose address leads elsewhere.
#[tokio::test]
async fn the_landing_page_links_an_annex_s_page_for_who_may_read_the_factory() {
    let d = TestDir::new("landing-annex-page");
    let of = |annexes: &[(&str, Option<&str>)]| {
        let annex = |(name, page): &(&str, Option<&str>)| {
            let mut one = fixture("annexes.json")["annexes"][0].take();
            one["name"] = json!(name);
            one["origin"] = json!(format!("http://{name}.example"));
            one["factories"] = json!(["acme-web", "acme-api"]);
            if let Some(page) = page {
                one["page"] = json!(page);
            }
            one
        };
        Answer::json(&json!({"annexes": annexes.iter().map(annex).collect::<Vec<_>>()}))
    };
    let page = Some("/f/{factory}/");
    let link = |label: &str, factory: &str| {
        let to = format!("http://{}.example/f/{factory}/", label.to_lowercase());
        format!("<a href=\"{to}\" target=\"_blank\" rel=\"noopener\">{label} ↗</a>")
    };
    let seated = Seated::with(d.path(), &["acme-web", "acme-api"], of(&[])).await;
    let cookie = seated.sign_in("good").await;
    let links = async || {
        let got = seated.get(LANDING, "/", &[("cookie", &cookie)]).await;
        assert_eq!(got.status, 200, "{}", got.text());
        let all = got.text();
        let all = all.split("<a ").skip(1).filter_map(|a| {
            let whole = format!("<a {}</a>", a.split_once("</a>")?.0);
            (whole.contains("↗") && whole.contains(".example/")).then_some(whole)
        });
        let annexes = all.filter(|a| !a.contains("dashboard"));
        annexes.collect::<Vec<_>>()
    };
    assert_eq!(links().await, [""; 0]);
    let says = |annexes: &[(&str, Option<&str>)]| {
        seated.fake.record("GET", "/v1/annexes", of(annexes));
    };
    says(&[("memo", page), ("green", None), ("plans", page)]);
    let both = |f: &str| [link("Memo", f), link("Plans", f)];
    let shown: BTreeSet<_> = links().await.into_iter().collect();
    let should: BTreeSet<_> = [both("acme-web"), both("acme-api")]
        .concat()
        .into_iter()
        .collect();
    assert_eq!(shown, should);

    // What industry gives the person has the one factory alone.
    let known = json!({"factories": ["acme-web"], "repos": {}, "endpoints": []});
    seated.fake.record("GET", "/v1/known", Answer::json(&known));
    assert_eq!(links().await, both("acme-web"));

    for elsewhere in ["//x.example/", "x", "@x.example/", "/\\x", "/a\u{202e}b"] {
        says(&[("memo", Some(elsewhere)), ("plans", page)]);
        assert_eq!(links().await, [link("Plans", "acme-web")], "{elsewhere:?}");
    }
    // An address that is none of the web's.
    let mut script = fixture("annexes.json");
    script["annexes"][0]["origin"] = json!("javascript://memo.example");
    script["annexes"][0]["factories"] = json!(["acme-web"]);
    script["annexes"][0]["page"] = json!(page);
    let script = Answer::json(&script);
    seated.fake.record("GET", "/v1/annexes", script);
    assert_eq!(links().await, [""; 0]);
    seated.stop().await;
}

/// Nobody gets no frames: the bar of a page for nobody is the core's
/// alone, and a person's own page is the one that frames.
#[tokio::test]
async fn the_bar_draws_no_frames_for_nobody() {
    let d = TestDir::new("n5-view-bar-nobody");
    copy_in(d.path());
    let seated = Seated::start(d.path()).await;
    let got = seated.get(LANDING, "/", &[]).await;
    assert_eq!(got.status, 200, "{}", got.text());
    assert!(
        !got.text().contains("tehas-plugin-view"),
        "a bar for nobody frames nothing: {}",
        got.text()
    );
    seated.stop().await;
}

/// An address has 160 files of views on their way, and one that nobody reads keeps
/// its place. Another address and the pages of the other sites have theirs.
#[tokio::test]
async fn a_view_file_that_nobody_reads_keeps_its_place() {
    super::many_files();
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let d = TestDir::new("h1-files");
    // A large file its index vouches for: the manifest, with room after it.
    let large = [MANIFEST, &vec![b' '; 1 << 20]].concat();
    copy_in_manifest(d.path(), large.leak());
    let seated = Seated::start(d.path()).await;
    let open = async |address: &str| {
        let at = ("127.0.0.1", seated.port);
        let mut s = tokio::net::TcpStream::connect(at).await.expect("up");
        let path = format!("/plugin/{PLUGIN}/tehas-plugin.json");
        let ask = format!(
            "GET {path} HTTP/1.1\r\nHost: {VIEW_HOST}\r\nx-industry-caller: {address}\r\nx-industry-caller-word: {}\r\n\r\n",
            super::WORD
        );
        s.write_all(ask.as_bytes()).await.expect("it writes");
        let mut head = [0; 12];
        s.read_exact(&mut head).await.expect("it answers");
        (s, String::from_utf8_lossy(&head[9..]).into_owned())
    };
    let one = "192.0.2.1";
    let mut held = Vec::new();
    for n in 0..160 {
        let (s, status) = open(one).await;
        assert_eq!(status, "200", "{n}");
        held.push(s);
    }
    assert_eq!(open(one).await.1, "429");
    assert_eq!(open("192.0.2.2").await.1, "200");
    let page = seated.get(LANDING, "/factory/acme", &[]).await;
    assert_eq!(page.status, 200, "{}", page.text());
    held.pop();
    for _ in 0..200 {
        if open(one).await.1 == "200" {
            drop(held);
            return seated.stop().await;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("no place came free");
}

/// A file takes the answer of a question that is under way, but not of one that
/// began a second ago: the pin may have changed since.
#[tokio::test]
async fn a_file_joins_no_old_question() {
    use std::time::Duration;
    let d = TestDir::new("h1-old-question");
    copy_in(d.path());
    let seated = Seated::start(d.path()).await;
    let path = format!("/plugin/{PLUGIN}/tehas-plugin.json");
    let file = || seated.get(VIEW_HOST, &path, &[]);
    let reads = || {
        let calls = seated.fake.requests().into_iter();
        calls.filter(|call| call.path == "/v1/annexes").count()
    };
    let mut before_it = fixture("annexes.json");
    before_it["annexes"][0]["pinned"] = json!("v9.9.9");
    let slow = Answer::json(&before_it).after(Duration::from_secs(3));
    seated.fake.record("GET", "/v1/annexes", slow);
    let asked = reads();
    let soon = async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        file().await
    };
    let later = async {
        tokio::time::sleep(Duration::from_millis(1300)).await;
        assert_eq!(reads() - asked, 1, "the second file asked too");
        let now = Answer::json(&fixture("annexes.json"));
        seated.fake.record("GET", "/v1/annexes", now);
        file().await
    };
    let (first, soon, later) = tokio::join!(file(), soon, later);
    assert_eq!([first.status, soon.status, later.status], [404, 404, 200]);
    seated.stop().await;
}

/// Thirty people, each at an address of their own, open a view at one moment with
/// nothing kept, as a browser asks for a built one: its page, and then its scripts
/// in waves. Every file comes, also when industry is slow to say what the views
/// are, and it is asked once for all who ask at one time.
#[tokio::test]
async fn a_team_opens_a_view_at_one_moment() {
    super::many_files();
    use std::time::Duration;
    let d = TestDir::new("h1-team");
    copy_in(d.path());
    let seated = Seated::start(d.path()).await;
    let path = format!("/plugin/{PLUGIN}/tehas-plugin.json");
    let path = path.as_str();
    let reads = || {
        let calls = seated.fake.requests().into_iter();
        calls.filter(|call| call.path == "/v1/annexes").count()
    };
    for slow in [2, 100] {
        let annexes = Answer::json(&fixture("annexes.json")).after(Duration::from_millis(slow));
        seated.fake.record("GET", "/v1/annexes", annexes);
        let before = reads();
        let person = async |n: usize| {
            let from = format!("192.0.2.{n}");
            let mut refused = 0;
            for wave in [1, 11, 1, 28, 3] {
                tokio::time::sleep(Duration::from_millis(30)).await;
                let with = super::from_proxy(&from);
                let files = (0..wave).map(|_| seated.get(VIEW_HOST, path, &with));
                let got = futures_util::future::join_all(files).await;
                refused += got.iter().filter(|got| got.status != 200).count();
            }
            refused
        };
        let team = futures_util::future::join_all((1..=30).map(person)).await;
        assert_eq!(team, [0; 30], "{slow} ms");
        let asked = reads() - before;
        assert!(asked < 30 * 44 / 4, "{asked} questions for 1320 files");
    }
    seated.stop().await;
}
