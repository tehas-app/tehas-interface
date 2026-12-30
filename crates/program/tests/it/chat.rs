//! The chat's page and what it reads (tehas-app/tehas-interface#108), against
//! the recorded answers of the pages' own tests and over the fake industry.

use std::time::Duration;

use serde_json::json;
use tehas_interface_auth::NONCE;
use tehas_interface_fake_industry::{Answer, Frame, people};
use tehas_interface_pages::pages;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::plans::{OF_ONE, asked, hold_as_recorded, recorded};
use super::reader::hold_sign_in;
use super::sessions::ask;
use super::through_industry::{CHAT, LANDING, Run, handle, known, signed_out};
use super::{hold_problem, plans};

/// acme's data of the chat: the path here, the path at industry, the record.
const DATA: [(&str, &str, &str); 4] = [
    ("/api/factories", "/v1/factories", "chat api factories"),
    ("/api/acme/lines", "/v1/f/acme/lines", "chat lines"),
    ("/api/acme/queue", "/v1/f/acme/queue", "chat queue"),
    ("/api/acme/waits", "/v1/f/acme/waits", "chat waits"),
];

/// The program with the factories acme and beta, and the cookie of person-1 on
/// the chat's site.
pub(super) async fn start() -> (Run, String) {
    let (run, landing) = plans::start().await;
    let chat = run.session_on(CHAT, &landing).await;
    (run, chat)
}

/// The number of the account is on every page for its own person, once, and on
/// nobody else's. No browser is told that it still holds one: also not another
/// person's of the same login, and not by a tag that a page of nobody had.
#[tokio::test]
async fn an_account_s_number_is_on_its_own_person_s_pages_alone() {
    let (run, _) = start().await;
    let shown = "/acme/ticket/42";
    let nobodys = run.get(CHAT, shown, None).await;
    let tag = nobodys.header("etag").expect("a tag").to_owned();
    assert_eq!(nobodys.header("cache-control"), Some("no-cache"));
    let mut cookies = Vec::new();
    for (of, account) in [
        ('b', json!("4711")),
        ('c', json!("4712")),
        // Industry names none.
        ('d', json!(null)),
    ] {
        let mut who =
            json!({"login": "person-1", "handle": handle(of), "ends_at": people::ENDS_AT});
        if !account.is_null() {
            who["account"] = account;
        }
        run.fake()
            .record("POST", "/v1/people/exchange", Answer::json(&who));
        let landing = run.sign_in(LANDING).await;
        cookies.push((run.session_on(CHAT, &landing).await, landing));
    }
    let numbers = [Some("4711"), Some("4712"), None];
    for (host, path) in [
        (CHAT, "/chat"),
        (CHAT, "/chat/acme"),
        (CHAT, "/acme/ticket/42"),
        (LANDING, "/"),
        (LANDING, "/signin"),
        (LANDING, "/room"),
        (LANDING, "/f/acme/t/42"),
        (LANDING, "/factory/acme"),
        (LANDING, "/factory/acme/milestones"),
    ] {
        for ((chat, landing), number) in cookies.iter().zip(numbers) {
            let cookie = if host == CHAT { chat } else { landing };
            let with = [("cookie", cookie.as_str()), ("if-none-match", &tag)];
            for with in [&with[..1], &with] {
                let got = ask(run.port, host, "GET", path, with).await;
                assert_eq!(got.status, 200, "{path}: {}", got.body);
                assert_eq!(got.header("cache-control"), Some(OF_ONE), "{path}");
                assert_eq!(got.header("etag"), None, "{path}");
                let has: Vec<&str> = got.body.split(" data-account=\"").skip(1).collect();
                let has: Vec<&str> = has.iter().map(|h| h.split('"').next().unwrap()).collect();
                assert_eq!(has, Vec::from_iter(number), "{path}");
            }
        }
    }
    let with = [("if-none-match", tag.as_str())];
    let again = ask(run.port, CHAT, "GET", shown, &with).await;
    assert_eq!((again.status, again.body.as_str()), (304, ""));
    // Who holds another copy, as one from before the page changed, gets it whole.
    let with = [("if-none-match", "\"of-an-older-page\"")];
    let changed = ask(run.port, CHAT, "GET", shown, &with).await;
    assert_eq!(
        (changed.status, changed.header("etag")),
        (200, Some(tag.as_str()))
    );
    assert!(changed.body.contains("</html>"), "{}", changed.body);
    run.stop().await;
}

/// What industry answers on whether somebody may read acme.
fn reads(run: &Run, answer: Answer) {
    run.fake().record("GET", "/v1/people/reads/acme", answer);
}

fn says(word: &str) -> Answer {
    Answer::json(&json!({ "reads": word }))
}

