//! N4: U1a's file handlers (#53), served by the program. The asset cases
//! of the route snapshots must pass of the people's listener: the same
//! table U1a holds the server crate's arms to
//! (`crates/server/tests/it/files.rs`), now asked of the program over
//! the listener as Caddy writes it, each at the `Host` of the site that
//! serves it. And the arms hold their scoping: a host site knows the
//! ticket page's files alone, an annex view none yet (N5), a file is a
//! `GET` thing, and no file rides a `Host` that is nobody's site.

use std::io::Read;

use serde_json::Value;
use tehas_interface_pages::assets::{CHAT_CSS, TICKET_CSS};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::{Answer, Started, hello, hold_problem};

#[path = "../../../pages/tests/recorded/ticket_css.rs"]
mod ticket_css;

/// The `hello` of a whole release at `port`, as `hello` must name the
/// address and the program binds exactly what it says.
fn hello_at(port: u16) -> Value {
    hello(&format!("127.0.0.1:{port}"))
}

// Reading the listener, bytes and all.

/// One answer read whole and kept raw: a file is no text, and a gzip
/// answer is bytes until a test says what to make of them.
struct Raw {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Raw {
    fn header(&self, name: &str) -> Option<String> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.clone())
    }

    /// The answer as `hold_problem` reads one: status, kind, body.
    fn answer(&self) -> Answer {
        Answer {
            status: self.status,
            content_type: self.header("content-type").unwrap_or_default(),
            body: String::from_utf8_lossy(&self.body).into_owned(),
        }
    }
}

