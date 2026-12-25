//! The files the pages load, asked of a site that mounts them as industry
//! will: tehas-industry's route snapshots of them and what its tests ask of
//! them, then the names that are no file.

use std::collections::BTreeSet;
use std::io::Read as _;

use axum::Router;
use axum::body::Body;
use axum::extract::Request as AxumRequest;
use axum::http::Request;
use axum::response::Response;
use axum::routing::any;
use bytes::Bytes;
use http_body_util::BodyExt;
use hyper_util::client::legacy::connect::HttpConnector;
use interface_pages::assets::{
    CHAT_CSS, CHAT_JS, FILES, INDUSTRY_CHAT_TALK_RENDER_JS, KIT_JS, LANDING_JS, PAGES_CSS, PLAIN,
    SOLID_JS, THEME_BEESKNEES26_CSS, THEME_INDUSTRY_CSS, TICKET_CSS, TICKET_JS,
};
use interface_pages::pages;
use interface_site::theme;
use serde_json::Value;
use tehas_interface_routes::{Audience, Kind, Method, Registration, build};
use tehas_interface_server::{
    Handlers, Refusal, Site, asset_routes, gzip::gzip, h_asset, h_ticket_asset, modules,
    ticket_asset_routes,
};
use tower_service::Service;

use crate::{People, Registered, given, limits, part, refused, text};

#[path = "../../../pages/tests/recorded/ticket_css.rs"]
mod ticket_css;

/// The answer of the site's own pages to what is no file.
const ELSEWHERE: &str = "the rest of the site";

/// A site of these routes, each bound to its handler.
fn site(routes: Vec<Registration>, handlers: Handlers) -> Router {
    async fn other(_: AxumRequest) -> &'static str {
        ELSEWHERE
    }
    let site = Site::new(
        People::default(),
        Registered::default(),
        HttpConnector::new(),
        given(limits()),
        handlers.otherwise(any(other)),
    );
    let site = std::sync::Arc::new(site.expect("the site's origin"));
    site.serve(build(routes).expect("a table"))
        .expect("a good table");
    site.router()
}

/// The chat's site, or the landing's.
fn chat() -> Router {
    let routes = asset_routes(&part("core"));
    let bind = |h: Handlers, r: &Registration| h.bind(r.clone(), any(h_asset));
    let handlers = routes.iter().fold(Handlers::new(), bind);
    site(routes, handlers)
}

/// A factory's host site.
fn host() -> Router {
    let routes = ticket_asset_routes(&part("core"));
    let bind = |h: Handlers, r: &Registration| h.bind(r.clone(), any(h_ticket_asset));
    let handlers = routes.iter().fold(Handlers::new(), bind);
    site(routes, handlers)
}

/// A request with nobody signed in.
async fn ask(site: &Router, method: &str, path: &str, with: &[(&str, &str)]) -> Response {
    let mut request = Request::builder().method(method).uri(path);
    for (name, value) in with {
        request = request.header(*name, *value);
    }
    let request = request.body(Body::empty()).expect("a request");
    site.clone().call(request).await.expect("an answer")
}

/// An answer as industry's tests read one.
struct Page {
    status: u16,
    kind: String,
    cache: String,
    etag: String,
    encoding: String,
    vary: String,
    body: Bytes,
}

impl Page {
    fn text(&self) -> &str {
        std::str::from_utf8(&self.body).expect("text")
    }
}

async fn get_with(site: &Router, path: &str, with: &[(&str, &str)]) -> Page {
    let r = ask(site, "GET", path, with).await;
    let header = |name: &str| {
        let value = r.headers().get(name).map(|v| v.to_str().expect("text"));
        value.unwrap_or("").to_owned()
    };
    Page {
        status: r.status().as_u16(),
        kind: header("content-type"),
        cache: header("cache-control"),
        etag: header("etag"),
        encoding: header("content-encoding"),
        vary: header("vary"),
        body: r.into_body().collect().await.expect("a body").to_bytes(),
    }
}

