//! What the people's proxy says of a request, by its address and its word: the
//! site, and nothing else a page would show. The count is in `pass_through.rs`.

use std::net::IpAddr;
use std::time::Duration;

use serde_json::{Value, json};
use tehas_interface_auth::NONCE;
use tehas_interface_fake_industry::{Answer, people};

use super::relay;
use super::sessions::{Got, ask, ask_with};
use super::through_industry::{CHAT, LANDING, Run, signed_out};
use super::{WORD, from_proxy};

/// The end of the query of an address a browser is sent on to.
const MARK: &str = "industry-sent-on=1";

/// A site of each kind and a path of it. Each is asked for as `.example`, its
/// own name, and as `.proxys`, a name of the proxy's.
const ASKED: [(&str, &str); 8] = [
    ("industry", "/"),
    ("chat", "/"),
    ("acme-host", "/ticket/1"),
    ("acme-host", "/host/x.json"),
    ("acme", "/host/x.json"),
    ("green-view", "/"),
    ("industry", "/health"),
    // Of a factory's own site this path is none, by either name.
    ("acme", "/health"),
];

/// What came, without the time it was written at.
fn all(got: &Got) -> (u16, Vec<(String, String)>, String) {
    let mut headers = got.headers.clone();
    headers.retain(|(name, _)| name != "date");
    (got.status, headers, got.body.clone())
}

fn passes_on(run: &Run) {
    let answer = Answer::json(&json!({"x": 1}));
    run.fake().record("GET", "/v1/public/host/x.json", answer);
}

/// A site answers under a name of the proxy's as under its own.
#[tokio::test]
async fn a_site_answers_under_a_name_of_the_proxy_s() {
    let run = Run::start().await;
    passes_on(&run);
    let cookie = run.sign_in(LANDING).await;
    let [address, word] = from_proxy("192.0.2.7");
    let with = [("cookie", cookie.as_str()), address, word];
    for (first, path) in ASKED {
        let own = format!("{first}.example");
        let own = all(&ask(run.port, &own, "GET", path, &with).await);
        for name in ["proxys", "Some.Other.Proxys", "proxys:8080"] {
            let name = format!("{first}.{name}");
            let got = ask(run.port, &name, "GET", path, &with).await;
            assert_eq!(all(&got), own, "{name}{path}");
        }
    }
    // A first label that is no site's stays nobody's.
    for name in ["other.proxys", "x.chat.proxys", "industry-host.proxys"] {
        let got = ask(run.port, name, "GET", "/", &with).await;
        assert_eq!(got.status, 404, "{name}");
    }
    run.stop().await;
}

/// `got` as text, with the values that are made anew for each answer, a
/// sign-in's state and nonce, all written the same.
pub(super) fn but_for_the_new(got: &Got) -> String {
    let mut text = format!("{:?}", all(got));
    let runs: Vec<String> = text
        .split(|c: char| !c.is_ascii_hexdigit())
        .filter(|run| run.len() >= 64)
        .map(str::to_owned)
        .collect();
    for run in runs {
        text = text.replace(&run, "new");
    }
    text
}

/// An address gives no right: with nobody signed in, whoever asks is answered
/// the same, also from this machine, a network of one's own, or by no address.
#[tokio::test]
async fn every_address_is_answered_the_same() {
    let run = Run::start().await;
    passes_on(&run);
    let [_, word] = from_proxy("192.0.2.7");
    let more = [
        ("industry", "/factory/acme"),
        ("industry", "/usage.json"),
        ("industry", "/relay/green/x"),
        ("industry", "/api/x"),
        ("chat", "/api/factories"),
    ];
    for (first, path) in ASKED.into_iter().chain(more) {
        let host = format!("{first}.example");
        let nobody = but_for_the_new(&ask(run.port, &host, "GET", path, &[word]).await);
        // Out of the open, of this machine, of private networks and of a tailnet.
        let v4 = [
            [203, 0, 113, 7],
            [127, 0, 0, 1],
            [10, 0, 0, 7],
            [192, 168, 1, 7],
            [100, 64, 0, 7],
        ];
        let v6 = [
            [0x2001, 0xdb8, 0, 0, 0, 0, 0, 7],
            [0, 0, 0, 0, 0, 0, 0, 1],
            [0xfd7a, 0x115c, 0xa1e0, 0, 0, 0, 0, 7],
        ];
        for address in v4.map(IpAddr::from).into_iter().chain(v6.map(IpAddr::from)) {
            let address = address.to_string();
            let with = [("x-industry-caller", address.as_str()), word];
            let got = but_for_the_new(&ask(run.port, &host, "GET", path, &with).await);
            assert_eq!(got, nobody, "{address} {host}{path}");
        }
    }
    run.stop().await;
}