/// The same page at each of its addresses, under the bar of that address. Its
/// links lead back to the landing site.
#[tokio::test]
async fn the_chat_page_is_as_recorded_under_the_person_s_bar() {
    let (run, cookie) = start().await;
    let own = |html: &str| {
        let from = html.find("<div id=\"app\"").expect("the page's own part");
        html[from..html.find("</noscript>").expect("its end")].to_owned()
    };
    let shell = pages::Shell::bar(Some("person-1"), Vec::new());
    let want = own(&pages::chat(Some("person-1"), Some(&shell)));
    let mut seen = Vec::new();
    for path in ["/", "/chat", "/chat/acme"] {
        let got = run.get(CHAT, path, Some(&cookie)).await;
        hold_as_recorded(&got, "chat /");
        assert_eq!(own(&got.body), want, "{path}");
        assert!(got.body.contains("data-login=\"person-1\""), "{path}");
        for link in ["/chat", "/factory/acme", "/factory/beta"] {
            let link = format!("href=\"http://{LANDING}{link}\"");
            assert!(got.body.contains(&link), "{path} {link}: {}", got.body);
        }
        seen.push(got.body);
    }
    assert_eq!(seen[0], seen[1], "the root's page marks another entry");
    run.stop().await;
}

/// The chat asks a visitor for a sign-in, also that of a public factory, and
/// industry hears of none of it.
#[tokio::test]
async fn a_visitor_sees_no_chat_of_a_public_factory() {
    let (run, _) = start().await;
    let before = run.fake().requests().len();
    let data = DATA.map(|(path, ..)| path);
    let pages = ["/", "/chat", "/chat/acme", WINDOW, "/api/acme/events"];
    for path in pages.into_iter().chain(data) {
        hold_sign_in(&run.get(CHAT, path, None).await, path);
    }
    hold_sign_in(&run.get(LANDING, "/chat/acme", None).await, "/chat/acme");
    assert_eq!(asked(&run, before), []);
    run.stop().await;
}

/// The data goes on byte for byte, and the call names the person it is for.
#[tokio::test]
async fn the_chat_s_data_is_what_industry_wrote() {
    let (run, cookie) = start().await;
    for (path, call, name) in DATA {
        // Spaces: what is read here would lose them.
        let body = format!(" {} ", recorded(name)["body"].as_str().expect("a body"));
        let answer = Answer::bytes(200, "application/json", body.clone());
        run.fake().record("GET", call, answer);
        let person = Some(handle('a'));
        let before = run.fake().requests().len();
        let got = run.get(CHAT, path, Some(&cookie)).await;
        hold_as_recorded(&got, name);
        assert_eq!(got.body, body, "{path}");
        let mut want = vec![(call.to_owned(), person.clone())];
        if path != "/api/factories" {
            want.insert(0, ("/v1/people/reads/acme".to_owned(), person));
        }
        assert_eq!(asked(&run, before), want, "{path}");
    }
    run.stop().await;
}

/// The lines after the one the page names. What is no number is refused, and
/// industry is not asked.
#[tokio::test]
async fn the_lines_go_on_after_the_one_named() {
    let (run, cookie) = start().await;
    let lines = "/v1/f/acme/lines";
    run.fake().record("GET", lines, Answer::json(&json!([])));
    let queries = || {
        let calls = run.fake().requests().into_iter();
        let calls = calls.filter(|c| c.path == lines).map(|c| c.query);
        calls.collect::<Vec<_>>()
    };
    for (query, goes) in [
        ("", None),
        ("?after=0", Some("after=0")),
        ("?after=41&x=1", Some("after=41")),
        ("?after=-3", Some("after=0")),
        ("?since=7", None),
        (
            "?after=9223372036854775807",
            Some("after=9223372036854775807"),
        ),
    ] {
        let path = format!("/api/acme/lines{query}");
        let got = run.get(CHAT, &path, Some(&cookie)).await;
        assert_eq!((got.status, got.body.as_str()), (200, "[]"), "{query}");
        let last = queries().pop().expect("a call");
        assert_eq!(last.unwrap_or_default(), goes.unwrap_or(""), "{query}");
    }
    let before = queries().len();
    for query in [
        "after=",
        "after=x",
        "after=1%30",
        "after=9223372036854775808",
    ] {
        let path = format!("/api/acme/lines?{query}");
        let got = run.get(CHAT, &path, Some(&cookie)).await;
        assert_eq!(got.status, 400, "{query}");
        let want = json!({
            "type": "urn:tehas:industry:bad-request",
            "title": "after is not a number",
            "status": 400,
        });
        let body: serde_json::Value = serde_json::from_str(&got.body).expect("a problem");
        assert_eq!(body, want, "{query}");
    }
    assert_eq!(queries().len(), before);
    run.stop().await;
}

/// Lines from the first one, where later ones were asked for, reach nobody: the
/// answer is as none, and the sign-in lives.
#[tokio::test]
async fn lines_from_the_first_are_no_answer_to_the_later_ones() {
    let (run, cookie) = start().await;
    let first = json!([{"seq": 1, "line": {"text": "the first of all"}}]);
    run.fake()
        .record("GET", "/v1/f/acme/lines", Answer::json(&first));
    let later = "/api/acme/lines?after=41";
    let got = run.get(CHAT, later, Some(&cookie)).await;
    let title = "industry is not answering";
    hold_problem(&got.line(), 503, "not-answering", title);
    assert!(!got.body.contains("the first of all"), "{}", got.body);
    assert!(run.is_in(CHAT, &cookie).await);
    let got = run.get(CHAT, "/api/acme/lines", Some(&cookie)).await;
    assert_eq!((got.status, got.body), (200, first.to_string()));
    run.stop().await;
}