async fn get(site: &Router, path: &str) -> Page {
    get_with(site, path, &[]).await
}

// The route snapshots.

/// A request as the table writes it.
struct Case {
    name: &'static str,
    site: Router,
    path: &'static str,
    with: &'static [(&'static str, &'static str)],
}

fn case(
    name: &'static str,
    site: fn() -> Router,
    path: &'static str,
    with: &'static [(&'static str, &'static str)],
) -> Case {
    Case {
        name,
        site: site(),
        path,
        with,
    }
}

/// Every case of industry's table that asks for a file, each a `GET`.
/// `%ETAG:<path>` stands for the entity tag that asset answers with.
fn cases() -> Vec<Case> {
    vec![
        case("asset kit.js", chat, "/kit.js", &[]),
        case("asset css", chat, CHAT_CSS, &[]),
        case(
            "asset css gzip",
            chat,
            CHAT_CSS,
            &[("accept-encoding", "gzip")],
        ),
        case(
            "asset not modified",
            chat,
            "/industry-chat-bar.js",
            &[("if-none-match", "%ETAG:/industry-chat-bar.js")],
        ),
        case("host ticket css", host, TICKET_CSS, &[]),
    ]
}

/// One recorded case, and an answer as the snapshot keeps it.
#[derive(Clone, Debug, PartialEq)]
struct Got {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

fn recorded() -> Vec<(String, Got)> {
    let text = include_str!("../../../pages/tests/fixtures/route-snapshots.json");
    let records: Vec<Value> = serde_json::from_str(text).expect("the route snapshot fixture");
    let one = |r: &Value| {
        let got = Got {
            status: r["status"].as_u64().expect("a status") as u16,
            headers: serde_json::from_value(r["headers"].clone()).expect("headers"),
            body: r["body"].as_str().expect("a body").to_owned(),
        };
        (r["name"].as_str().expect("a name").to_owned(), got)
    };
    records.iter().map(one).collect()
}

async fn read_answer(resp: Response) -> Got {
    let status = resp.status().as_u16();
    let mut headers = Vec::new();
    for name in [
        "content-type",
        "cache-control",
        "location",
        "x-content-type-options",
        "content-security-policy",
        "vary",
        "content-encoding",
    ] {
        if let Some(v) = resp.headers().get(name).and_then(|v| v.to_str().ok()) {
            headers.push((name.to_owned(), v.to_owned()));
        }
    }
    if resp.headers().contains_key("etag") {
        headers.push(("etag".to_owned(), "<set>".to_owned()));
    }
    // Compressed bytes depend on the compressor build, so a gzip answer
    // is decoded and kept as the plain text it serves, beside its
    // content-encoding header: the same bytes the plain case pins.
    let gzipped = resp
        .headers()
        .get("content-encoding")
        .and_then(|v| v.to_str().ok())
        == Some("gzip");
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let bytes = if gzipped {
        let mut plain = Vec::new();
        match flate2::read::GzDecoder::new(&bytes[..]).read_to_end(&mut plain) {
            Ok(_) => Bytes::from(plain),
            Err(_) => Bytes::from("<not gzip>"),
        }
    } else {
        bytes
    };
    Got {
        status,
        headers,
        body: String::from_utf8_lossy(&bytes).into_owned(),
    }
}

/// `chat.css` as industry recorded it, less the rules of the achievements
/// panel: they left this repository first (tehas-app/tehas-industry#3128), and
/// the recorded answers are industry's file, not edited here. This and [`with_no_answer`] are the
/// differences allowed. It goes at the sync that brings a recording without the
/// panel: then a cut finds nothing and fails.
fn without_achievements(css: &str) -> String {
    let (head, rest) = css
        .split_once("/* The achievements panel.")
        .expect("the recorded sheet has no achievements panel: drop this difference");
    let (_, tail) = rest
        .split_once("@media (max-width: 900px)")
        .expect("the narrow page's rules follow the panel's");
    let tail = format!("@media (max-width: 900px){tail}");
    let (gone, kept): (Vec<&str>, Vec<&str>) = tail
        .split_inclusive('\n')
        .partition(|line| line.starts_with("  .ach-"));
    assert_eq!(
        gone.len(),
        3,
        "the panel's rules on a narrow page: {gone:?}"
    );
    format!("{head}{}", kept.concat())
}

/// `css` with the rule of what a message without an answer says
/// (tehas-app/tehas-industry#3367), which industry's pages do not have. It goes
/// at the sync that brings a recording with the rule: then it is there twice.
fn with_no_answer(css: &str) -> String {
    let rule = ".msg .left { margin-top: 6px; font-size: max(var(--type-small), 12px); color: var(--text-quiet); }\n";
    let (head, rest) = css
        .split_once(".ask { background")
        .expect("the rules of a question follow those of a program's message");
    format!("{head}{rule}.ask {{ background{rest}")
}

#[tokio::test]
async fn every_file_answers_as_industry_recorded() {
    let records = recorded();
    let cases = cases();
    for c in &cases {
        let mut with = Vec::new();
        for (name, value) in c.with {
            let value = match value.strip_prefix("%ETAG:") {
                Some(path) => get(&c.site, path).await.etag,
                None => (*value).to_owned(),
            };
            with.push((*name, value));
        }
        let with: Vec<_> = with.iter().map(|(n, v)| (*n, v.as_str())).collect();
        let got = read_answer(ask(&c.site, "GET", c.path, &with).await).await;
        let found = records.iter().find(|(name, _)| name == c.name);
        let (_, want) = found.unwrap_or_else(|| panic!("no recorded case {}", c.name));
        let mut want = want.clone();
        if c.path == CHAT_CSS {
            want.body = with_no_answer(&without_achievements(&want.body));
        }
        if c.path == TICKET_CSS {
            want.body = ticket_css::without_the_chat(&want.body);
        }
        assert_eq!(got, want, "the case {}", c.name);
    }
    // No recorded answer that is a file is left out.
    for (name, got) in &records {
        let of_a_file = got.headers.iter().any(|(header, value)| {
            let kinds = ["text/javascript", "text/css", "image/", "font/"];
            header == "content-type" && kinds.iter().any(|k| value.starts_with(k))
        });
        let file = of_a_file || got.status == 304;
        assert_eq!(file, cases.iter().any(|c| c.name == name), "{name}");
    }
}

// What industry's tests ask of the files.

#[tokio::test]
async fn the_chat_page_s_files_are_served() {
    let s = chat();
    let js = get(&s, CHAT_JS).await;
    assert_eq!(js.status, 200);
    assert!(js.kind.starts_with("text/javascript"), "{}", js.kind);
    // Named by the hash of its bytes, it is kept for good.
    assert_eq!(js.cache, "public, max-age=31536000, immutable");
    // What it imports is asked for under its plain name, so it is checked
    // before each use, and costs no body while it reads the same.
    let talk = get(&s, "/industry-chat-talk.render.js").await;
    assert_eq!(talk.status, 200);
    assert!(talk.kind.starts_with("text/javascript"), "{}", talk.kind);
    assert_eq!(talk.cache, "no-cache");
    let hashed = get(&s, INDUSTRY_CHAT_TALK_RENDER_JS).await;
    assert_eq!(talk.body, hashed.body);
    assert!(!talk.etag.is_empty());
    let held = get_with(
        &s,
        "/industry-chat-talk.render.js",
        &[("if-none-match", &talk.etag)],
    )
    .await;
    assert_eq!(held.status, 304);
    assert!(held.body.is_empty());
    // The kit and Solid are served where the islands' imports point.
    for path in [
        "/vendor/tehas/host/fun/kit/island.js",
        "/vendor/tehas/host/fun/kit/state.js",
        "/vendor/tehas/host/fun/kit/vendor/solid.js",
    ] {
        let a = get(&s, path).await;
        assert_eq!(a.status, 200, "{path}");
        assert_eq!(a.cache, "no-cache", "{path}");
    }
    let solid = get(&s, "/vendor/tehas/host/fun/kit/vendor/solid.js").await;
    assert_eq!(solid.body, get(&s, SOLID_JS).await.body);
    for script in [js.text(), talk.text()] {
        assert!(!script.contains("innerHTML"));
        assert!(!script.contains("Markdown."));
    }
    assert!(talk.text().contains("Swap.nodes(r.html)"));
    assert!(talk.text().contains(">${r.text}</div>"));

    for css in [CHAT_CSS, THEME_BEESKNEES26_CSS, THEME_INDUSTRY_CSS] {
        let a = get(&s, css).await;
        assert_eq!(a.status, 200, "{css}");
        assert!(a.kind.starts_with("text/css"), "{css}: {}", a.kind);
    }
    // Of the factory dashboard's stylesheet, only the rules the pages share
    // with it, which is what its name holds the hash of.
    let pages = get(&s, PAGES_CSS).await;
    assert_eq!(pages.cache, "public, max-age=31536000, immutable");
    assert_eq!(pages.text(), theme::pages().unwrap());
    assert!(pages.text().starts_with("* { box-sizing: border-box; }"));
    assert!(!pages.text().contains(".topbar nav"));
    // The theme is the pinned tehas release's, naming its fonts where this
    // server keeps them, and every font it names is served.
    let theme = get(&s, THEME_BEESKNEES26_CSS).await;
    let theme = theme.text();
    assert_eq!(theme, theme::theme_at("/fonts/"));
    for (font, bytes) in theme::FONTS {
        assert!(theme.contains(&format!("url(\"/fonts/{font}\")")), "{font}");
        let a = get(&s, &format!("/fonts/{font}")).await;
        assert_eq!(a.status, 200, "{font}");
        assert_eq!(a.kind, "font/woff2", "{font}");
        assert_eq!(a.body, bytes, "{font}");
    }
    let ofl = get(&s, "/fonts/IBMPlex-OFL.txt").await;
    assert_eq!(ofl.status, 200);
    assert!(ofl.text().contains("SIL Open Font License"));

    let logo = get(&s, "/favicon.svg").await;
    assert_eq!(logo.status, 200);
    assert_eq!(logo.kind, "image/svg+xml");
    assert!(logo.text().starts_with("<svg"));
    // The wordmark is the pinned release's file, as it ships it.
    let word = get(&s, "/tehas-logotype.svg").await;
    assert_eq!(word.status, 200);
    assert_eq!(word.kind, "image/svg+xml");
    assert_eq!(word.body, theme::LOGOTYPE);
}

#[tokio::test]
async fn scripts_and_styles_go_out_gzip_to_a_browser_that_takes_it() {
    let s = chat();
    let takes = [("accept-encoding", "gzip, deflate, br")];
    let plain = include_bytes!("../../../pages/assets/chat.js");
    let js = get_with(&s, CHAT_JS, &takes).await;
    assert_eq!(js.status, 200);
    assert_eq!(js.encoding, "gzip");
    assert_eq!(js.vary, "accept-encoding");
    assert_eq!(js.cache, "public, max-age=31536000, immutable");
    assert_eq!(js.body, gzip(plain).unwrap());
    // Asked again, the same bytes: compressed once.
    let again = get_with(&s, CHAT_JS, &takes).await;
    assert_eq!(again.body, js.body);

    // Said in a second header, it is taken too.
    let twice = [("accept-encoding", "br"), ("accept-encoding", "gzip")];
    let js = get_with(&s, CHAT_JS, &twice).await;
    assert_eq!(js.encoding, "gzip");
    assert_eq!(js.body, again.body);

    // A browser that does not take gzip gets the file as it is.
    let js = get_with(&s, CHAT_JS, &[("accept-encoding", "br")]).await;
    assert_eq!(js.encoding, "");
    assert_eq!(js.vary, "accept-encoding");
    assert_eq!(&js.body[..], plain);

    // The theme goes out as served, its font paths rewritten, then packed.
    let theme = get_with(&s, THEME_BEESKNEES26_CSS, &takes).await;
    assert_eq!(theme.encoding, "gzip");
    let rewritten = theme::theme_at("/fonts/");
    assert_eq!(theme.body, gzip(rewritten.as_bytes()).unwrap());

    // A font and the favicon are not packed here.
    for path in [
        "/fonts/IBMPlexSans-400.woff2",
        "/favicon.svg",
        "/tehas-logotype.svg",
    ] {
        let a = get_with(&s, path, &takes).await;
        assert_eq!(a.encoding, "", "{path}");
    }
}

#[tokio::test]
async fn a_host_site_serves_the_ticket_page_s_files_alone() {
    let s = host();
    for path in [
        TICKET_JS,
        "/kit.js",
        "/swap.js",
        "/vendor/tehas/host/fun/kit/stream.js",
        "/vendor/tehas/host/fun/kit/press.js",
        "/industry-ticket.render.js",
        "/page-seen.js",
        "/page-seen.render.js",
        "/vendor/tehas/host/fun/kit/vendor/solid.js",
        THEME_BEESKNEES26_CSS,
        THEME_INDUSTRY_CSS,
        "/fonts/IBMPlexSans-400.woff2",
    ] {
        assert_eq!(get(&s, path).await.status, 200, "{path}");
    }
    for path in ["/", LANDING_JS, KIT_JS, "/api/factories"] {
        assert_eq!(get(&s, path).await.text(), ELSEWHERE, "{path}");
        let handler = any(h_ticket_asset).with_state(());
        let alone = Router::new().fallback_service(handler);
        assert_eq!(get(&alone, path).await.status, 404, "{path}");
    }
}

// The list, and the names that are not on it.

/// Every route is a file with the lookup's own bytes, and every file of the
/// list has a route.
#[tokio::test]
async fn the_routes_are_the_list() {
    type Lookup = fn(&str) -> Option<(&'static str, &'static [u8])>;
    let sites = [
        (asset_routes(&part("core")), chat(), pages::asset as Lookup),
        (
            ticket_asset_routes(&part("core")),
            host(),
            pages::ticket_asset,
        ),
    ];
    for (routes, site, lookup) in sites {
        for r in &routes {
            assert_eq!((r.kind, r.audience), (Kind::Core, Audience::Public));
            assert_eq!(r.methods, [Method::Get].into_iter().collect());
            let path = r.prefix.as_str();
            let (kind, bytes) = lookup(path).expect(path);
            let got = get(&site, path).await;
            assert_eq!((got.status, got.kind.as_str()), (200, kind), "{path}");
            assert_eq!(got.body, bytes, "{path}");
        }
        let paths: BTreeSet<_> = routes.iter().map(|r| r.prefix.as_str()).collect();
        assert_eq!(paths.len(), routes.len(), "a path twice");
        let named = FILES.iter().map(|a| a.path);
        for path in named.chain(PLAIN.iter().map(|(asked, _)| *asked)) {
            assert_eq!(paths.contains(path), lookup(path).is_some(), "{path}");
        }
    }
    let all = FILES.len() + PLAIN.len() + theme::FONTS.len() + 3;
    assert_eq!(asset_routes(&part("core")).len(), all);
}

/// `modules::plain` gives a script under its plain name the answer the asset
/// arm gives it, but for `nosniff`, which its caller adds, and the length.
#[tokio::test]
async fn the_two_answers_under_a_plain_name_agree() {
    let s = chat();
    let file = |path: &str| pages::asset(path).map(|(k, b)| (k, Bytes::from_static(b)));
    for (path, _) in PLAIN {
        let tag = get(&s, path).await.etag;
        for held in ["\"other\"", tag.as_str()] {
            let mut asked = hyper::HeaderMap::new();
            asked.insert("if-none-match", held.parse().unwrap());
            let plain = modules::plain(path, &PLAIN, file, &asked).expect(path);
            let arm = ask(&s, "GET", path, &[("if-none-match", held)]).await;
            assert_eq!(arm.status(), plain.status(), "{path}");
            let mut headers = arm.headers().clone();
            let sniff = headers.remove("x-content-type-options");
            assert_eq!(sniff.expect("nosniff"), "nosniff", "{path}");
            // axum says the length, as it does in industry.
            let length = headers.remove("content-length");
            assert_eq!(&headers, plain.headers(), "{path}");
            let body = plain.into_body().collect().await.unwrap().to_bytes();
            if let Some(length) = length {
                assert_eq!(length, body.len().to_string().as_str(), "{path}");
            }
            let arm = arm.into_body().collect().await.unwrap().to_bytes();
            assert_eq!(arm, body, "{path}");
        }
    }
}

/// Names that are near a file's and are none, as a path the site takes.
const NO_FILES: [&str; 24] = [
    "/",
    "/nothing.js",
    "/markdown.js",
    "/chat.css",
    "/chat.00000000.css",
    "/chat.C4943EF1.css",
    "/KIT.js",
    "/Kit.js",
    "/kit.js/",
    "/kit.js;v=1",
    "/kit",
    "/kit.js.gz",
    "/%6bit.js",
    "/favicon%20.svg",
    "/fonts",
    "/fonts/",
    "/fonts/ibmplexsans-400.woff2",
    "/fonts/IBMPlexSans-300.woff2",
    "/fonts/kit.js",
    "/fonts/MANIFEST",
    "/assets/kit.js",
    "/chat.test.html",
    "/vendor/tehas/PIN",
    "/crates/pages/assets/kit.js",
];

/// Paths that climb or hide something, which the site refuses before any
/// route.
const ODD: [&str; 12] = [
    "/%zz",
    "/.;/kit.js",
    "/../kit.js",
    "/fonts/../kit.js",
    "/fonts/../../../../etc/passwd",
    "/./kit.js",
    "//kit.js",
    "/fonts//IBMPlexSans-400.woff2",
    "/kit%2ejs",
    "/fonts%2fIBMPlexSans-400.woff2",
    "/fonts/%2e%2e/kit.js",
    "/kit.js%00",
];

#[tokio::test]
async fn only_a_name_on_the_list_is_a_file() {
    let s = chat();
    // The handler with no table before it, as industry's own router has it.
    let alone = Router::new().fallback(h_asset);
    let no_file = async |method: &str, path: &str| {
        let r = ask(&alone, method, path, &[("accept-encoding", "gzip")]).await;
        let got = read_answer(r).await;
        assert_eq!(got.status, 404, "{method} {path}");
        let headers = [
            ("content-type", "text/plain; charset=utf-8"),
            ("cache-control", "no-cache"),
            ("x-content-type-options", "nosniff"),
        ];
        let headers = headers.map(|(n, v)| (n.to_owned(), v.to_owned()));
        assert_eq!(got.headers, headers, "{method} {path}");
        let body = if method == "HEAD" { "" } else { "Not found.\n" };
        assert_eq!(got.body, body, "{method} {path}");
    };
    for path in NO_FILES {
        assert_eq!(get(&s, path).await.text(), ELSEWHERE, "{path}");
        no_file("GET", path).await;
    }
    for path in ODD {
        let answer = ask(&s, "GET", path, &[]).await;
        refused(answer, Refusal::Unplain, 400, "bad-request").await;
        no_file("GET", path).await;
    }
    for method in ["HEAD", "POST", "PUT", "DELETE", "OPTIONS", "get"] {
        for path in [CHAT_JS, "/kit.js", "/favicon.svg"] {
            let answer = ask(&s, method, path, &[]).await;
            assert_eq!(answer.status(), 200, "{method} {path}");
            let body = text(answer).await;
            let want = if method == "HEAD" { "" } else { ELSEWHERE };
            assert_eq!(body, want, "{method} {path}");
            no_file(method, path).await;
        }
    }
    // A query is no part of the name.
    let got = get(&s, "/kit.js?v=../../x").await;
    assert_eq!(got.body, get(&s, "/kit.js").await.body);
}