/// What goes on to industry has the site's own name, and nothing of what the
/// proxy said, whoever wrote it.
#[tokio::test]
async fn what_goes_on_has_the_site_s_own_name_and_no_word() {
    let run = Run::start().await;
    passes_on(&run);
    let sent = |host: &'static str, words: Vec<&'static str>| {
        let mut with = vec![
            ("x-industry-caller", "192.0.2.7"),
            ("x-forwarded-for", "192.0.2.7"),
        ];
        with.extend(words.into_iter().map(|w| ("X-Industry-Caller-Word", w)));
        let port = run.port;
        async move { ask(port, host, "GET", "/host/x.json", &with).await }
    };
    for (host, words) in [
        ("acme.proxys", vec![WORD]),
        ("acme.example", vec![WORD]),
        ("acme.example", vec!["another"]),
        ("acme.example", vec![WORD, WORD]),
        ("acme.example", vec![]),
    ] {
        let got = sent(host, words.clone()).await;
        assert_eq!(got.status, 200, "{host} {}: {}", words.len(), got.body);
        let seen = run.fake().requests().pop().expect("a call");
        assert_eq!(seen.path, "/v1/public/host/x.json");
        assert_eq!(seen.header("host"), Some("acme.example"));
        for name in [
            "x-industry-caller",
            "x-industry-caller-word",
            "x-forwarded-for",
        ] {
            assert_eq!(seen.header(name), None, "{name}");
        }
    }
    run.stop().await;
}

/// A call of a framed view goes on without them too.
#[tokio::test]
async fn no_call_to_industry_has_the_word() {
    let (run, cookie) = relay::started().await;
    let [address, word] = from_proxy("192.0.2.7");
    let origin = ("origin", "http://industry.example");
    let with = [
        ("cookie", cookie.as_str()),
        ("x-industry-login", "person-1"),
        origin,
        ("content-type", "application/json"),
        address,
        word,
    ];
    let to = ("industry.proxys", "POST", "/factory/acme/milestones");
    ask_with(
        run.port,
        to,
        &with,
        r#"{"version":"0.11.0","action":"release"}"#,
    )
    .await;
    for path in ["/", "/factory/acme", "/factory/acme/usage.json"] {
        ask(run.port, "industry.proxys", "GET", path, &with).await;
    }
    let views = [relay::own(&cookie), vec![address, word]].concat();
    ask(run.port, "industry.proxys", "GET", "/relay/green/x", &views).await;
    let calls = run.fake().requests();
    assert!(calls.iter().any(|c| c.path == "/v1/relay/green/x"));
    assert!(
        calls
            .iter()
            .any(|c| c.method == "POST" && c.path == "/v1/f/acme/milestones")
    );
    for call in calls {
        for (name, value) in &call.headers {
            assert!(
                !name.starts_with("x-industry-caller"),
                "{}: {name}",
                call.path
            );
            let value = String::from_utf8_lossy(value);
            assert!(
                !value.contains(WORD) && !value.contains("192.0.2.7"),
                "{name}"
            );
        }
    }
    run.stop().await;
}

/// A browser: it keeps each cookie for the host that set it, and goes where an
/// answer sends it. It comes through the proxy, for whatever name it asks.
struct Browser<'a> {
    run: &'a Run,
    /// The host, the name and the value of each.
    cookies: Vec<(String, String, String)>,
    /// The hosts it asked, in turn.
    asked: Vec<String>,
    /// Whether a proxy in front of the people's one writes a name of its own into
    /// each request.
    renamed: bool,
}