/// Nothing of a private factory's chat is for who may not read it, or for whom
/// that cannot be found out, and industry is not asked for it.
#[tokio::test]
async fn nobody_reads_a_chat_without_the_right_to_it() {
    let (run, cookie) = start().await;
    for (_, call, _) in DATA {
        let secret = Answer::json(&json!(["a secret"]));
        run.fake().record("GET", call, secret);
    }
    for (answer, status) in [
        (says("no"), 403),
        (Answer::problem(503, "x", "x").odd(), 502),
    ] {
        reads(&run, answer);
        run.fake().record("GET", "/v1/known", known(&[]));
        for path in ["/chat/acme", DATA[1].0, DATA[2].0, DATA[3].0] {
            let before = run.fake().requests().len();
            let got = run.get(CHAT, path, Some(&cookie)).await;
            assert_eq!(got.status, status, "{path}");
            assert!(!got.body.contains("secret"), "{path}");
            hold_sign_in(&run.get(CHAT, path, None).await, path);
            let calls = asked(&run, before);
            assert!(calls.iter().all(|(c, _)| !c.contains("/f/")), "{calls:?}");
        }
    }
    run.stop().await;
}

/// A yes of 27 may be of what anybody reads of a public repository. The chat's page,
/// and the way to it, open to a signed-in person by their own right: what industry
/// says of them at a read of the chat decides, and nothing else that it answers there
/// shuts them. Every other page of the factory goes by the yes.
#[tokio::test]
async fn the_chat_s_page_opens_by_the_person_s_own_right() {
    const WHY: &str = "GitHub does not let you read the repository";
    let (run, chat) = start().await;
    let landing = run.sign_in(LANDING).await;
    reads(&run, says("yes"));
    let call = DATA[3].1;
    let problem = Answer::problem;
    for (answer, status, said) in [
        (problem(403, "forbidden", WHY), Some(403), WHY),
        (
            problem(403, "not-a-reader", "Of nobody."),
            Some(403),
            "This factory's pages are for those",
        ),
        (
            problem(503, "unsure", "Of nobody."),
            Some(502),
            "is still being checked",
        ),
        (
            problem(503, "no-way-to-tell", "Of nobody."),
            Some(502),
            "Whoever runs this industry can say why.",
        ),
        (problem(503, "not-read-yet", "Of nobody.").odd(), None, ""),
        (problem(503, "unavailable", "Of nobody."), None, ""),
        (problem(429, "busy", "Of nobody.").odd(), None, ""),
        (problem(404, "not-found", "Of nobody."), None, ""),
        (problem(500, "internal", "Of nobody."), None, ""),
        (Answer::json(&json!({})), None, ""),
        (Answer::never(), None, ""),
    ] {
        run.fake().record("GET", call, answer.clone());
        for (host, cookie, path, opens) in [
            (CHAT, &chat, "/chat/acme", 200),
            (LANDING, &landing, "/chat/acme", 303),
            (LANDING, &landing, "/factory/acme", 200),
            (CHAT, &chat, "/acme/ticket/42", 200),
        ] {
            let why = format!("{host}{path}: {answer:?}");
            let of_the_chat = path == "/chat/acme";
            let before = run.fake().arrived("GET", call);
            let got = run.get(host, path, Some(cookie)).await;
            let want = status.filter(|_| of_the_chat).unwrap_or(opens);
            assert_eq!(got.status, want, "{why}: {}", got.body);
            if want != opens {
                assert!(got.body.contains(said), "{why}: {}", got.body);
            }
            assert!(!got.body.contains("Of nobody."), "{why}");
            let asked = run.fake().arrived("GET", call) - before;
            assert_eq!(asked, usize::from(of_the_chat), "{why}");
            assert!(run.is_in(host, cookie).await, "{why}");
        }
    }
    // A browser has the page that asks again by itself, and a frame the problem.
    let unsure = problem(503, "unsure", "Of nobody.");
    run.fake().record("GET", call, unsure);
    for (host, cookie) in [(CHAT, &chat), (LANDING, &landing)] {
        for (dest, asks_again) in [("document", true), ("iframe", false)] {
            let with = [
                ("cookie", cookie.as_str()),
                ("accept", "text/html,*/*;q=0.8"),
                ("sec-fetch-dest", dest),
            ];
            let got = ask(run.port, host, "GET", "/chat/acme", &with).await;
            assert_eq!(got.status, 502, "{host} {dest}: {}", got.body);
            let is = got.body.contains("/page-again.");
            assert_eq!(is, asks_again, "{host} {dest}: {}", got.body);
        }
    }
    // Nobody signed in is asked about by the gate alone.
    let before = run.fake().arrived("GET", call);
    for host in [CHAT, LANDING] {
        run.get(host, "/chat/acme", None).await;
    }
    assert_eq!(run.fake().arrived("GET", call), before);
    // A sign-in that is over leads to a new one.
    run.fake().record("GET", call, signed_out());
    hold_sign_in(
        &run.get(CHAT, "/chat/acme", Some(&chat)).await,
        "/chat/acme",
    );
    assert!(!run.is_in(CHAT, &chat).await);
    run.stop().await;
}

