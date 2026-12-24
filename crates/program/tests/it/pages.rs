//! N3a: the pages that read the endpoints the inside client carries,
//! answering through the people's listener. The cases of the route
//! snapshots for the unit's seven paths — the landing page, the room,
//! `usage.json`, the live streams, a factory's page, its usage file and
//! its stream — pass over the recording fake industry of N2a at
//! `ui.sock`, with its answers made from the pages tests' own fixtures,
//! and the frozen words are held to what the pages crate renders of
//! those same fixtures (the shape of the sessions test: `run_with`, a
//! fake provider, raw HTTP with the `Host` and the cookies as Caddy
//! writes them). A page that wants a person answers the sign-in and the
//! hand-off for nobody, and the person's own words for the person.

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, Ordering};

use serde_json::{Value, json};
use tehas_interface_auth::{COOKIE, Exchange, Framed, NONCE, Person, Secret, Told, callback, form};
use tehas_interface_fake_industry::{Answer, FakeIndustry, Frame};
use tehas_interface_model::usage::{Book, Usage};
use tehas_interface_pages::{pages, usage};
use tehas_interface_program::sessions::Mount;
use tehas_interface_program::{Error, run_with};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpSocket, TcpStream};
use tokio::sync::oneshot;

use super::{Answer as Line, hello, own_port, unmarked, wait_for};

/// The time the clock keeps: a fixed second, so a drawn page says the
/// same words twice and the frozen readings hold.
const NOW: i64 = 1_800_000_000;
/// The landing's host, the chat's, the factory and its host site, as the
/// release's `hello` names them.
const LANDING: &str = "industry.example";
/// The factory the fixtures speak of, and one that is no factory.
const FACTORY: &str = "acme-web";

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

/// The fixture as the pages tests keep it: the status document, the
/// gateway's `usage --json`, the line's record. The frozen readings of
/// this file are made of the same bytes the pages crate's own tests are
/// drawn from.
fn fixture(name: &str) -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../pages/tests/fixtures/");
    let text = std::fs::read_to_string(format!("{path}{name}"))
        .unwrap_or_else(|e| panic!("no fixture {name}: {e}"));
    serde_json::from_str(&text).expect("the fixture is JSON")
}

/// The `hello` of a whole release at `port`, whose `factories` have a chat
/// and milestones.
fn hello_at(port: u16, factories: &[&str]) -> Value {
    let mut hello = hello(&format!("127.0.0.1:{port}"));
    hello["factories"] = json!(factories);
    hello["milestones"] = json!(factories);
    hello
}

/// What the gate's `live --json` writes for the second after the usage
/// fixture's moment: the same requests in flight, no seconds yet.
fn live_line() -> String {
    json!({
        "at": "2026-11-01T12:00:08Z",
        "live_at": "2026-11-01T12:00:05Z",
        "in_flight": fixture("usage.json")["in_flight"],
        "seconds": null,
    })
    .to_string()
}

/// The program, seated like the sessions tests are: `run_with` over a
/// recording fake industry that has been shown its `hello` and every
/// read the unit's pages ask for, and over the test's own provider and
/// clock.
struct Seated {
    port: u16,
    _held: TcpSocket,
    fake: FakeIndustry,
    stop: Option<oneshot::Sender<()>>,
    life: Option<tokio::task::JoinHandle<Result<(), Error>>>,
}

impl Seated {
    /// Start with every read the unit makes answered from the fixtures:
    /// the status, the known factories, the gateway's numbers, an empty
    /// activity, and the line's rows.
    async fn start() -> Seated {
        Seated::with(&[FACTORY]).await
    }