impl<'a> Browser<'a> {
    fn of(run: &'a Run) -> Browser<'a> {
        let (cookies, asked) = (Vec::new(), Vec::new());
        Browser {
            run,
            cookies,
            asked,
            renamed: false,
        }
    }

    fn cookie(&self, host: &str) -> String {
        let of_host = self.cookies.iter().filter(|(h, ..)| h == host);
        let pairs: Vec<_> = of_host.map(|(_, n, v)| format!("{n}={v}")).collect();
        pairs.join("; ")
    }

    /// The answer to one `GET` of `address`.
    async fn get(&mut self, address: &str) -> Got {
        let whole = address.strip_prefix("http://").expect("an address");
        let (host, path) = whole.split_once('/').expect("a path");
        let cookie = self.cookie(host);
        let [from, word] = from_proxy("192.0.2.7");
        let mut with = vec![from, word];
        if !cookie.is_empty() {
            with.push(("cookie", &cookie));
        }
        let first = host.split('.').next().expect("a label");
        let inner = format!("{first}.inner");
        let name = if self.renamed { &inner } else { host };
        let got = ask(self.run.port, name, "GET", &format!("/{path}"), &with).await;
        self.asked.push(host.to_owned());
        for (_, line) in got.headers.iter().filter(|(n, _)| n == "set-cookie") {
            let pair = line.split(';').next().expect("a pair");
            let (name, value) = pair.split_once('=').expect("a pair");
            self.cookies.retain(|(h, n, _)| h != host || n != name);
            if !value.is_empty() {
                let new = [host, name, value].map(str::to_owned);
                self.cookies.push(new.into());
            }
        }
        got
    }

    /// The first answer from `address` on that sends it nowhere. The code host
    /// sends it to the site that industry was told of, and nowhere else.
    async fn goes(&mut self, address: &str) -> Got {
        let mut address = address.to_owned();
        for _ in 0..10 {
            if address == people::LINK {
                let told = self.run.last("/v1/people/link");
                let [site, state] = ["site", "state"].map(|n| told[n].as_str().expect("a text"));
                address = format!("{site}/auth/callback?code=made-up-code&state={state}");
            }
            let got = self.get(&address).await;
            let Some(to) = got.header("location") else {
                return got;
            };
            address = to.to_owned();
        }
        panic!("it is sent on and on: {:?}", self.asked);
    }
}

/// A sign-in that a browser begins under a name of the proxy's ends on the site's
/// own name, signed in, at the page it was for.
#[tokio::test]
async fn a_sign_in_begun_under_a_name_of_the_proxy_s_ends_on_the_own_one() {
    for (first, back) in [("industry", "/room"), ("chat", "/chat")] {
        let run = Run::start().await;
        let own = format!("{first}.example");
        let mut browser = Browser::of(&run);
        let begin = |suffix: &str| format!("http://{first}.{suffix}/auth/signin?back={back}");
        let got = browser.goes(&begin("proxys")).await;
        assert_ne!(got.status, 400, "{first}: {}", got.body);
        assert!(run.is_in(&own, &browser.cookie(&own)).await, "{first}");
        assert_eq!(browser.asked[0], format!("{first}.proxys"));
        assert!(
            browser.asked[1..].iter().all(|h| *h == own),
            "{:?}",
            browser.asked
        );
        assert_eq!(browser.cookie(&browser.asked[0]), "");
        assert_eq!(run.asked("/v1/people/link").len(), 1);
        // Who is signed in and asks again is sent on the same.
        let got = browser.get(&begin("proxys")).await;
        let to = format!("{}&{MARK}", begin("example"));
        assert_eq!(got.header("location"), Some(&*to));
        run.stop().await;
    }
}

/// Where a proxy in front of the people's one renames each request, the browser
/// stands on the own name all the way. A sign-in ends there as well, sent on once.
#[tokio::test]
async fn a_sign_in_ends_behind_a_proxy_that_renames_each_request() {
    for (host, back) in [(LANDING, "/room"), (CHAT, "/chat")] {
        let run = Run::start().await;
        let mut browser = Browser::of(&run);
        browser.renamed = true;
        let begin = format!("http://{host}/auth/signin?back={back}");
        let got = browser.goes(&begin).await;
        assert_ne!(got.status, 400, "{host}: {}", got.body);
        assert!(run.is_in(host, &browser.cookie(host)).await, "{host}");
        // The sign-in twice, the way back, and the page.
        assert_eq!(browser.asked, [host; 4]);
        assert_eq!(run.asked("/v1/people/link").len(), 1);
        run.stop().await;
    }
}

/// Who is signed in on the landing site opens a page of the chat, or of a factory's
/// host site, by another name, and ends on that page by the site's own, signed in.
/// The browser is sent on once more than by the own name, also behind a proxy that
/// renames each request. So does who signs in only then.
#[tokio::test]
async fn a_hand_off_ends_under_the_own_name() {
    for (first, path) in [("chat", "/chat"), ("acme-host", "/x")] {
        let own = format!("{first}.example");
        let there = format!("http://{own}{path}?a=b");
        for (suffix, renamed) in [("proxys", false), ("example", false), ("example", true)] {
            for is_in in [true, false] {
                let run = Run::start().await;
                let mut browser = Browser::of(&run);
                browser.renamed = renamed;
                let begin = format!("http://{LANDING}/auth/signin?back=/");
                if is_in {
                    browser.goes(&begin).await;
                }
                browser.asked.clear();
                let page = format!("http://{first}.{suffix}{path}?a=b");
                let mut got = browser.goes(&page).await;
                let more = usize::from(suffix != "example" || renamed);
                if is_in {
                    // The page, the landing site, the way back, and the page.
                    assert_eq!(browser.asked.len(), 4 + more, "{:?}", browser.asked);
                } else {
                    let button = got
                        .body
                        .split("href=\"")
                        .find(|b| b.starts_with("/auth/signin"));
                    let button = button.and_then(|b| b.split('"').next()).expect("a button");
                    assert_eq!(browser.asked.last().map(String::as_str), Some(LANDING));
                    got = browser.goes(&format!("http://{LANDING}{button}")).await;
                }
                let at = format!("{page} {renamed} {is_in}: {}", got.body);
                assert_ne!(got.status, 400, "{at}");
                assert!(run.is_in(&own, &browser.cookie(&own)).await, "{at}");
                assert_eq!(browser.asked.last(), Some(&own), "{at}");
                if suffix == "proxys" {
                    assert_eq!(browser.cookie(&format!("{first}.proxys")), "", "{at}");
                    // The same page, also for who is signed in there already.
                    let got = browser.get(&page).await;
                    let to = format!("{there}&{MARK}");
                    assert_eq!(got.header("location"), Some(&*to), "{at}");
                    let got = browser.get(&to).await;
                    assert!(got.header("location").is_none(), "{at}");
                }
                run.stop().await;
            }
        }
    }
}

/// The page's own path goes along as it is, always behind the site's own origin, and
/// nothing is kept for it. What is no page's `GET` is answered where it is.
#[tokio::test]
async fn a_page_is_sent_on_to_the_own_origin_alone() {
    let run = Run::start().await;
    let [address, word] = from_proxy("192.0.2.7");
    let proxy = [address, word];
    let long = format!("/{}", "x".repeat(30_000));
    for first in ["chat", "acme-host"] {
        let own = format!("http://{first}.example");
        let name = format!("{first}.proxys");
        for path in [
            "//other.example/x",
            "///other.example",
            "/@other.example",
            "/%5Cother.example",
            "/%0d%0aSet-Cookie:%20a=b",
            "/http://other.example/",
            &long,
        ] {
            let got = ask(run.port, &name, "GET", path, &proxy).await;
            assert_eq!(got.status, 303, "{path}");
            let to = format!("{own}{path}?{MARK}");
            assert_eq!(got.header("location"), Some(&*to), "{path}");
            assert_eq!(got.header("cache-control"), Some("no-store"));
            assert_eq!(got.header("set-cookie"), None);
        }
        // Whatever comes of these, no address of another site does.
        for path in [
            "/\\other.example",
            "\\\\other.example/",
            "/a\tb",
            "/a\u{1}b",
            "*",
            "other.example:80",
            "@other.example",
            "http://other.example/x",
        ] {
            let got = ask(run.port, &name, "GET", path, &proxy).await;
            let to = got.header("location").unwrap_or(&own);
            let rest = to
                .strip_prefix(&*own)
                .or(to.strip_prefix("http://industry.example"));
            let rest = rest.unwrap_or_else(|| panic!("{path:?} goes to {to}"));
            assert!(
                rest.is_empty() || rest.starts_with('/'),
                "{path:?} goes to {to}"
            );
        }
        for (method, path, status) in [
            ("GET", "/api/x", 401),
            ("GET", "/live", 401),
            ("GET", "/%2e%2e/x", 400),
            ("POST", "/api/acme/say", 401),
            ("POST", "/x", 303),
            ("HEAD", "/x", 303),
        ] {
            let got = ask(run.port, &name, method, path, &proxy).await;
            let own = ask(run.port, &format!("{first}.example"), method, path, &proxy).await;
            assert_eq!(
                but_for_the_new(&got),
                but_for_the_new(&own),
                "{method} {path}"
            );
            assert!(
                !format!("{:?}", got.headers).contains(MARK),
                "{method} {path}"
            );
            if first == "chat" {
                assert_eq!(got.status, status, "{method} {path}: {}", got.body);
            }
        }
    }
    // The landing site hands nobody off: its page has a button.
    for path in ["/", "/room"] {
        let own = ask(run.port, LANDING, "GET", path, &proxy).await;
        let got = ask(run.port, "industry.proxys", "GET", path, &proxy).await;
        assert_eq!(all(&got), all(&own), "{path}");
        assert_eq!(got.status, 200);
    }
    run.stop().await;
}

/// So it is for a visitor whom the page's repository asks to sign in, where it is
/// private and where industry cannot say: the chat's page and a ticket's go on to the
/// same page by the site's own name. There, and with the mark, the gate hands off.
#[tokio::test]
async fn a_page_of_a_private_factory_is_sent_on_first() {
    let run = Run::start().await;
    let proxy = from_proxy("192.0.2.7");
    for reads in ["no", "none", "unsure"] {
        let answer = Answer::json(&json!({"reads": reads}));
        run.fake().record("GET", "/v1/people/reads/acme", answer);
        for (first, path) in [
            ("chat", "/chat/acme"),
            ("chat", "/acme/ticket/42"),
            ("acme-host", "/ticket/42"),
        ] {
            let at = format!("{reads} {first}{path}");
            let own = format!("{first}.example");
            for name in ["proxys", "Some.Other.Proxys"] {
                let name = format!("{first}.{name}");
                for (query, and) in [("", "?"), ("?a=b", "&")] {
                    let got = ask(run.port, &name, "GET", &format!("{path}{query}"), &proxy).await;
                    let to = format!("http://{own}{path}{query}{and}{MARK}");
                    assert_eq!(got.status, 303, "{at}");
                    assert_eq!(got.header("location"), Some(&*to), "{at}");
                    assert_eq!(got.header("cache-control"), Some("no-store"), "{at}");
                    assert_eq!(got.header("set-cookie"), None, "{at}");
                }
            }
            let marked = format!("{path}?{MARK}");
            for (name, path) in [(own, path), (format!("{first}.proxys"), &*marked)] {
                let got = ask(run.port, &name, "GET", path, &proxy).await;
                let to = got.header("location").unwrap_or_default();
                let pass = format!("http://{LANDING}/auth/pass?");
                assert!(to.starts_with(&pass), "{at} by {name}: {to}");
                assert!(!to.contains(MARK), "{at} by {name}: {to}");
            }
        }
    }
    run.stop().await;
}

/// The own address is the one industry names, with its scheme and its port: by
/// https a sign-in, a page and the way to the chat go on by https.
#[tokio::test]
async fn what_is_sent_on_goes_by_the_scheme_and_port_of_the_own_address() {
    for (scheme, port) in [("https", ""), ("https", ":8443"), ("http", ":8490")] {
        let run = Run::under(scheme, port).await;
        let shut = Answer::json(&json!({"reads": "no"}));
        run.fake().record("GET", "/v1/people/reads/acme", shut);
        let proxy = from_proxy("192.0.2.7");
        for (first, path) in [
            ("industry", "/auth/signin?back=%2Froom"),
            ("chat", "/auth/signin?back=%2Fchat"),
            ("acme-host", "/auth/signin?back=%2Fticket%2F42"),
            ("chat", "/chat?a=b"),
            ("chat", "/chat/acme?a=b"),
            ("acme-host", "/x?a=b"),
            ("acme-host", "/ticket/42?a=b"),
        ] {
            let name = format!("{first}.proxys");
            let got = ask(run.port, &name, "GET", path, &proxy).await;
            let to = format!("{scheme}://{first}.example{port}{path}&{MARK}");
            assert_eq!(got.status, 303, "{to}");
            assert_eq!(got.header("location"), Some(&*to));
        }
        run.stop().await;
    }
}

/// So do the landing page's links to the dashboards and to the chat, by the own name
/// and by one of the proxy's.
#[tokio::test]
async fn the_landing_page_links_by_the_port_of_the_own_address() {
    for (scheme, port) in [("http", ""), ("http", ":8490"), ("https", ":8443")] {
        let run = Run::under(scheme, port).await;
        run.fake().record("GET", "/v1/status", status());
        let cookie = run.sign_in(LANDING).await;
        let [address, word] = from_proxy("192.0.2.7");
        let with = [("cookie", cookie.as_str()), address, word];
        for name in [format!("{LANDING}{port}"), "industry.proxys".to_owned()] {
            let got = ask(run.port, &name, "GET", "/", &with).await;
            assert_eq!(got.status, 200, "{name}");
            for link in [
                format!("href=\"//acme.example{port}/\""),
                format!("href=\"//chat.example{port}/#acme\""),
            ] {
                assert!(got.body.contains(&link), "{name}: {link}: {}", got.body);
            }
        }
        run.stop().await;
    }
}

/// The status of one factory with a chat.
fn status() -> Answer {
    let factory = json!({"name": "acme", "priority": "normal", "tag": "v2.4.0",
        "installed": null, "running": 0, "cycles": null, "plan": null, "why": null,
        "held": 0, "problem": null, "limit_at": null});
    Answer::json(&json!({"api": 2, "at": 1, "pools": [
        {"name": "main", "ceiling": 1, "max_wait": 60, "factories": [factory]}]}))
}

/// So it is for whoever is signed in by the other name when that ends: at a read of
/// the page, or by a sign-out during the question who may read it.
#[tokio::test]
async fn a_session_that_ends_under_another_name_goes_on_under_the_own_one() {
    for (path, asked, answer) in [
        ("/chat", "/v1/known", signed_out()),
        (
            "/chat/acme",
            "/v1/people/reads/acme",
            Answer::json(&json!({"reads": "yes"})),
        ),
    ] {
        let run = Run::start().await;
        let landing = run.sign_in(LANDING).await;
        let cookie = run.session_on(CHAT, &landing).await;
        let late = Duration::from_millis(400);
        run.fake().record("GET", asked, answer.after(late));
        let [address, word] = from_proxy("192.0.2.7");
        let with = [("cookie", cookie.as_str()), address, word];
        let ends = async {
            tokio::time::sleep(late / 2).await;
            if path != "/chat" {
                run.sign_out(CHAT, &cookie).await;
            }
        };
        let page = ask(run.port, "chat.proxys", "GET", path, &with);
        let (got, ()) = tokio::join!(page, ends);
        let to = format!("http://{CHAT}{path}?{MARK}");
        assert_eq!(got.header("location"), Some(&*to), "{path}: {}", got.body);
        run.stop().await;
    }
}

/// The mark is off before anything reads the query, and is one only at its end and
/// whole. Under another name it leaves a sign-in where it was asked for.
#[tokio::test]
async fn the_mark_says_that_it_was_sent_on_and_nothing_else() {
    let run = Run::start().await;
    let proxy = from_proxy("192.0.2.7");
    for (query, begins) in [
        (MARK.to_owned(), true),
        (format!("back=%2Froom&{MARK}"), true),
        (format!("{MARK}&{MARK}"), true),
        (format!("{MARK}&back=%2Froom"), false),
        (format!("back=%2Froom{MARK}"), false),
        (format!("{MARK}0"), false),
        (format!("x{MARK}"), false),
    ] {
        let path = format!("/auth/signin?{query}");
        let got = ask(run.port, "industry.proxys", "GET", &path, &proxy).await;
        let to = format!("http://industry.example{path}&{MARK}");
        let to = if begins { people::LINK } else { &to };
        assert_eq!(got.header("location"), Some(to), "{query}");
        assert_eq!(got.sets_cookie(NONCE), begins, "{query}");
    }
    // What goes on to industry has no mark, and all else of the query.
    passes_on(&run);
    for (query, on) in [("a=1&b=%2F&", Some("a=1&b=%2F")), ("", None)] {
        let path = format!("/host/x.json?{query}{MARK}");
        ask(run.port, "acme.example", "GET", &path, &proxy).await;
        let seen = run.fake().requests().pop().expect("a call");
        assert_eq!(seen.query.as_deref(), on);
    }
    // It opens nothing, past the proxy either.
    let path = format!("/usage.json?{MARK}");
    for (host, with, status) in [
        (LANDING, &proxy[..], 401),
        ("industry.proxys", &proxy, 401),
        ("industry.proxys", &[], 404),
    ] {
        let got = ask(run.port, host, "GET", &path, with).await;
        assert_eq!(got.status, status, "{host}: {}", got.body);
    }
    run.stop().await;
}

/// Of a sign-in under another name the path and the query alone go on, to the
/// site's own address. Nothing is kept or asked for it, by this program or by
/// what stands before it.
#[tokio::test]
async fn a_sign_in_under_another_name_is_sent_on_and_keeps_nothing() {
    let run = Run::start().await;
    let proxy = from_proxy("192.0.2.7");
    let long = format!("back=%2F{}", "x".repeat(30_000));
    for query in [
        "",
        "?",
        "?back=%2Froom",
        "?back=http%3A%2F%2Findustry.proxys%2F",
        "?back=//other.example/&next=http://other.example/",
        "?http://other.example/@other.example",
        "?back=%0d%0aSet-Cookie:%20a=b",
        &format!("?{long}"),
    ] {
        let path = format!("/auth/signin{query}");
        // More of them than one address has places for.
        for host in ["industry", "chat", "acme-host"] {
            for name in ["proxys", "Some.Other.Proxys", "proxys:8080", "example."] {
                let name = format!("{host}.{name}");
                let got = ask(run.port, &name, "GET", &path, &proxy).await;
                let and = if query.len() > 1 { "&" } else { "" };
                let ask = if query.is_empty() { "?" } else { "" };
                let to = format!("http://{host}.example{path}{ask}{and}{MARK}");
                assert_eq!(got.status, 303, "{name}");
                assert_eq!(got.header("location"), Some(&*to), "{name}");
                assert_eq!(got.header("cache-control"), Some("no-store"));
                assert_eq!(got.header("set-cookie"), None);
                assert_eq!(got.body, "");
            }
        }
    }
    assert!(run.asked("/v1/people/link").is_empty());
    // On the own name, however it is written, the sign-in begins.
    for name in [LANDING, "INDUSTRY.example", "industry.example:8080"] {
        let path = "/auth/signin?back=http%3A%2F%2Findustry.proxys%2F";
        let got = ask(run.port, name, "GET", path, &proxy).await;
        assert_eq!(got.header("location"), Some(people::LINK), "{name}");
        let state = run.last("/v1/people/link")["state"].clone();
        let state = state.as_str().expect("a state");
        // The way back is a path of the own site, whatever was asked.
        let back = format!("/auth/callback?code=made-up-code&state={state}");
        let got = run.get(LANDING, &back, Some(&got.cookie(NONCE))).await;
        assert_eq!(got.header("location"), Some("http://industry.example/"));
    }
    run.stop().await;
}

/// What is no `GET` of the sign-in by one other name of a site that has one is
/// answered as by the own name, and begins nothing.
#[tokio::test]
async fn what_begins_no_sign_in_is_not_sent_on() {
    let run = Run::start().await;
    let proxy = from_proxy("192.0.2.7");
    let path = "/auth/signin?back=%2F";
    for (first, method, path) in [
        ("industry", "HEAD", path),
        ("industry", "POST", path),
        ("industry", "GET", "/auth/signin/"),
        ("industry", "GET", "/auth/callback?code=a&state=b"),
        ("acme", "GET", path),
        ("green-view", "GET", path),
    ] {
        let asks = async |suffix: &str| {
            let host = format!("{first}.{suffix}");
            all(&ask(run.port, &host, method, path, &proxy).await)
        };
        let got = asks("proxys").await;
        assert_eq!(got, asks("example").await, "{first} {method} {path}");
        assert_ne!(got.0, 303, "{first} {method} {path}");
    }
    let two = [proxy[0], proxy[1], ("host", "industry.example")];
    for (host, with, status) in [
        ("industry.proxys", &two[..], 400),
        ("industry.proxys/", &proxy, 400),
        ("other@industry.proxys", &proxy, 400),
        ("other.proxys", &proxy, 404),
        // Past the proxy another name is nobody's.
        ("industry.proxys", &[], 404),
    ] {
        let got = ask(run.port, host, "GET", path, with).await;
        assert_eq!(got.status, status, "{host}: {}", got.body);
        assert_eq!(got.header("location"), None);
    }
    assert!(run.asked("/v1/people/link").is_empty());
    run.stop().await;
}

/// The origin of a press is the site's own, never the name it was asked under.
#[tokio::test]
async fn a_press_under_a_name_of_the_proxy_s_needs_the_own_origin() {
    let run = Run::start().await;
    let cookie = run.sign_in(LANDING).await;
    let [address, word] = from_proxy("192.0.2.7");
    for (origin, status, is_in) in [
        ("http://industry.proxys", 403, true),
        ("http://industry.example", 303, false),
    ] {
        let with = [
            address,
            word,
            ("cookie", cookie.as_str()),
            ("origin", origin),
        ];
        let got = ask(run.port, "industry.proxys", "POST", "/auth/signout", &with).await;
        assert_eq!(got.status, status, "{}", got.body);
        assert_eq!(run.is_in(LANDING, &cookie).await, is_in, "{origin}");
    }
    run.stop().await;
}

/// Without the proxy's word, with another or with two, from another address
/// than the proxy's, and with no proxy known: a site answers by its own name
/// alone, and each of these is answered alike.
#[tokio::test]
async fn a_name_of_the_proxy_s_needs_the_proxy() {
    let here = Run::start().await;
    let far = Run::by(json!({"address": "127.0.0.2", "word": WORD})).await;
    let alone = Run::by(Value::Null).await;
    let odd = Run::by(json!({"address": "127.0.0.1"})).await;
    let mut met = Vec::new();
    for (run, words) in [
        (&here, &[][..]),
        (&here, &[""]),
        (&here, &["another"]),
        (&here, &["5ec2e75ec2e75ec2e8"]),
        (&here, &[WORD, WORD]),
        (&far, &[WORD]),
        (&alone, &[WORD]),
        (&odd, &[WORD]),
    ] {
        let mut with = vec![("x-industry-caller", "192.0.2.7")];
        with.extend(words.iter().map(|w| ("x-industry-caller-word", *w)));
        for (first, path) in ASKED.into_iter().filter(|(_, path)| *path != "/health") {
            let name = format!("{first}.proxys");
            let got = all(&ask(run.port, &name, "GET", path, &with).await);
            assert_eq!(got.0, 404, "{name}: {}", got.2);
            met.push(got);
        }
        let own = ask(run.port, LANDING, "GET", "/", &with).await;
        assert_eq!(own.status, 200, "{}", own.body);
    }
    assert!(met.iter().all(|got| *got == met[0]), "{met:?}");
    for run in [here, far, alone, odd] {
        run.stop().await;
    }
}