/// An industry that does not answer is never an empty chat: the data is a 503,
/// and a refusal goes on with its status and its words.
#[tokio::test]
async fn a_silent_industry_is_not_an_empty_chat() {
    let (run, cookie) = start().await;
    for (path, call, _) in DATA {
        let refusal = r#"{"title": "Not now.", "status": 409, "more": 1}"#;
        let refused = Answer::bytes(409, "application/problem+json", refusal).odd();
        run.fake().record("GET", call, refused);
        let got = run.get(CHAT, path, Some(&cookie)).await;
        assert_eq!((got.status, got.body.as_str()), (409, refusal), "{path}");
        for answer in [
            Answer::bytes(500, "text/plain", "").odd(),
            Answer::bytes(200, "application/json", "[").broken_off(),
            Answer::bytes(200, "application/json", ""),
        ] {
            run.fake().record("GET", call, answer);
            let got = run.get(CHAT, path, Some(&cookie)).await;
            hold_problem(
                &got.line(),
                503,
                "not-answering",
                "industry is not answering",
            );
        }
    }
    // The page itself needs none of it.
    for quiet in ["/v1/known", "/v1/annexes", "/v1/factories"] {
        run.fake()
            .record("GET", quiet, Answer::problem(503, "x", "x").odd());
    }
    let got = run.get(CHAT, "/chat/acme", Some(&cookie)).await;
    assert_eq!(got.status, 200);
    run.stop().await;
}

/// A visitor's link to one line of a chat leads through the sign-in back to that
/// line.
#[tokio::test]
async fn a_link_to_a_line_leads_through_the_sign_in() {
    let (run, _) = start().await;
    let asked = "/auth/signin?back=%2Fchat%2Facme%23acme%2F41";
    let got = run.get(CHAT, asked, None).await;
    assert_eq!(got.status, 303, "{}", got.body);
    let state = run.last("/v1/people/link")["state"]
        .as_str()
        .map(str::to_owned);
    let begun = (state.expect("a state"), got.cookie(NONCE));
    let got = run.come_back(CHAT, "made-up-code", &begun).await;
    let to = got.header("location").expect("the way back");
    assert_eq!(to, format!("http://{CHAT}/chat/acme#acme/41"));
    run.stop().await;
}

/// `signed-out` on any of the reads ends the sign-in.
#[tokio::test]
async fn a_sign_in_that_is_gone_ends_with_the_read_that_says_so() {
    for (path, call, _) in DATA {
        let (run, cookie) = start().await;
        run.fake().record("GET", call, signed_out());
        let got = run.get(CHAT, path, Some(&cookie)).await;
        assert_eq!(got.status, 401, "{path}");
        assert!(!run.is_in(CHAT, &cookie).await, "{path}");
        run.stop().await;
    }
}

/// A name with no chat has no page and no data, and a press on what is read is
/// no route.
#[tokio::test]
async fn a_name_with_no_chat_has_nothing() {
    let (run, cookie) = start().await;
    for name in ["none", "ac%6De", "Acme"] {
        let before = run.fake().requests().len();
        let got = run.get(CHAT, &format!("/chat/{name}"), Some(&cookie)).await;
        assert_eq!((got.status, got.body.as_str()), (404, "Not found.\n"));
        for what in ["lines", "queue", "waits"] {
            let path = format!("/api/{name}/{what}");
            let got = run.get(CHAT, &path, Some(&cookie)).await;
            hold_as_recorded(&got, "chat api messages get");
        }
        let calls = asked(&run, before);
        assert!(calls.iter().all(|(c, _)| !c.contains("/f/")), "{calls:?}");
    }
    let with = [("cookie", cookie.as_str())];
    let got = ask(run.port, CHAT, "POST", "/api/acme/lines", &with).await;
    assert_eq!(got.status, 404);
    run.stop().await;
}

const EVENTS: &str = "/v1/f/acme/events";
const HERE: &str = r#"{"here":1,"holder":null,"you":"Viewer 1"}"#;
const FIRST: &str = r#"{"seq":41,"line":{}}"#;
const WINDOW: &str = "/api/acme/events?viewer=w1&tail=10000";

fn frame(id: Option<&str>, event: &str, data: &str) -> Frame {
    Frame::Event {
        id: id.map(str::to_owned),
        event: Some(event.to_owned()),
        data: data.to_owned(),
    }
}

/// What industry sends to a window that opens: who is here, then the lines.
fn opening() -> Answer {
    Answer::sse(&[
        frame(None, "presence", HERE),
        frame(Some("41"), "line", FIRST),
    ])
}

/// The body of a stream that has ended, out of its chunks.
fn unchunked(chunked: &str) -> String {
    let (mut body, mut rest) = (String::new(), chunked);
    while let Some((length, more)) = rest.split_once("\r\n") {
        let length = usize::from_str_radix(length, 16).expect("a chunk's length");
        body += &more[..length];
        rest = &more[length + "\r\n".len()..];
    }
    body
}

/// A window's stream on the chat's site, read as it comes.
struct Window {
    socket: TcpStream,
    read: String,
}