    /// The same, with `factories` for the ones with a chat and milestones.
    /// The known ones are always [`FACTORY`] and `acme-api`.
    async fn with(factories: &[&str]) -> Seated {
        for _ in 0..3 {
            let (port, held) = own_port();
            let fake = FakeIndustry::start().await.expect("no fake ui.sock");
            fake.record("GET", "/v1/hello", Answer::json(&hello_at(port, factories)));
            fake.record("GET", "/v1/status", Answer::json(&fixture("status.json")));
            // Everybody may read them, so a page's bar names them.
            for factory in factories {
                let reads = format!("/v1/people/reads/{factory}");
                fake.record("GET", &reads, Answer::json(&json!({"reads": "yes"})));
            }
            fake.record(
                "GET",
                "/v1/known",
                Answer::json(&json!({
                    "factories": [FACTORY, "acme-api"],
                    "repos": {},
                    "endpoints": [],
                })),
            );
            fake.record("GET", "/v1/usage", Answer::json(&fixture("usage.json")));
            fake.record("GET", "/v1/activity", Answer::json(&json!([])));
            fake.record(
                "GET",
                "/v1/line",
                Answer::json(&json!({
                    "head": "all current",
                    "columns": [FACTORY, "acme-api"],
                    "rows": [["requests", [[FACTORY, "3", false], ["acme-api", "1", false]]]],
                })),
            );
            fake.record(
                "GET",
                "/v1/live",
                Answer::sse(&[Frame::Event {
                    id: None,
                    event: Some("second".to_owned()),
                    data: live_line(),
                }]),
            );
            let (stop, stopped) = oneshot::channel();
            let path = fake.path().to_owned();
            let clock = Arc::new(AtomicI64::new(NOW));
            let told = Arc::clone(&clock);
            let mount = Mount {
                exchange: Box::new(|_| Provider::default()),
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
    /// closed at the answer. A page-built answer comes whole, but a
    /// stream comes framed — chunked — so the reader undoes the framing
    /// when the answer says it is there.
    async fn ask(&self, host: &str, method: &str, path: &str, with: &[(&str, &str)]) -> Got {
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

    async fn get(&self, host: &str, path: &str, with: &[(&str, &str)]) -> Got {
        self.ask(host, "GET", path, with).await
    }

    /// Ask it to stop, and hold it to the answer: a clean end.
    async fn stop(mut self) {
        let _ = self.stop.take().expect("already stopped").send(());
        let life = self.life.take().expect("already stopped");
        life.await
            .expect("the program died")
            .expect("the program stopped badly");
        self.fake.stop();
    }

    /// A whole sign-in on the landing: the session cookie it set.
    async fn sign_in(&self, code: &str) -> String {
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
/// and the body as bytes — a stream is bytes until a test says what to
/// make of them.
struct Got {
    status: u16,
    headers: Vec<(String, String)>,
    bytes: Vec<u8>,
}

impl Got {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.bytes).into_owned()
    }

    /// The body as JSON, when the answer says it is.
    fn json(&self) -> Value {
        serde_json::from_str(&self.text()).expect("the answer is no JSON")
    }

    /// Each `Set-Cookie`, whole.
    fn set(&self) -> Vec<String> {
        self.headers
            .iter()
            .filter(|(name, _)| name == "set-cookie")
            .map(|(_, value)| value.clone())
            .collect()
    }

    /// The cookie `name` it sets, as a whole pair, live.
    fn cookie(&self, name: &str) -> String {
        let set = self.set();
        set.iter()
            .filter_map(|c| c.split(';').next())
            .find(|pair| pair.starts_with(&format!("{name}=")) && !pair.ends_with('='))
            .unwrap_or_else(|| panic!("no live {name} in {set:?}"))
            .to_owned()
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

/// Hold a page answer to the headers the snapshot holds a page's answer
/// to: its type, `no-cache`, no sniffing, the shell's one policy, and an
/// entity tag held to its being set and not to its value.
fn hold_page(got: &Got, content_type: &str) {
    assert_eq!(
        got.status,
        200,
        "a page that does not answer: {}",
        got.text()
    );
    assert_eq!(got.header("content-type"), Some(content_type));
    assert_eq!(got.header("cache-control"), Some("no-cache"));
    assert_eq!(got.header("x-content-type-options"), Some("nosniff"));
    assert_eq!(
        got.header("content-security-policy"),
        Some(
            "default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self'; \
             font-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'none'; \
             form-action 'self'; frame-ancestors 'none'"
        ),
        "the page speaks a policy that is not the shell's"
    );
    assert!(got.header("etag").is_some(), "a page with no entity tag");
}

/// The seven paths the unit lands, as the table holds them.
const UNIT_PATHS: [&str; 7] = [
    "/",
    "/room",
    "/usage.json",
    "/live",
    "/factory/{factory}",
    "/factory/{factory}/usage.json",
    "/factory/{factory}/live",
];

/// No unit path is a file's: the arm that answers files claims a `GET`
/// of a table-held path ahead of the pages lookup, so the two tables may
/// share no path — and none does, because no page's path is a file the
/// pages crate holds. (The collision the rule guards is reported if one
/// ever comes: the file wins, and a page behind it answers nothing.)
#[test]
fn no_unit_path_is_a_file() {
    for path in UNIT_PATHS {
        let held = path.replace("{factory}", FACTORY);
        assert!(
            pages::asset(&held).is_none(),
            "{} is a page and a file at once",
            held
        );
    }
}

/// The person meets the landing: 200, the snapshot's headers, the words
/// the pages crate draws of the fixtures the fake answers — and the
/// person's name in the bar.
#[tokio::test]
async fn the_person_meets_the_landing() {
    let seated = Seated::start().await;
    let cookie = seated.sign_in("good").await;
    let got = seated.get(LANDING, "/", &[("cookie", &cookie)]).await;
    hold_page(&got, "text/html; charset=utf-8");
    let body = got.text();
    // The frozen words: the panel of the read the fixtures carry, drawn
    // by the pages crate, riding whole inside the page.
    assert!(
        body.contains("<h2>Token use</h2>"),
        "no token panel: {body}"
    );
    assert!(
        body.contains("Requests in flight"),
        "the panel draws no flight: {body}"
    );
    assert!(
        body.contains("person-1"),
        "the bar reads the person by name: {body}"
    );
    assert!(
        body.contains("Sign out"),
        "a signed-in bar holds Sign out: {body}"
    );
    // A known factory with no chat has no entry and no chat link; `hello`
    // says which have one.
    assert!(body.contains(&format!("/#{FACTORY}\"")), "{body}");
    assert!(!body.contains("/#acme-api\""), "{body}");
    let entry = |f: &str| format!("class=\"shell-nav-btn\" href=\"/factory/{f}\"");
    assert!(body.contains(&entry(FACTORY)), "{body}");
    assert!(!body.contains(&entry("acme-api")), "{body}");
    assert!(body.contains("Times are UTC.</span>"), "{body}");
    seated.stop().await;
}

/// `usage.json` is the gate's answer at the moment the page will swap
/// it in: the fixture's own times and counts, no age because industry names
/// none, and the panel as the pages crate draws the
/// read. Rows never ride (#1132).
#[tokio::test]
async fn usage_json_carries_the_answer_and_the_drawn_panel() {
    let seated = Seated::start().await;
    let cookie = seated.sign_in("good").await;
    let got = seated
        .get(LANDING, "/usage.json", &[("cookie", &cookie)])
        .await;
    assert_eq!(got.status, 200, "{}", got.text());
    assert_eq!(got.header("content-type"), Some("application/json"));
    assert_eq!(got.header("cache-control"), Some("no-cache"));
    assert_eq!(got.header("x-content-type-options"), Some("nosniff"));
    let body = got.json();
    let fixture = fixture("usage.json");
    assert_eq!(body["at"], fixture["at"]);
    assert_eq!(body["live_at"], fixture["live_at"]);
    assert_eq!(body["behind_bytes"], fixture["behind_bytes"]);
    assert_eq!(body["age_seconds"], Value::Null, "industry names none");
    assert!(
        body["panel"]
            .as_str()
            .is_some_and(|p| p.contains("<h2>Token use</h2>")),
        "the panel is no panel: {body}"
    );
    seated.stop().await;
}

/// The age industry names in its `Age` header is the one each drawing of
/// the numbers says.
#[tokio::test]
async fn the_panel_says_the_age_industry_names() {
    let seated = Seated::start().await;
    let answer = Answer::json(&fixture("usage.json")).header("age", "20");
    seated.fake.record("GET", "/v1/usage", answer);
    let cookie = seated.sign_in("good").await;
    let with = [("cookie", cookie.as_str())];
    let body = seated.get(LANDING, "/usage.json", &with).await.json();
    assert_eq!(body["age_seconds"], 20);
    let one = format!("/factory/{FACTORY}");
    let file = format!("{one}/usage.json");
    for path in ["/", "/usage.json", &one, &file] {
        let got = seated.get(LANDING, path, &with).await;
        assert!(got.text().contains("Read 20 s ago."), "{path}");
    }
    seated.stop().await;
}

/// Several factories with milestones are told apart in the menu, in the
/// words of industry's bar, and nobody signed in reads of none.
#[tokio::test]
async fn each_releases_entry_names_its_factory_where_several_have_one() {
    let seated = Seated::with(&["acme-api", FACTORY]).await;
    let cookie = seated.sign_in("good").await;
    let with = [("cookie", cookie.as_str())];
    let room = seated.get(LANDING, "/room", &with).await.text();
    let at = |f: &str| room.find(&format!("{f} · Releases"));
    assert!(
        at("acme-api").is_some() && at("acme-api") < at(FACTORY),
        "{room}"
    );
    assert!(at(FACTORY) > room.find("href=\"/room\""), "{room}");
    let nobody = seated.get(LANDING, "/room", &[]).await.text();
    assert!(!nobody.contains("Releases"), "{nobody}");
    seated.stop().await;
}

/// The code host is the one `hello` names: the sign-in's button says it,
/// and a ticket's text links to it alone.
#[tokio::test]
async fn the_code_host_is_the_one_hello_names() {
    let seated = Seated::start().await;
    let page = seated.get(LANDING, "/", &[]).await.text();
    let button = format!("Sign in with {}</a>", super::ADAPTER);
    assert!(page.contains(&button), "{page}");
    assert!(!page.contains("GitHub"), "{page}");
    let item = |host: &str| format!("https://{host}/person-1/acme/issues/5");
    use tehas_interface_pages::ticket_parts::item_url;
    assert!(item_url(&item(super::ADAPTER_HOST)));
    assert!(!item_url(&item("github.com")));
    seated.stop().await;
}

/// A token read that answers nothing is the panel with nothing to show,
/// byte for byte the pages crate's `Unavailable` body — and no times
/// ride beside it, because none were read.
#[tokio::test]
async fn an_unreadable_usage_draws_the_unavailable_panel() {
    let seated = Seated::start().await;
    seated
        .fake
        .record("GET", "/v1/usage", Answer::bytes(500, "text/plain", "down"));
    let cookie = seated.sign_in("good").await;
    let got = seated
        .get(LANDING, "/usage.json", &[("cookie", &cookie)])
        .await;
    assert_eq!(got.status, 200, "a page says what it has: {}", got.text());
    let body = got.json();
    assert!(body.get("at").is_none(), "no times for no read");
    assert!(
        body["age_seconds"].is_null(),
        "no age for no read: {} is no claim of one",
        body["age_seconds"]
    );
    assert_eq!(
        body["panel"].as_str().expect("a panel string"),
        usage::body(&usage::Panel::Unavailable),
        "the panel is not the pages crate's own words"
    );
    seated.stop().await;
}

/// The room is the shell over the pages crate's plain stub, and the
/// stub rides whole in the answer — the frozen page, byte for byte as
/// the pages crate renders it over the same bar.
#[tokio::test]
async fn the_room_is_the_pages_stub_under_the_shell() {
    let seated = Seated::start().await;
    let cookie = seated.sign_in("good").await;
    let got = seated.get(LANDING, "/room", &[("cookie", &cookie)]).await;
    hold_page(&got, "text/html; charset=utf-8");
    let shell = tehas_interface_pages::pages::Shell::bar(
        Some("person-1"),
        vec![
            tehas_interface_pages::pages::MenuEntry {
                label: "Industry".to_owned(),
                href: "/".to_owned(),
                current: false,
                annex: None,
                view: None,
            },
            tehas_interface_pages::pages::MenuEntry {
                label: "Chat".to_owned(),
                href: "/chat".to_owned(),
                current: false,
                annex: None,
                view: None,
            },
            // The factories with a chat alone, as industry's bar draws
            // them (its `shell_entries`, `EachFactory`).
            tehas_interface_pages::pages::MenuEntry {
                label: FACTORY.to_owned(),
                href: format!("/factory/{FACTORY}"),
                current: false,
                annex: None,
                view: None,
            },
            tehas_interface_pages::pages::MenuEntry {
                label: "Room".to_owned(),
                href: "/room".to_owned(),
                current: true,
                annex: None,
                view: None,
            },
            tehas_interface_pages::pages::MenuEntry {
                label: "Releases".to_owned(),
                href: format!("/factory/{FACTORY}/releases"),
                current: false,
                annex: None,
                view: None,
            },
        ],
    );
    let stub = tehas_interface_pages::pages::room(Some(&shell));
    assert!(
        unmarked(&got.text()).contains(&stub),
        "the room is not the pages crate's stub under this bar"
    );
    seated.stop().await;
}

/// A live stream opens as the snapshot holds it: `text/event-stream`,
/// `no-cache`, and the seconds of the gate framed as events. The stream
/// comes chunked, as any streamed answer does, and the reader undoes
/// the framing to see the frames.
#[tokio::test]
async fn the_live_stream_streams_the_seconds() {
    let seated = Seated::start().await;
    let cookie = seated.sign_in("good").await;
    let got = seated.get(LANDING, "/live", &[("cookie", &cookie)]).await;
    assert_eq!(got.status, 200, "{}", got.text());
    assert_eq!(got.header("content-type"), Some("text/event-stream"));
    assert_eq!(got.header("cache-control"), Some("no-cache"));
    let body = got.text();
    assert!(
        body.contains("event: second"),
        "no second came down the stream: {body}"
    );
    // The numbers were read at the open, so the first block is the
    // flight and the graph, not the keep comment.
    assert!(
        body.contains("flight"),
        "the first block carries no flight: {body}"
    );
    seated.stop().await;
}

/// A factory the settings have no factory for has no page and no stream: the
/// plain not-found. Its numbers, which a script reads, say it as a problem. Both
/// are as industry's answers it.
#[tokio::test]
async fn an_unknown_factory_is_not_found() {
    let seated = Seated::start().await;
    let cookie = seated.sign_in("good").await;
    for path in ["/factory/nosuch", "/factory/nosuch/live"] {
        let got = seated.get(LANDING, path, &[("cookie", &cookie)]).await;
        assert_eq!(got.status, 404, "{path}: {}", got.text());
        assert_eq!(
            got.header("content-type"),
            Some("text/plain; charset=utf-8"),
            "{path}"
        );
        assert_eq!(got.text(), "Not found.\n", "{path}");
    }
    let path = "/factory/nosuch/usage.json";
    let got = seated.get(LANDING, path, &[("cookie", &cookie)]).await;
    assert_eq!(got.status, 404, "{}", got.text());
    let kind = got.header("content-type");
    assert_eq!(kind, Some("application/problem+json"));
    seated.stop().await;
}

/// What the usage fixture becomes narrowed to the unit's factory, as
/// the factory handlers narrow it.
fn narrowed_read() -> Usage {
    let read: Usage =
        serde_json::from_value(fixture("usage.json")).expect("the usage fixture is a usage read");
    read.narrow(FACTORY)
}

/// The colouring the factory handlers give their narrowed read: the
/// kept book copied (a person coming straight to a factory's page has
/// kept nothing), the copy coloured for the narrowing, and nothing
/// written back — what a factory's page shows never enters the book.
fn kept_for(narrowed: &Usage) -> Book {
    let mut book: Book = Default::default();
    usage::keep_colours(&mut book, narrowed);
    book
}

/// The factory's own page, asked signed in: 200 under the shell, the
/// factory named in the page's words, and the usage section of the
/// pages crate for the read narrowed to the one factory riding whole
/// in the answer — the copy draw the landing's panel never asks. No
/// Milestones link: the milestone setups are not among the endpoints
/// the internal API answers yet, so the page draws as one whose factory
/// has none.
#[tokio::test]
async fn the_factory_page_answers_the_person() {
    let seated = Seated::start().await;
    let cookie = seated.sign_in("good").await;
    let got = seated
        .get(
            LANDING,
            &format!("/factory/{FACTORY}"),
            &[("cookie", &cookie)],
        )
        .await;
    hold_page(&got, "text/html; charset=utf-8");
    let body = got.text();
    assert!(
        body.contains(&format!("<title>{FACTORY} tokens</title>")),
        "the page does not name its factory: {body}"
    );
    let narrowed = narrowed_read();
    let section = usage::section(&usage::Panel::Read {
        usage: &narrowed,
        book: &kept_for(&narrowed),
        age: usage::UNKNOWN_AGE,
        failed: false,
        live: None,
    });
    assert!(
        body.contains(&section),
        "the page does not carry the pages crate's drawing of the narrowed read: {body}"
    );
    let milestones = |f: &str| format!("<a href=\"/factory/{f}/milestones\">Milestones</a>");
    assert!(body.contains(&milestones(FACTORY)), "{body}");
    // Known, but `hello` names no milestones for it.
    let yes = Answer::json(&json!({"reads": "yes"}));
    seated.fake.record("GET", "/v1/people/reads/acme-api", yes);
    let with = [("cookie", cookie.as_str())];
    let got = seated.get(LANDING, "/factory/acme-api", &with).await;
    assert_eq!(got.status, 200, "{}", got.text());
    assert!(!got.text().contains(&milestones("acme-api")));
    seated.stop().await;
}

/// A factory's `usage.json`, asked signed in: the panel's body alone
/// and no rows — and the panel is the pages crate's
/// own drawing of the read narrowed to the one factory, held byte for
/// byte, not merely present.
#[tokio::test]
async fn the_factory_usage_file_carries_the_narrowed_panel() {
    let seated = Seated::start().await;
    let cookie = seated.sign_in("good").await;
    let got = seated
        .get(
            LANDING,
            &format!("/factory/{FACTORY}/usage.json"),
            &[("cookie", &cookie)],
        )
        .await;
    assert_eq!(got.status, 200, "{}", got.text());
    assert_eq!(got.header("content-type"), Some("application/json"));
    assert_eq!(got.header("cache-control"), Some("no-cache"));
    assert_eq!(got.header("x-content-type-options"), Some("nosniff"));
    let body = got.json();
    let narrowed = narrowed_read();
    assert_eq!(
        body["panel"].as_str(),
        Some(
            usage::body(&usage::Panel::Read {
                usage: &narrowed,
                book: &kept_for(&narrowed),
                age: usage::UNKNOWN_AGE,
                failed: false,
                live: None,
            })
            .as_str()
        ),
        "the panel is not the pages crate's drawing of the narrowed read"
    );
    let keys: Vec<&String> = body.as_object().expect("an object").keys().collect();
    assert_eq!(keys, ["panel"], "{body}");
    seated.stop().await;
}

/// A factory's live stream, asked signed in: the stream shape of the
/// landing's, and a first block of the numbers read at the open — the
/// flight block as the factory's narrowing draws it.
#[tokio::test]
async fn the_factory_live_stream_streams_the_seconds() {
    let seated = Seated::start().await;
    let cookie = seated.sign_in("good").await;
    let got = seated
        .get(
            LANDING,
            &format!("/factory/{FACTORY}/live"),
            &[("cookie", &cookie)],
        )
        .await;
    assert_eq!(got.status, 200, "{}", got.text());
    assert_eq!(got.header("content-type"), Some("text/event-stream"));
    assert_eq!(got.header("cache-control"), Some("no-cache"));
    let body = got.text();
    assert!(
        body.contains("event: second"),
        "no second came down the factory's stream: {body}"
    );
    assert!(
        body.contains("flight"),
        "the factory's first block carries no flight: {body}"
    );
    seated.stop().await;
}

/// A known read that answers nothing is the quiet on all three of the
/// factory's paths: without it the program cannot say the factory is
/// one of ours, and a guessed page, an unnarrowed panel or a stream of
/// nobody's factory is not the answer (the design's 2.6).
#[tokio::test]
async fn a_known_read_that_answers_nothing_is_quiet_on_the_factory() {
    let seated = Seated::start().await;
    seated
        .fake
        .record("GET", "/v1/known", Answer::bytes(500, "text/plain", "down"));
    let reads = format!("/v1/people/reads/{FACTORY}");
    let yes = Answer::json(&json!({"reads": "yes"}));
    seated.fake.record("GET", &reads, yes);
    let cookie = seated.sign_in("good").await;
    for path in [
        &format!("/factory/{FACTORY}"),
        &format!("/factory/{FACTORY}/usage.json"),
        &format!("/factory/{FACTORY}/live"),
    ] {
        let got = seated.get(LANDING, path, &[("cookie", &cookie)]).await;
        super::hold_problem(
            &got.line(),
            503,
            "not-answering",
            "industry is not answering",
        );
    }
    seated.stop().await;
}

/// A page's own not-found is plain too: nothing the landing's table
/// takes, and no call path, is `Not found.` and nothing else; a call
/// path — one under `/api/`, or one that names a `.json` — says the
/// same refusal as a problem, with industry's frozen sentence.
#[tokio::test]
async fn not_found_is_plain_for_pages_and_a_problem_for_calls() {
    let seated = Seated::start().await;
    let cookie = seated.sign_in("good").await;
    let got = seated
        .get(LANDING, "/nothing-here", &[("cookie", &cookie)])
        .await;
    assert_eq!(got.status, 404);
    assert_eq!(got.text(), "Not found.\n");
    // The table's own shapes that name no route: a trailing slash, an
    // empty name, a doubled slash — all plain not-founds.
    for path in [
        "/factory/",
        &format!("/factory/{FACTORY}/"),
        "/factory//",
        &format!("/factory//{FACTORY}"),
        "/factory/a%20b",
    ] {
        let got = seated.get(LANDING, path, &[("cookie", &cookie)]).await;
        assert_eq!(got.status, 404, "{path}: {}", got.text());
        assert_eq!(got.text(), "Not found.\n", "{path} is no plain page 404");
    }
    // A call path says it as a problem, with industry's words — the
    // snapshot's `factory usage trailing slash` and `usage trailing
    // slash` cases, asked of the program.
    let got = seated
        .get(
            LANDING,
            &format!("/factory/{FACTORY}/usage.json/"),
            &[("cookie", &cookie)],
        )
        .await;
    assert_eq!(got.status, 404);
    assert_eq!(got.header("content-type"), Some("application/problem+json"));
    assert_eq!(got.json()["title"], "There is nothing here by that name.");
    let got = seated
        .get(LANDING, "/usage.json/", &[("cookie", &cookie)])
        .await;
    assert_eq!(got.status, 404);
    assert_eq!(got.header("content-type"), Some("application/problem+json"));
    assert_eq!(
        got.json()["type"],
        "urn:tehas:industry:not-found",
        "the 2.x contract keeps industry's own type"
    );
    assert_eq!(got.json()["title"], "There is nothing here by that name.");
    let got = seated
        .get(LANDING, "/api/acme/lines/", &[("cookie", &cookie)])
        .await;
    assert_eq!(got.status, 404);
    assert_eq!(got.json()["title"], "There is nothing here by that name.");
    seated.stop().await;
}

/// A method no route of a page's names answers 404, never 405: the
/// table's rule (any method a path does not name is a 404 too), held
/// over the listener. A `POST` of a call path is the problem-shape
/// 404, and no answer carries a 405.
#[tokio::test]
async fn a_method_no_route_names_is_404_and_never_405() {
    let seated = Seated::start().await;
    let cookie = seated.sign_in("good").await;
    let with = [("cookie", cookie.as_str())];
    let got = seated.ask(LANDING, "POST", "/usage.json", &with).await;
    assert_ne!(got.status, 405, "the pages must not answer 405");
    assert_eq!(got.status, 404);
    assert_eq!(got.header("content-type"), Some("application/problem+json"));
    let got = seated.ask(LANDING, "POST", "/live", &with).await;
    assert_ne!(got.status, 405, "the streams must not answer 405");
    assert_eq!(got.status, 404);
    assert_eq!(got.text(), "Not found.\n");
    seated.stop().await;
}

/// A stream industry will not open is the one quiet line, said before
/// any header of a stream goes out: 503, the problem shape, one title.
#[tokio::test]
async fn a_stream_that_will_not_open_is_the_quiet_line() {
    let seated = Seated::start().await;
    seated.fake.record(
        "GET",
        "/v1/live",
        Answer::bytes(500, "text/plain", "no stream"),
    );
    let cookie = seated.sign_in("good").await;
    let got = seated.get(LANDING, "/live", &[("cookie", &cookie)]).await;
    super::hold_problem(
        &got.line(),
        503,
        "not-answering",
        "industry is not answering",
    );
    seated.stop().await;
}

/// The entity tag the page was given answers a second visit: 304, no
/// body, the tag again — the page is not drawn to a browser that holds
/// it.
#[tokio::test]
async fn a_page_held_by_its_tag_answers_304() {
    let seated = Seated::start().await;
    let cookie = seated.sign_in("good").await;
    let first = seated.get(LANDING, "/", &[("cookie", &cookie)]).await;
    let tag = first.header("etag").expect("a page with no tag").to_owned();
    let again = seated
        .get(
            LANDING,
            "/",
            &[("cookie", &cookie), ("if-none-match", &tag)],
        )
        .await;
    assert_eq!(again.status, 304, "the tag was not held: {}", again.text());
    assert!(again.bytes.is_empty(), "a 304 carries no body");
    seated.stop().await;
}

/// The gate holds its words before any page of the unit: for nobody,
/// the pages answer the sign-in and the data paths the 401 — the cases
/// the snapshot marks as gates, now asked of the program's listener.
#[tokio::test]
async fn the_gate_answers_nobody_before_the_unit_pages() {
    let seated = Seated::start().await;
    let reads = format!("/v1/people/reads/{FACTORY}");
    let no = Answer::json(&json!({"reads": "no"}));
    seated.fake.record("GET", &reads, no);
    for path in [
        "/usage.json",
        "/live",
        &format!("/factory/{FACTORY}/usage.json"),
        "/factory/nosuch/usage.json",
        &format!("/factory/{FACTORY}/live"),
    ] {
        let got = seated.get(LANDING, path, &[]).await;
        // The gate's own refusal: the crate's words, whose type names
        // industry on purpose (the 2.x contract keeps them), so the
        // shape is held and the sentence, not the prefix.
        assert_eq!(got.status, 401, "{path} is no 401: {}", got.text());
        assert_eq!(
            got.header("content-type"),
            Some("application/problem+json"),
            "{path} is no problem"
        );
        assert_eq!(got.json()["title"], "sign in first", "{path}");
        assert_eq!(got.json()["status"], 401, "{path}");
    }
    for path in ["/", &format!("/factory/{FACTORY}"), "/room"] {
        let got = seated.get(LANDING, path, &[]).await;
        assert_eq!(got.status, 200, "{path}: {}", got.text());
        assert_eq!(got.header("content-type"), Some("text/html; charset=utf-8"));
        assert!(
            got.text().contains("Sign in with Example Forge"),
            "{path} does not answer the sign-in: {}",
            got.text()
        );
    }
    seated.stop().await;
}

/// A page whose read says the credential is no longer taken ends the
/// login on every site at once (the design's 2.6), and what the person
/// meets is what nobody meets: the sign-in again.
#[tokio::test]
async fn a_signed_out_page_ends_the_login_and_answers_the_sign_in() {
    let seated = Seated::start().await;
    let cookie = seated.sign_in("good").await;
    seated.fake.record(
        "GET",
        "/v1/usage",
        Answer::problem(
            401,
            "signed-out",
            "the provider no longer takes this credential",
        ),
    );
    let got = seated
        .get(LANDING, "/usage.json", &[("cookie", &cookie)])
        .await;
    // The login is gone, so the gate answers again: the 401 of a data
    // path for nobody, not the panel.
    assert_eq!(
        got.status,
        401,
        "the ended login meets the gate: {}",
        got.text()
    );
    let page = seated.get(LANDING, "/", &[("cookie", &cookie)]).await;
    assert_eq!(page.status, 200);
    assert!(
        page.text().contains("Sign in with Example Forge"),
        "the cookie is nobody's again: {}",
        page.text()
    );
    seated.stop().await;
}