/// One request of the people's listener, as Caddy writes it: raw
/// HTTP/1.1, its `Host` of the test's choosing, a few headers of the
/// case's own, closed at the answer.
async fn ask(port: u16, host: &str, method: &str, path: &str, with: &[(&str, &str)]) -> Raw {
    let mut stream = TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("no people's listener");
    let mut request = format!("{method} {path} HTTP/1.1\r\nHost: {host}\r\n");
    for (name, value) in with {
        request.push_str(&format!("{name}: {value}\r\n"));
    }
    request.push_str("Connection: close\r\n\r\n");
    stream
        .write_all(request.as_bytes())
        .await
        .expect("no write");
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
    // A page-built answer may come streamed, which is chunked framing:
    // the file arms do not stream, but the reader holds the whole shape
    // of the listener's answers, so it undoes the framing when it is
    // there (the pile's rule, shared with the pages test).
    let chunked = headers
        .iter()
        .any(|(n, v)| n == "transfer-encoding" && v.eq_ignore_ascii_case("chunked"));
    let rest = &bytes[at + 4..];
    Raw {
        status,
        headers,
        body: if chunked {
            dechunk(rest)
        } else {
            rest.to_vec()
        },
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

/// One `GET` of the listener, with the named extra headers.
async fn get(port: u16, host: &str, path: &str, with: &[(&str, &str)]) -> Raw {
    ask(port, host, "GET", path, with).await
}

/// A file's answer, kept as far as the snapshot keeps it: the headers a
/// file's answer is held to, in the order the snapshot keeps them, its
/// entity tag held to its being set and not to its value (a hash of the
/// bytes), and a gzip answer decoded to the plain text it serves: the
/// same bytes the plain case pins.
#[derive(Clone, Debug, PartialEq)]
struct Got {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

fn got(raw: Raw) -> Got {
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
        if let Some(value) = raw.header(name) {
            headers.push((name.to_owned(), value));
        }
    }
    if raw.header("etag").is_some() {
        headers.push(("etag".to_owned(), "<set>".to_owned()));
    }
    let gzipped = raw.header("content-encoding").as_deref() == Some("gzip");
    let body = if gzipped {
        let mut plain = Vec::new();
        flate2::read::GzDecoder::new(&raw.body[..])
            .read_to_end(&mut plain)
            .expect("the gzip answer is no gzip");
        plain
    } else {
        raw.body
    };
    Got {
        status: raw.status,
        headers,
        body: String::from_utf8_lossy(&body).into_owned(),
    }
}

// The route snapshots, asked of the program.

/// One request of the recorded file cases: the snapshot's name, the
/// `Host` of the site that serves the file, its path, and the headers
/// the case asks with.
struct Case {
    name: &'static str,
    host: &'static str,
    path: &'static str,
    with: &'static [(&'static str, &'static str)],
}

fn case(
    name: &'static str,
    host: &'static str,
    path: &'static str,
    with: &'static [(&'static str, &'static str)],
) -> Case {
    Case {
        name,
        host,
        path,
        with,
    }
}

/// Every case of industry's table that asks for a file, each a `GET`, at
/// the `Host` of the site that serves it: the same table U1a holds the
/// server's arms to, now answered by the program. `%ETAG:<path>` stands
/// for the entity tag that asset answers with.
fn cases() -> Vec<Case> {
    vec![
        case("asset kit.js", "chat.example", "/kit.js", &[]),
        case("asset css", "chat.example", CHAT_CSS, &[]),
        case(
            "asset css gzip",
            "chat.example",
            CHAT_CSS,
            &[("accept-encoding", "gzip")],
        ),
        case(
            "asset not modified",
            "chat.example",
            "/industry-chat-bar.js",
            &[("if-none-match", "%ETAG:/industry-chat-bar.js")],
        ),
        case("host ticket css", "acme-host.example", TICKET_CSS, &[]),
    ]
}

/// The recorded answers, read as the snapshot keeps them: the same shape
/// [`got`] makes of an answer, so a case and its record are one type and
/// compare whole.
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
    let started = Started::against(hello_at).await;
    let records = recorded();
    let cases = cases();
    for c in &cases {
        let mut with: Vec<(&str, String)> = Vec::new();
        for (name, value) in c.with {
            let value = match value.strip_prefix("%ETAG:") {
                Some(path) => get(started.port, c.host, path, &[])
                    .await
                    .header("etag")
                    .expect("the file answers no entity tag"),
                None => (*value).to_owned(),
            };
            with.push((name, value));
        }
        let with: Vec<_> = with.iter().map(|(n, v)| (*n, v.as_str())).collect();
        let answer = got(get(started.port, c.host, c.path, &with).await);
        let (_, want) = records
            .iter()
            .find(|(name, _)| name == c.name)
            .unwrap_or_else(|| panic!("no recorded case {}", c.name));
        let mut want = want.clone();
        if c.path == CHAT_CSS {
            want.body = with_no_answer(&without_achievements(&want.body));
        }
        if c.path == TICKET_CSS {
            want.body = ticket_css::without_the_chat(&want.body);
        }
        assert_eq!(answer, want, "the case {}", c.name);
    }
    // No recorded answer that is a file is left out.
    for (name, want) in &records {
        let of_a_file = want.headers.iter().any(|(header, value)| {
            let kinds = ["text/javascript", "text/css", "image/", "font/"];
            header == "content-type" && kinds.iter().any(|k| value.starts_with(k))
        });
        let file = of_a_file || want.status == 304;
        assert_eq!(file, cases.iter().any(|c| c.name == *name), "{name}");
    }
    started.stop().await;
}

// The arms hold their scoping, of the listener.

/// The landing page's pages load the same scripts as the chat's, so its
/// site answers the same files: U1a's arm answers the chat and the
/// landing alike.
#[tokio::test]
async fn the_landing_site_answers_the_files_too() {
    let started = Started::against(hello_at).await;
    let raw = get(started.port, "industry.example", "/kit.js", &[]).await;
    assert_eq!(raw.status, 200, "the landing site answers no kit");
    let kind = raw.header("content-type").expect("no content type");
    assert!(kind.starts_with("text/javascript"), "{kind}");
    started.stop().await;
}

/// A host site knows the ticket page's files alone: the chat page's bar
/// script is not one of them (the ticket's own imports are — its
/// `ticket.js` pulls in the kit), and a file the site does not serve is
/// a page not landed yet, not a wrong address — 501, like any other
/// path of it.
#[tokio::test]
async fn a_host_site_answers_the_ticket_page_s_files_alone() {
    let started = Started::against(hello_at).await;
    let answer = started
        .get("acme-host.example", "/industry-chat-bar.js")
        .await;
    hold_problem(
        &answer,
        501,
        "not-implemented",
        "the site's pages are not served yet",
    );
    started.stop().await;
}

/// An annex view's files are the views' own, not the pages crate's
/// (N5): the site answers its files from the folder of the copies, and
/// a file's path of the pages is no path of a copy — the views' one
/// 404, with the one body every unknown path of that site has, not the
/// 501 a page not landed yet is.
#[tokio::test]
async fn an_annex_view_answers_the_views_own_one_404_for_the_pages_files() {
    let started = Started::against(hello_at).await;
    let answer = started.get("green-view.example", "/kit.js").await;
    assert_eq!(answer.status, 404, "{}", answer.body);
    assert_eq!(answer.content_type, "text/plain; charset=utf-8");
    assert_eq!(answer.body, "Not found.\n", "not the one body");
    started.stop().await;
}

/// The `Host` is judged before the path: a file's path under a Host that
/// is nobody's origin is no file, and no answer of a site rides along.
#[tokio::test]
async fn no_file_rides_a_stranger_s_host() {
    let started = Started::against(hello_at).await;
    let answer = started.get("nobody.example", "/kit.js").await;
    hold_problem(
        &answer,
        404,
        "no-site",
        "no site of this listener answers that Host",
    );
    started.stop().await;
}

/// A file is a `GET` thing: the server's table registers `GET` alone, so
/// a `POST` of a file's path is no file — it waits for the site's pages
/// like any other path of the site does.
#[tokio::test]
async fn a_file_is_a_get_thing() {
    let started = Started::against(hello_at).await;
    let raw = ask(started.port, "chat.example", "POST", "/kit.js", &[]).await;
    let answer = raw.answer();
    hold_problem(
        &answer,
        501,
        "not-implemented",
        "the site's pages are not served yet",
    );
    started.stop().await;
}