impl Window {
    async fn open(run: &Run, cookie: Option<&str>) -> Window {
        let mut socket = TcpStream::connect(("127.0.0.1", run.port)).await.unwrap();
        let cookie = cookie.map_or(String::new(), |c| format!("Cookie: {c}\r\n"));
        let ask = format!("GET {WINDOW} HTTP/1.1\r\nHost: {CHAT}\r\n{cookie}\r\n");
        socket.write_all(ask.as_bytes()).await.unwrap();
        let read = String::new();
        let mut window = Window { socket, read };
        window.until("\r\n\r\n").await;
        assert!(window.read.starts_with("HTTP/1.1 200"), "{}", window.read);
        window
    }

    /// Reads until `word` has come. Whether it came before the stream ended.
    async fn until(&mut self, word: &str) -> bool {
        while !self.read.contains(word) {
            let mut some = [0u8; 4096];
            match self.socket.read(&mut some).await {
                Ok(n) if n > 0 => self.read += &String::from_utf8_lossy(&some[..n]),
                _ => return false,
            }
        }
        true
    }

    /// How many lines have come so far, with all that is under way.
    async fn lines(&mut self) -> usize {
        let pause = Duration::from_millis(5);
        let mut some = [0u8; 4096];
        while let Ok(Ok(n)) = tokio::time::timeout(pause, self.socket.read(&mut some)).await {
            if n == 0 {
                break;
            }
            self.read += &String::from_utf8_lossy(&some[..n]);
        }
        self.read.matches("event: line").count()
    }

    /// Whether the stream ends, on a slow host too.
    async fn ends(&mut self) -> bool {
        let end = self.until("\r\n0\r\n\r\n");
        tokio::time::timeout(Duration::from_secs(12), end)
            .await
            .is_ok_and(|ended| ended)
    }
}

/// Every event goes on as industry wrote it, with its id, and the call names
/// the person and the window. The answer is a stream's, as recorded.
#[tokio::test]
async fn the_stream_is_industry_s_event_by_event() {
    let (run, cookie) = start().await;
    let end = frame(Some("42"), "line", "{\"seq\":42,\n\"line\":{}}");
    let silent = Frame::Comment(" keep".to_owned());
    let whole = Answer::sse(&[
        frame(None, "presence", HERE),
        frame(Some("41"), "line", FIRST),
        silent,
        frame(None, "queue", "{}"),
        end,
    ]);
    let half = whole.clone().and_then_bytes("id: 43\nevent: line\ndata: {");
    for answer in [whole, half] {
        run.fake().record("GET", EVENTS, answer);
        let before = run.fake().requests().len();
        let got = run.get(CHAT, WINDOW, Some(&cookie)).await;
        hold_as_recorded(&got, "chat api ticket events");
        let want = format!(
            "event: presence\ndata: {HERE}\n\nid: 41\nevent: line\ndata: {FIRST}\n\n\
             event: queue\ndata: {{}}\n\n\
             id: 42\nevent: line\ndata: {{\"seq\":42,\ndata: \"line\":{{}}}}\n\n"
        );
        assert_eq!(unchunked(&got.body), want);
        let calls = run.fake().requests().split_off(before);
        let [reads, events] = calls.as_slice() else {
            panic!("{calls:?}");
        };
        assert_eq!(reads.path, "/v1/people/reads/acme");
        assert_eq!(events.path, EVENTS);
        assert_eq!(events.query.as_deref(), Some("tail=10000"));
        assert_eq!(events.header("x-industry-viewer"), Some("w1"));
        let who = handle('a');
        assert_eq!(events.header("x-industry-person"), Some(who.as_str()));
        assert_eq!(events.header("last-event-id"), None);
    }
    run.stop().await;
}

/// Where a stream begins, by its address and by the browser's last event, and
/// the words for what cannot be read. Industry is not asked then.
#[tokio::test]
async fn a_stream_begins_where_the_page_says() {
    let (run, cookie) = start().await;
    run.fake().record("GET", EVENTS, opening());
    let get = async |query: &str, last: Option<&str>| {
        let path = format!("/api/acme/events?{query}");
        let mut with = vec![("cookie", cookie.as_str())];
        with.extend(last.map(|id| ("last-event-id", id)));
        ask(run.port, CHAT, "GET", &path, &with).await
    };
    for (query, last, asks, goes_on) in [
        ("viewer=w1", None, "", None),
        ("viewer=w1&tail=20000", None, "tail=10000", None),
        ("viewer=w1&tail=5&after=7", None, "after=7", None),
        ("viewer=w1&after=-1", None, "after=0", None),
        ("viewer=w1&after=7", Some("41"), "after=41", Some("41")),
        ("viewer=w1&after=x", Some("41"), "after=41", Some("41")),
        ("viewer=w1", Some("-5"), "after=0", Some("0")),
    ] {
        let got = get(query, last).await;
        assert_eq!(got.status, 200, "{query}: {}", got.body);
        let call = run.fake().requests().pop().expect("a call");
        assert_eq!(call.query.as_deref().unwrap_or(""), asks, "{query}");
        assert_eq!(call.header("last-event-id"), goes_on, "{query}");
    }
    let before = run
        .fake()
        .requests()
        .iter()
        .filter(|c| c.path == EVENTS)
        .count();
    let long = format!("viewer={}", "w".repeat(65));
    for (query, last, why) in [
        ("tail=1", None, "viewer is missing or not a viewer id"),
        ("viewer=", None, "viewer is missing or not a viewer id"),
        ("viewer=a%20b", None, "viewer is missing or not a viewer id"),
        (&long, None, "viewer is missing or not a viewer id"),
        ("viewer=w1&after=x", None, "after is not a number"),
        ("viewer=w1&after=7", Some("x"), "after is not a number"),
        ("viewer=w1&tail=-1", None, "tail is not a number"),
    ] {
        let got = get(query, last).await;
        hold_as_recorded(&got, "chat events");
        assert!(got.body.contains(why), "{query}: {}", got.body);
    }
    let after = run
        .fake()
        .requests()
        .iter()
        .filter(|c| c.path == EVENTS)
        .count();
    assert_eq!(after, before);
    run.stop().await;
}

/// An old number of a line opens nothing: each stream asks for the right to
/// read, and nobody without it gets a word of the chat.
#[tokio::test]
async fn an_old_event_number_opens_nothing() {
    let (run, cookie) = start().await;
    run.fake().record("GET", EVENTS, opening());
    let with = [("cookie", cookie.as_str()), ("last-event-id", "1")];
    let got = ask(run.port, CHAT, "GET", WINDOW, &with).await;
    assert!(got.body.contains("\"seq\":41"), "{}", got.body);
    for (answer, status) in [
        (says("no"), 403),
        (Answer::problem(503, "x", "x").odd(), 502),
    ] {
        reads(&run, answer);
        run.fake().record("GET", "/v1/known", known(&[]));
        let before = run.fake().requests().len();
        for with in [&with[..], &with[1..]] {
            let got = ask(run.port, CHAT, "GET", WINDOW, with).await;
            let status = if with.len() == 2 { status } else { 401 };
            assert_eq!(got.status, status, "{}", got.body);
            assert!(!got.body.contains("seq"), "{}", got.body);
        }
        let calls = asked(&run, before);
        assert!(calls.iter().all(|(c, _)| c != EVENTS), "{calls:?}");
    }
    run.stop().await;
}

/// A stream that says nothing is no stream: the page hears that industry does
/// not answer, and not that there is nothing in the chat.
#[tokio::test]
async fn a_stream_that_says_nothing_is_an_industry_that_does_not_answer() {
    let (run, cookie) = start().await;
    let nothing = || Answer::bytes(200, "text/event-stream", ": keep\n\n");
    for answer in [
        nothing().left_open(),
        nothing(),
        nothing().broken_off(),
        Answer::bytes(503, "text/plain", "").odd(),
        Answer::bytes(200, "application/json", "{}").odd(),
    ] {
        run.fake().record("GET", EVENTS, answer);
        let asked = run.get(CHAT, WINDOW, Some(&cookie));
        let soon = tokio::time::timeout(Duration::from_secs(10), asked).await;
        let got = soon.expect("the page is told while it waits");
        hold_problem(
            &got.line(),
            503,
            "not-answering",
            "industry is not answering",
        );
    }
    let title = "The chat is not kept here.";
    let refused = Answer::problem(404, "not-found", title);
    run.fake().record("GET", EVENTS, refused);
    let got = run.get(CHAT, WINDOW, Some(&cookie)).await;
    assert_eq!(got.status, 404);
    assert!(got.body.contains(title), "{}", got.body);
    run.fake().record("GET", EVENTS, signed_out());
    let got = run.get(CHAT, WINDOW, Some(&cookie)).await;
    assert_eq!(got.status, 401);
    assert!(!run.is_in(CHAT, &cookie).await);
    run.stop().await;
}

/// A stream ends with its session, a quiet one and one that talks. Once the
/// person is told that they are signed out no line comes but one that was under
/// way.
#[tokio::test]
async fn a_stream_ends_with_its_session() {
    let talks = opening().again(Duration::from_millis(20));
    for answer in [opening().left_open(), talks] {
        let (run, cookie) = start().await;
        run.fake().record("GET", EVENTS, answer);
        let mut window = Window::open(&run, Some(&cookie)).await;
        assert!(window.until("\"seq\":41").await);
        // Past the first look at the session, so that the next is far off.
        tokio::time::sleep(Duration::from_millis(200)).await;
        run.sign_out(CHAT, &cookie).await;
        let lines = window.lines().await;
        assert!(window.ends().await, "it goes on: {}", window.read);
        let more = window.lines().await - lines;
        assert!(more <= 1, "{more} lines more: {}", window.read);
        until(|| run.fake().streams() == 0).await;
        run.stop().await;
    }
}

/// A person who signs out before industry says its first word gets none of it.
#[tokio::test]
async fn a_sign_out_before_the_first_word_leaves_nothing_to_say() {
    let (run, cookie) = start().await;
    let late = opening().left_open().after(Duration::from_millis(1500));
    run.fake().record("GET", EVENTS, late);
    let got = run.get(CHAT, WINDOW, Some(&cookie));
    let out = async {
        while run.fake().arrived("GET", EVENTS) == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        run.sign_out(CHAT, &cookie).await;
    };
    let both = async { tokio::join!(got, out) };
    let (got, ()) = tokio::time::timeout(Duration::from_secs(20), both)
        .await
        .expect("it ends with the sign-in");
    assert!(!got.body.contains("event:"), "{}", got.body);
    run.stop().await;
}

/// A quiet stream gets a comment before a proxy would close it. The looks at the
/// right meanwhile name the person, so a private chat stays open to its reader.
#[tokio::test]
async fn a_quiet_stream_stays_open_for_its_reader() {
    let (run, cookie) = start().await;
    run.fake().record("GET", EVENTS, opening().left_open());
    let mut window = Window::open(&run, Some(&cookie)).await;
    assert!(window.until("\"seq\":41").await);
    let kept = tokio::time::timeout(Duration::from_secs(20), window.until(": keep\n")).await;
    assert!(kept.is_ok_and(|kept| kept), "{}", window.read);
    let calls = asked(&run, 0).into_iter();
    let looks: Vec<_> = calls
        .filter(|(path, _)| path == "/v1/people/reads/acme")
        .map(|(_, who)| who)
        .collect();
    assert!(looks.len() > 2, "{looks:?}");
    let person = Some(handle('a'));
    assert!(looks.iter().all(|who| *who == person), "{looks:?}");
    drop(window);
    run.stop().await;
}

/// The bar of the chat's pages names no factory that the person may not read.
#[tokio::test]
async fn the_bar_names_no_private_factory() {
    let (run, cookie) = start().await;
    reads(&run, says("no"));
    run.fake().record("GET", "/v1/known", known(&["beta"]));
    for path in ["/", "/chat", "/chat/beta"] {
        let got = run.get(CHAT, path, Some(&cookie)).await;
        assert_eq!(got.status, 200, "{path}: {}", got.body);
        assert!(!got.body.contains("acme"), "{path}: {}", got.body);
        assert!(got.body.contains("/factory/beta"), "{path}");
    }
    run.stop().await;
}

/// It ends when the person may read no more, or nobody can say so.
#[tokio::test]
async fn a_stream_ends_with_the_right_to_read() {
    for answer in [says("no"), Answer::problem(503, "x", "x").odd()] {
        let (run, cookie) = start().await;
        let talks = opening().again(Duration::from_millis(20));
        run.fake().record("GET", EVENTS, talks);
        let mut window = Window::open(&run, Some(&cookie)).await;
        assert!(window.until("\"seq\":41").await);
        reads(&run, answer);
        assert!(window.ends().await, "it goes on");
        until(|| run.fake().streams() == 0).await;
        assert!(run.is_in(CHAT, &cookie).await);
        run.stop().await;
    }
}

/// A window that closes is here no more: industry's stream ends with it.
#[tokio::test]
async fn a_closed_window_leaves_the_chat() {
    let (run, cookie) = start().await;
    run.fake().record("GET", EVENTS, opening().left_open());
    let mut window = Window::open(&run, Some(&cookie)).await;
    assert!(window.until("\"seq\":41").await);
    assert_eq!(run.fake().streams(), 1);
    drop(window);
    until(|| run.fake().streams() == 0).await;
    run.stop().await;
}

/// Waits until `done`, for two seconds at the most.
async fn until(done: impl Fn() -> bool) {
    let wait = async {
        while !done() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    let waited = tokio::time::timeout(Duration::from_secs(2), wait).await;
    assert!(waited.is_ok(), "it did not come to pass");
}

/// A stream that breaks off is no event that is too large: the page asks again
/// from the last line it has.
#[tokio::test]
async fn a_stream_that_breaks_is_not_told_as_too_large() {
    let (run, cookie) = start().await;
    run.fake().record("GET", EVENTS, opening().broken_off());
    let mut window = Window::open(&run, Some(&cookie)).await;
    assert!(window.ends().await, "{}", window.read);
    assert!(window.read.contains("\"seq\":41"), "{}", window.read);
    assert!(!window.read.contains("event: failed"), "{}", window.read);
    run.stop().await;
}

/// An event that is too large is said to be, and the stream ends there with
/// nothing of what follows, so that the page does not take the rest for all.
#[tokio::test]
async fn an_event_that_is_too_large_is_told_and_ends_the_stream() {
    let (run, cookie) = start().await;
    // The id and the name count too.
    let room = (8 << 20) - "42".len() - "line".len();
    for (length, fits) in [(room, true), (room + 1, false)] {
        let long = "x".repeat(length);
        let answer = Answer::sse(&[
            frame(None, "presence", "{}"),
            // Without the mark it is an event like any other.
            frame(None, "failed", "{\"error\":\"Not now.\"}"),
            frame(Some("42"), "line", &long),
            frame(Some("43"), "line", "after"),
        ]);
        run.fake().record("GET", EVENTS, answer);
        let got = run.get(CHAT, WINDOW, Some(&cookie)).await;
        assert_eq!(got.status, 200);
        let body = unchunked(&got.body);
        assert!(body.contains("event: failed\ndata: {\"error\":\"Not now.\"}\n\n"));
        assert_eq!(body.contains("data: after\n"), fits, "{length}");
        assert_eq!(body.contains("id: 42\n"), fits, "{length}");
        let told = "event: failed\ndata: {\"error\":\"Part of this chat could not be shown, \
             as it is too large. What came after it is not shown either.\",\"last\":true}\n\n";
        assert_eq!(body.ends_with(told), !fits, "{length}");
    }
    run.stop().await;
}

/// The same, when it is the first thing that industry says.
#[tokio::test]
async fn a_first_event_that_is_too_large_is_the_last_word() {
    let (run, cookie) = start().await;
    let long = "x".repeat(8 << 20);
    let answer = Answer::sse(&[frame(None, "presence", &long)]);
    run.fake().record("GET", EVENTS, answer);
    let got = run.get(CHAT, WINDOW, Some(&cookie)).await;
    assert_eq!(got.status, 200);
    let body = unchunked(&got.body);
    assert!(body.starts_with("event: failed\ndata: "), "{body}");
    assert!(body.ends_with("\"last\":true}\n\n"), "{body}");
    assert_eq!(body.matches("event: ").count(), 1);
    run.stop().await;
}

/// The chat's stream is one of the live streams of a person, and industry is not
/// asked for one that finds no place.
#[tokio::test]
async fn a_chat_s_stream_has_a_place() {
    let (run, cookie) = start().await;
    run.fake().record("GET", EVENTS, opening().left_open());
    let mut open = Vec::new();
    for _ in 0..24 {
        open.push(Window::open(&run, Some(&cookie)).await);
    }
    let asked = run.fake().arrived("GET", EVENTS);
    let got = run.get(CHAT, WINDOW, Some(&cookie));
    let got = tokio::time::timeout(Duration::from_secs(5), got).await;
    let got = got.expect("one more was opened");
    assert_eq!(got.status, 429, "{}", got.body);
    assert_eq!(run.fake().arrived("GET", EVENTS), asked);
    open.pop();
    for _ in 0..200 {
        let one = run.get(CHAT, WINDOW, Some(&cookie));
        let one = tokio::time::timeout(Duration::from_millis(300), one).await;
        if one.is_err() {
            drop(open);
            return run.stop().await;
        }
    }
    panic!("no place came free");
}

/// Why industry shows no next start reaches the page as industry says it, and an
/// answer without it has none.
#[tokio::test]
async fn why_no_next_start_is_shown_reaches_the_page() {
    let (run, cookie) = start().await;
    let mut queue = json!({"order": {"priority": [], "epics": [], "loose": []},
        "view": {"epics": {}, "loose": {}}, "next": [], "held": {}, "paused": null,
        "generatedAt": "2026-11-01T12:00:00Z", "age": 0});
    for why in [Some("Which slots are free is <b>not</b> known."), None] {
        match why {
            Some(why) => queue["unsure"] = json!(why),
            None => drop(queue.as_object_mut().expect("fields").remove("unsure")),
        }
        run.fake()
            .record("GET", "/v1/f/acme/queue", Answer::json(&queue));
        let got = run.get(CHAT, "/api/acme/queue", Some(&cookie)).await;
        assert_eq!(got.status, 200, "{}", got.body);
        let got: serde_json::Value = serde_json::from_str(&got.body).expect("JSON");
        assert_eq!(got, queue);
    }
    run.stop().await;
}

/// A person has two answers with lines on their way, and a third is told so with
/// nothing asked of industry. The rest of the chat has places of its own.
#[tokio::test]
async fn few_answers_with_lines_are_held_at_once() {
    let (run, cookie) = start().await;
    let lines = "/v1/f/acme/lines";
    let slow = Answer::json(&json!([])).after(Duration::from_secs(2));
    run.fake().record("GET", lines, slow);
    let ask = || run.get(CHAT, "/api/acme/lines", Some(&cookie));
    let third = async {
        until(|| run.fake().arrived("GET", lines) == 2).await;
        let queue = run.get(CHAT, "/api/acme/queue", Some(&cookie)).await;
        (ask().await, queue.status)
    };
    let (one, two, (three, queue)) = tokio::join!(ask(), ask(), third);
    assert_eq!([one.status, two.status, three.status], [200, 200, 429]);
    assert_eq!(three.header("retry-after"), Some("2"));
    assert_ne!(queue, 429);
    assert_eq!(run.fake().arrived("GET", lines), 2);
    assert_eq!(ask().await.status, 200);
    run.stop().await;
}

/// Such an answer has its place until it has left, also when nobody reads it.
#[tokio::test]
async fn lines_that_nobody_reads_keep_their_place() {
    let (run, cookie) = start().await;
    let long = Answer::json(&json!(["x".repeat(16 << 20)]));
    run.fake().record("GET", "/v1/f/acme/lines", long);
    let mut held = Vec::new();
    for _ in 0..2 {
        let mut s = TcpStream::connect(("127.0.0.1", run.port)).await.unwrap();
        let ask =
            format!("GET /api/acme/lines HTTP/1.1\r\nHost: {CHAT}\r\nCookie: {cookie}\r\n\r\n");
        s.write_all(ask.as_bytes()).await.unwrap();
        let mut head = [0u8; 12];
        s.read_exact(&mut head).await.unwrap();
        assert_eq!(&head, b"HTTP/1.1 200");
        held.push(s);
    }
    let ask = || run.get(CHAT, "/api/acme/lines", Some(&cookie));
    assert_eq!(ask().await.status, 429);
    drop(held);
    for _ in 0..200 {
        if ask().await.status == 200 {
            return run.stop().await;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("no place came free");
}
