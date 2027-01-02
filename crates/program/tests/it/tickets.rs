//! The ticket page on each site, its data and its events, over a fake industry
//! (tehas-app/tehas-interface#108).

use std::time::Duration;

use serde_json::{Value, json};
use tehas_interface_auth::NONCE;
use tehas_interface_fake_industry::{Answer, Frame, Seen};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;

use super::plans::{OF_ONE, of_one};
use super::sessions::{Got, ask};
use super::through_industry::{CHAT, HOST, LANDING, Run, account_of, handle, signed_out};
use super::unmarked;

/// Each site with the paths of a ticket's page and of its data there.
const SITES: [(&str, &str, &str); 3] = [
    (LANDING, "/f/acme/t/", "/api/acme/ticket/"),
    (CHAT, "/acme/ticket/", "/api/acme/ticket/"),
    (HOST, "/ticket/", "/api/ticket/"),
];

const TICKET: &str = "/v1/f/acme/ticket/42";
const EVENTS: &str = "/v1/f/acme/ticket/42/events";

/// The program with the factory acme, and jules signed in on each site, in the
/// order of [`SITES`].
async fn signed_in() -> (Run, [String; 3]) {
    let run = Run::with(&["acme"]).await;
    let known = json!({
        "factories": ["acme", "quiet"],
        "repos": {"acme": "example/acme", "quiet": "example/quiet"},
        "endpoints": [],
    });
    run.fake().record("GET", "/v1/known", Answer::json(&known));
    run.signs_in("jules", &handle('a'));
    let landing = run.sign_in(LANDING).await;
    let chat = run.session_on(CHAT, &landing).await;
    let host = run.session_on(HOST, &landing).await;
    (run, [landing, chat, host])
}

fn says(run: &Run, factory: &str, word: &str) {
    let path = format!("/v1/people/reads/{factory}");
    let answer = Answer::json(&json!({ "reads": word }));
    run.fake().record("GET", &path, answer);
}

/// The calls about a ticket that industry has got.
fn of_tickets(run: &Run) -> Vec<Seen> {
    let mut calls = run.fake().requests();
    calls.retain(|c| c.path.contains("/ticket/"));
    calls
}

/// The answer industry recorded under `name`.
fn recorded(name: &str) -> Got {
    let text = include_str!("../../../pages/tests/fixtures/route-snapshots.json");
    let all: Vec<Value> = serde_json::from_str(text).expect("the recorded answers");
    let one = all.iter().find(|r| r["name"] == name).expect("a recording");
    Got {
        status: one["status"].as_u64().unwrap() as u16,
        headers: serde_json::from_value(one["headers"].clone()).unwrap(),
        body: one["body"].as_str().unwrap().to_owned(),
    }
}

/// The headers of a record as an answer for a person has them.
fn of_a_person(record: &Got) -> Vec<(String, String)> {
    let mut all = headers(record);
    of_one(&mut all);
    all
}

/// The names and values of the headers, sorted, less those of the wire. The
/// value of an entity tag is its page's own.
fn headers(got: &Got) -> Vec<(String, String)> {
    let mut all = got.headers.clone();
    all.retain(|(name, _)| {
        !["date", "content-length", "connection", "transfer-encoding"].contains(&name.as_str())
    });
    for (name, value) in &mut all {
        if name == "etag" {
            "<set>".clone_into(value);
        }
    }
    all.sort();
    all
}

/// The text with what changes from build to build struck out: the hash in an
/// asset's name.
fn plain(text: &str) -> String {
    let hash = |part: &str| part.len() == 8 && part.bytes().all(|b| b.is_ascii_hexdigit());
    let parts: Vec<&str> = text.split('.').filter(|part| !hash(part)).collect();
    parts.join(".")
}

/// The page as industry recorded it, but for the one menu with the row of the factory's
/// pages, which this repository drew into the recording, the factory's name and a second
/// factory in the bar, on each site: the headers, and every line of the page for
/// a person. The right to read is asked once for it.
#[tokio::test]
async fn the_page_is_the_recorded_one_on_every_site() {
    let (run, cookies) = signed_in().await;
    let version = format!("tehas industry v{}", "2.3.0-ui.1");
    let page =
        include_str!("../fixtures/ticket-page.html").replace("tehas industry v{version}", &version);
    let page = page.replace("data-adapter=\"GitHub\"", "data-adapter=\"Example Forge\"");
    // The recording is of a person whose account industry did not name.
    let account = format!(
        "data-login=\"jules\" data-account=\"{}\"",
        account_of("jules")
    );
    let page = page.replace("data-login=\"jules\"", &account);
    let away = page.replace(
        "class=\"shell-nav-btn\" href=\"/",
        "class=\"shell-nav-btn\" href=\"http://industry.example/",
    );
    let away = away.replace(
        "aria-current=\"page\" href=\"/",
        "aria-current=\"page\" href=\"http://industry.example/",
    );
    let away = away.replace(
        "class=\"tab\" href=\"/",
        "class=\"tab\" href=\"http://industry.example/",
    );
    let host = away.replace(
        "data-api=\"/api/acme/ticket/42\"",
        "data-api=\"/api/ticket/42\"",
    );
    let records = ["shell ticket page", "chat ticket page", "host ticket"];
    let pages = [page, away, host];
    for (i, (site, path, _)) in SITES.into_iter().enumerate() {
        let before = run.fake().requests().len();
        let got = run.get(site, &format!("{path}42"), Some(&cookies[i])).await;
        let calls = run.fake().requests().into_iter().skip(before);
        let reads = calls.filter(|c| c.path.contains("/reads/")).count();
        assert_eq!(reads, 1, "{site}");
        let record = recorded(records[i]);
        assert_eq!(got.status, record.status, "{site}");
        assert_eq!(headers(&got), of_a_person(&record), "{site}");
        let (is, was) = (plain(&unmarked(&got.body)), plain(&pages[i]));
        for (is, was) in is.lines().zip(was.lines()) {
            assert_eq!(is, was, "{site}");
        }
        assert_eq!(is.lines().count(), was.lines().count(), "{site}");
    }
    assert!(
        of_tickets(&run).is_empty(),
        "the page asks nothing of its ticket"
    );
    run.stop().await;
}

/// The data goes through as industry wrote it, for the person who asks.
#[tokio::test]
async fn the_data_is_industry_s_own_on_every_site() {
    let (run, cookies) = signed_in().await;
    let record = recorded("chat api ticket");
    let answer = Answer::bytes(200, "application/json", record.body.clone());
    run.fake().record("GET", TICKET, answer);
    for (i, (site, _, api)) in SITES.into_iter().enumerate() {
        let got = run.get(site, &format!("{api}42"), Some(&cookies[i])).await;
        assert_eq!(got.status, 200, "{site}: {}", got.body);
        assert_eq!(headers(&got), of_a_person(&record), "{site}");
        assert_eq!(got.body, record.body, "{site}");
    }
    let calls = of_tickets(&run);
    assert_eq!(calls.len(), 3);
    let person = handle('a');
    for call in calls {
        assert_eq!(call.path, TICKET);
        assert_eq!(call.header("x-industry-person"), Some(person.as_str()));
    }
    run.stop().await;
}

/// A ticket's page and its data are lent to no other origin: a read that names one
/// is answered with no header that would let its scripts have it.
#[tokio::test]
async fn a_read_is_lent_to_no_other_origin() {
    let (run, cookies) = signed_in().await;
    let body = recorded("chat api ticket").body;
    let answer = Answer::bytes(200, "application/json", body);
    run.fake().record("GET", TICKET, answer);
    for (i, (site, page, api)) in SITES.into_iter().enumerate() {
        for path in [format!("{page}42"), format!("{api}42")] {
            for origin in ["http://acme.example", "https://other.example", "null"] {
                let with = [("cookie", cookies[i].as_str()), ("origin", origin)];
                let got = ask(run.port, site, "GET", &path, &with).await;
                assert_eq!(got.status, 200, "{site}{path}");
                let mut names = got.headers.iter().map(|(name, _)| name);
                let lent = names.any(|name| name.starts_with("access-control-"));
                assert!(!lent, "{site}{path} to {origin}: {:?}", got.headers);
            }
        }
    }
    run.stop().await;
}

/// A page and its data go by the address as it is spelled: a factory's name in
/// capitals is no factory's, and a part with an escape takes no route.
#[tokio::test]
async fn a_ticket_goes_by_the_address_as_it_is_spelled() {
    let (run, cookies) = signed_in().await;
    for name in ["ACME", "acm%65"] {
        let none = Answer::json(&json!({"reads": "none"}));
        run.fake()
            .record("GET", &format!("/v1/people/reads/{name}"), none);
    }
    for (i, (site, page, api)) in SITES.into_iter().enumerate() {
        for start in [page, api] {
            let get = async |path: String| run.get(site, &path, Some(&cookies[i])).await.status;
            assert_eq!(get(format!("{start}%34%32")).await, 404, "{site}{start}");
            if !start.contains("acme") {
                continue;
            }
            for name in ["ACME", "acm%65"] {
                let path = format!("{}42", start.replace("acme", name));
                assert_eq!(get(path.clone()).await, 404, "{site}{path}");
            }
        }
    }
    let asked = run.fake().requests();
    assert!(asked.iter().all(|c| !c.path.contains("/ticket/")));
    run.stop().await;
}

/// What industry refuses, of the data and of the events, goes through with its
/// status and its words.
#[tokio::test]
async fn a_refusal_goes_through_as_it_is() {
    let (run, cookies) = signed_in().await;
    let (site, _, api) = SITES[1];
    let paths = [
        (TICKET, format!("{api}42")),
        (EVENTS, format!("{api}42/events")),
    ];
    let kind = "application/problem+json";
    for (call, path) in &paths {
        for status in [404, 409, 429] {
            let body = format!(
                "{{ \"type\":\"urn:tehas:industry:x\",\"title\":\"Not this one.\",\"status\":{status}}}"
            );
            let answer = Answer::bytes(status, kind, body.clone()).odd();
            run.fake().record("GET", call, answer);
            let got = run.get(site, path, Some(&cookies[1])).await;
            assert_eq!((got.status, &got.body), (status, &body), "{path}");
            assert_eq!(got.header("content-type"), Some(kind), "{path}");
            assert_eq!(got.header("cache-control"), Some(OF_ONE), "{path}");
            assert_eq!(got.header("x-content-type-options"), Some("nosniff"));
        }
        // An answer with no words for the page is as none, and no login ends.
        for status in [404, 500] {
            let odd = Answer::bytes(status, "text/plain", "words for nobody").odd();
            run.fake().record("GET", call, odd);
            let got = run.get(site, path, Some(&cookies[1])).await;
            assert_eq!(got.status, 503, "{path}");
            assert!(!got.body.contains("words for nobody"), "{}", got.body);
            assert!(run.is_in(site, &cookies[1]).await);
        }
    }
    run.stop().await;
}

/// A sign-in that is over at the provider ends here, whichever call says it.
#[tokio::test]
async fn a_sign_in_that_is_over_ends_the_login() {
    for (call, rest) in [(TICKET, "42"), (EVENTS, "42/events")] {
        let (run, cookies) = signed_in().await;
        run.fake().record("GET", call, signed_out());
        let path = format!("{}{rest}", SITES[1].2);
        let got = run.get(CHAT, &path, Some(&cookies[1])).await;
        assert_eq!(got.status, 401, "{}", got.body);
        assert!(!run.is_in(CHAT, &cookies[1]).await, "{call}");
        assert!(!run.is_in(LANDING, &cookies[0]).await, "{call}");
        run.stop().await;
    }
}

/// The program itself refuses what is no ticket's number, and a factory that
/// has no ticket pages. Industry is not asked about either.
#[tokio::test]
async fn a_bad_number_and_a_factory_with_no_tickets_are_refused_here() {
    let (run, cookies) = signed_in().await;
    says(&run, "quiet", "yes");
    let letters = recorded("shell ticket page letters");
    for (i, (site, page, api)) in SITES.into_iter().enumerate() {
        let cookie = Some(cookies[i].as_str());
        for number in [
            "abc",
            "42x",
            "1e3",
            "0",
            "042",
            "-1",
            "+1",
            "1000000000",
            "99999999999999999999",
        ] {
            for path in [
                format!("{page}{number}"),
                format!("{api}{number}"),
                format!("{api}{number}/events"),
            ] {
                let got = run.get(site, &path, cookie).await;
                assert_eq!(
                    (got.status, &got.body),
                    (400, &letters.body),
                    "{site}{path}"
                );
                assert_eq!(headers(&got), of_a_person(&letters), "{site}{path}");
            }
        }
        let got = run.get(site, &format!("{page}999999999"), cookie).await;
        assert_eq!(got.status, 200, "{site}");
        if !page.contains("acme") {
            continue;
        }
        for (path, record) in [
            (format!("{page}42"), "shell ticket page unknown factory"),
            (format!("{page}abc"), "shell ticket page unknown factory"),
            (format!("{api}42"), "chat api name ticket"),
            (format!("{api}42/events"), "chat api name ticket"),
        ] {
            let path = path.replace("acme", "quiet");
            let (got, record) = (run.get(site, &path, cookie).await, recorded(record));
            assert_eq!((got.status, &got.body), (404, &record.body), "{site}{path}");
            assert_eq!(headers(&got), of_a_person(&record), "{site}{path}");
        }
    }
    assert!(of_tickets(&run).is_empty());
    run.stop().await;
}

/// A ticket's address ends with its number: with none, with more after it, or with a
/// name that is empty or no factory's, there is no such page and no such data, and
/// industry is asked for no ticket.
#[tokio::test]
async fn an_address_that_is_no_ticket_s_leads_nowhere() {
    let (run, cookies) = signed_in().await;
    let none = Answer::json(&json!({"reads": "none"}));
    run.fake().record("GET", "/v1/people/reads/nobody-s", none);
    for (i, (site, page, api)) in SITES.into_iter().enumerate() {
        for start in [page, api] {
            let mut all = vec![
                start.to_owned(),
                start.trim_end_matches('/').to_owned(),
                format!("{start}42/"),
                format!("{start}42/more"),
            ];
            if start.contains("acme") {
                all.push(format!("{start}42").replace("acme", ""));
                all.push(format!("{start}42").replace("acme", "nobody-s"));
            }
            for path in all {
                let got = run.get(site, &path, Some(&cookies[i])).await;
                assert_eq!(got.status, 404, "{site}{path}: {}", got.body);
                assert!(!got.body.contains("data-issue"), "{site}{path}");
            }
        }
    }
    assert!(of_tickets(&run).is_empty());
    run.stop().await;
}

/// Who opens a ticket's page and is not signed in comes back to that page once they
/// are, on each site.
#[tokio::test]
async fn a_sign_in_leads_back_to_the_ticket() {
    let (run, cookies) = signed_in().await;
    says(&run, "acme", "no");
    let to = |got: &Got| got.header("location").expect("a way on").to_owned();
    let of_landing = |to: &str| {
        let path = to.strip_prefix(&format!("http://{LANDING}"));
        path.expect("the landing site").to_owned()
    };
    for (site, page, _) in SITES {
        let path = format!("{page}42");
        let first = run.get(site, &path, None).await;
        if site == LANDING {
            let link = format!("/auth/signin?back={}", path.replace('/', "%2F"));
            let button = format!("href=\"{link}\"");
            assert_eq!(first.body.matches(&button).count(), 1, "{}", first.body);
            let began = run.get(LANDING, &link, None).await;
            assert_eq!(began.status, 303, "{}", began.body);
            let state = run.last("/v1/people/link")["state"].clone();
            let begun = (state.as_str().unwrap().to_owned(), began.cookie(NONCE));
            let back = run.come_back(LANDING, "made-up-code", &begun).await;
            assert_eq!(
                (back.status, to(&back)),
                (303, format!("http://{LANDING}{path}"))
            );
            continue;
        }
        // The other sites ask the landing site, where the person is signed in.
        assert_eq!(first.status, 303, "{site}");
        let pass = of_landing(&to(&first));
        let passed = run.get(LANDING, &pass, Some(&cookies[0])).await;
        let take = to(&passed);
        let (_, take) = take.split_once(site).expect("the site that asked");
        let back = run.get(site, take, Some(&first.cookie(NONCE))).await;
        let own = format!("http://{site}{path}");
        assert_eq!((back.status, to(&back)), (303, own));
    }
    run.stop().await;
}

/// Somebody who is not signed in gets one answer for a ticket of a private
/// factory, for one that is not there, for a number that is none and for a
/// factory that is not there, and industry is asked about no ticket.
#[tokio::test]
async fn nobody_learns_whether_there_is_a_ticket() {
    let (run, _) = signed_in().await;
    let ticket = Answer::json(&json!({"issue": 42}));
    run.fake().record("GET", TICKET, ticket);
    says(&run, "acme", "no");
    // The path is the visitor's own word, and a hand-off has a random state.
    let seen = |got: &Got, path: &str| {
        let body = got.body.replace(&path.replace('/', "%2F"), "~");
        let to = got
            .header("location")
            .map(|to| to.split("state=").next().unwrap().to_owned());
        let mut names: Vec<String> = got.headers.iter().map(|(name, _)| name.clone()).collect();
        names.sort();
        (got.status, names, to, body.replace(path, "~"))
    };
    for (site, page, api) in SITES {
        for (start, end) in [(page, ""), (api, ""), (api, "/events")] {
            let mut all = Vec::new();
            for number in ["42", "43", "abc"] {
                all.push(format!("{start}{number}{end}"));
            }
            if start.contains("acme") {
                all.push(format!("{start}42{end}").replace("acme", "none"));
            }
            let first = run.get(site, &all[0], None).await;
            let first = seen(&first, &all[0]);
            for path in &all {
                let got = run.get(site, path, None).await;
                assert_eq!(seen(&got, path), first, "{site}{path}");
                assert!(!got.body.contains("data-issue"), "{site}{path}");
            }
        }
    }
    assert!(of_tickets(&run).is_empty());
    run.stop().await;
}

/// Everybody may read the pages of a public repository. The data and the
/// events are for who is signed in.
#[tokio::test]
async fn a_public_ticket_s_page_is_drawn_for_nobody_too() {
    let (run, _) = signed_in().await;
    for (site, page, api) in SITES {
        let got = run.get(site, &format!("{page}42"), None).await;
        assert_eq!(got.status, 200, "{site}");
        assert!(
            got.body.contains("data-issue=\"42\""),
            "{site}: {}",
            got.body
        );
        assert!(!got.body.contains("data-login=\"jules\""), "{site}");
        let gate = recorded("shell ticket api gate");
        for rest in ["42", "42/events"] {
            let got = run.get(site, &format!("{api}{rest}"), None).await;
            assert_eq!((got.status, &got.body), (401, &gate.body), "{site}{rest}");
        }
    }
    assert!(of_tickets(&run).is_empty());
    run.stop().await;
}

/// An open answer of the program, read piece by piece.
struct Open {
    head: String,
    body: BufReader<TcpStream>,
}

impl Open {
    async fn at(run: &Run, site: &str, path: &str, with: &[(&str, &str)]) -> Open {
        let mut s = TcpStream::connect(("127.0.0.1", run.port)).await.unwrap();
        let mut ask = format!("GET {path} HTTP/1.1\r\nHost: {site}\r\n");
        for (name, value) in with {
            ask.push_str(&format!("{name}: {value}\r\n"));
        }
        ask.push_str("\r\n");
        s.write_all(ask.as_bytes()).await.unwrap();
        let mut body = BufReader::new(s);
        let mut head = String::new();
        while !head.ends_with("\r\n\r\n") {
            assert_ne!(body.read_line(&mut head).await.unwrap(), 0, "{head}");
        }
        assert!(head.starts_with("HTTP/1.1 200 "), "{head}");
        Open { head, body }
    }

    /// The next piece; None at the end.
    async fn next(&mut self) -> Option<String> {
        let mut length = String::new();
        self.body.read_line(&mut length).await.unwrap();
        let length = usize::from_str_radix(length.trim(), 16).expect("a length");
        let mut piece = vec![0; length + 2];
        self.body.read_exact(&mut piece).await.unwrap();
        piece.truncate(length);
        (length > 0).then(|| String::from_utf8(piece).unwrap())
    }

    /// Whether it ends within eight seconds, whatever comes before.
    async fn ends(&mut self) -> bool {
        let end = async { while self.next().await.is_some() {} };
        tokio::time::timeout(Duration::from_secs(8), end)
            .await
            .is_ok()
    }
}

fn part(id: Option<&str>, name: &str, data: &str) -> Frame {
    Frame::Event {
        id: id.map(str::to_owned),
        event: Some(name.to_owned()),
        data: data.to_owned(),
    }
}

/// A stream with one part in it that stays open.
fn quiet() -> Answer {
    Answer::sse(&[part(None, "head", "\"<p>1</p>\"")]).left_open()
}

/// Every event goes on in its order, with its id and with each line of its
/// data, also a number of them at once and a large one. The number the browser
/// saw last goes to industry.
#[tokio::test]
async fn every_event_goes_on_as_it_came() {
    let (run, cookies) = signed_in().await;
    let large = format!("\"{}\"", "x".repeat(700_000));
    let mut frames = vec![
        part(None, "head", "\"<p>1</p>\""),
        Frame::Comment(" a word of industry's".to_owned()),
        part(Some("9"), "chat", "one\ntwo\n\nfour"),
        part(None, "logbook", &large),
    ];
    let mut want = vec![
        "event: head\ndata: \"<p>1</p>\"\n\n".to_owned(),
        "id: 9\nevent: chat\ndata: one\ndata: two\ndata: \ndata: four\n\n".to_owned(),
        format!("event: logbook\ndata: {large}\n\n"),
    ];
    for n in 0..50 {
        frames.push(part(None, "progress", &n.to_string()));
        want.push(format!("event: progress\ndata: {n}\n\n"));
    }
    run.fake().record("GET", EVENTS, Answer::sse(&frames));
    for (i, (site, _, api)) in SITES.into_iter().enumerate() {
        let with = [("cookie", cookies[i].as_str()), ("last-event-id", "8")];
        let mut open = Open::at(&run, site, &format!("{api}42/events"), &with).await;
        let head = open.head.to_ascii_lowercase();
        for (name, value) in of_a_person(&recorded("chat api ticket events")) {
            assert!(head.contains(&format!("\r\n{name}: {value}\r\n")), "{head}");
        }
        let mut got = Vec::new();
        while let Some(piece) = open.next().await {
            got.push(piece);
        }
        assert!(got == want, "{site}: {} pieces", got.len());
        let call = of_tickets(&run).pop().expect("a call");
        assert_eq!(call.path, EVENTS);
        assert_eq!(call.header("last-event-id"), Some("8"));
        assert_eq!(call.header("x-industry-person"), Some(handle('a').as_str()));
    }
    run.stop().await;
}

/// No stream outlives the session it was opened with, nor the right to read:
/// not on any site, and also when nobody can say who may read. One whose person
/// may read on stays.
#[tokio::test]
async fn a_stream_ends_with_the_session_and_with_the_right_to_read() {
    let (run, cookies) = signed_in().await;
    run.fake().record("GET", EVENTS, quiet());
    let open = async |i: usize| {
        let (site, _, api): (&str, &str, &str) = SITES[i];
        let with = [("cookie", cookies[i].as_str())];
        let mut open = Open::at(&run, site, &format!("{api}42/events"), &with).await;
        assert!(open.next().await.is_some());
        open
    };
    for word in ["no", "unsure"] {
        let (mut a, mut b, mut c) = (open(0).await, open(1).await, open(2).await);
        says(&run, "acme", word);
        let all = tokio::join!(a.ends(), b.ends(), c.ends());
        assert_eq!(all, (true, true, true), "{word}");
        says(&run, "acme", "yes");
    }
    let mut stays = open(1).await;
    assert!(!stays.ends().await, "one who may read on");
    drop(stays);
    let (mut a, mut b, mut c) = (open(0).await, open(1).await, open(2).await);
    // The right alone would not end it.
    run.sign_out(LANDING, &cookies[0]).await;
    let all = tokio::join!(a.ends(), b.ends(), c.ends());
    assert_eq!(all, (true, true, true));
    run.stop().await;
}

/// A ticket's events are a live stream as any other: they have one of the places
/// of the person's, and industry is not asked for one that finds none.
#[tokio::test]
async fn a_ticket_s_stream_has_a_place() {
    let (run, cookies) = signed_in().await;
    run.fake().record("GET", EVENTS, quiet());
    let with = [("cookie", cookies[1].as_str())];
    let path = format!("{}42/events", SITES[1].2);
    let mut open = Vec::new();
    for _ in 0..24 {
        open.push(Open::at(&run, CHAT, &path, &with).await);
    }
    let asked = of_tickets(&run).len();
    let full = async || {
        let got = ask(run.port, CHAT, "GET", &path, &with);
        let got = tokio::time::timeout(Duration::from_millis(300), got).await;
        got.is_ok_and(|got| got.status == 429)
    };
    assert!(full().await);
    assert_eq!(of_tickets(&run).len(), asked);
    open.pop();
    for _ in 0..200 {
        if !full().await {
            drop(open);
            return run.stop().await;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("no place came free");
}

/// Where all 192 are taken a person's page of a ticket, which shows nothing without its stream,
/// gets a 503 with a sentence that is true of it. After that it asks again by itself,
/// and has its stream when one is free.
#[tokio::test]
async fn a_ticket_s_stream_waits_for_a_place() {
    super::many_files();
    let (run, cookies) = signed_in().await;
    run.fake().record("GET", EVENTS, quiet());
    let path = format!("{}42/events", SITES[0].2);
    let mut open = Vec::new();
    // Six people with 24 each, and the last quarter goes to 48 others.
    for n in 0..54 {
        run.signs_in(&format!("person-{n}"), &format!("{n:064x}"));
        let cookie = run.sign_in(LANDING).await;
        let with = [("cookie", cookie.as_str())];
        for _ in 0..if n < 6 { 24 } else { 1 } {
            open.push(Open::at(&run, LANDING, &path, &with).await);
        }
    }
    assert_eq!(open.len(), 192);
    let asked = of_tickets(&run).len();
    let with = [("cookie", cookies[0].as_str())];
    let got = ask(run.port, LANDING, "GET", &path, &with).await;
    assert_eq!(got.status, 503, "{}", got.body);
    let why = "\"Too many live pages are open just now.\"";
    assert!(got.body.contains(why), "{}", got.body);
    assert_eq!(of_tickets(&run).len(), asked);
    open.pop();
    for _ in 0..200 {
        let one = ask(run.port, LANDING, "GET", &path, &with);
        let one = tokio::time::timeout(Duration::from_millis(300), one).await;
        if one.is_err() {
            drop(open);
            return run.stop().await;
        }
    }
    panic!("no place came free");
}

/// Once the person is told that they are signed out no event comes but one that
/// was under way, and none at all when that was before the first.
#[tokio::test]
async fn a_stream_says_nothing_after_the_sign_out() {
    let (run, cookies) = signed_in().await;
    let talks = Answer::sse(&[part(None, "head", "1")]).again(Duration::from_millis(20));
    run.fake().record("GET", EVENTS, talks);
    let with = [("cookie", cookies[1].as_str())];
    let path = format!("{}42/events", SITES[1].2);
    let mut open = Open::at(&run, CHAT, &path, &with).await;
    // Past the first look at the session, so that the next is far off.
    let until = tokio::time::Instant::now() + Duration::from_millis(200);
    while tokio::time::Instant::now() < until {
        assert!(open.next().await.is_some());
    }
    {
        // Read on while the sign-out is under way, so that nothing piles up.
        let mut out = std::pin::pin!(run.sign_out(CHAT, &cookies[1]));
        loop {
            tokio::select! {
                biased;
                _ = &mut out => break,
                piece = open.next() => assert!(piece.is_some()),
            }
        }
    }
    let mut more = 0;
    let end = async {
        while open.next().await.is_some() {
            more += 1;
        }
    };
    let end = tokio::time::timeout(Duration::from_secs(8), end).await;
    assert!(end.is_ok(), "it goes on");
    assert!(more <= 1, "{more} events more");
    run.stop().await;

    let (run, cookies) = signed_in().await;
    let late = Answer::sse(&[part(None, "head", "1")]).left_open();
    run.fake()
        .record("GET", EVENTS, late.after(Duration::from_millis(1500)));
    let opening = run.get(CHAT, &path, Some(&cookies[1]));
    let out = async {
        while run.fake().arrived("GET", EVENTS) == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        run.sign_out(CHAT, &cookies[1]).await;
    };
    let (got, ()) = tokio::join!(opening, out);
    assert_eq!(got.status, 401, "{}", got.body);
    assert!(!got.body.contains("event:"), "{}", got.body);
    run.stop().await;
}

/// The page is told at once that its stream is open, also when industry takes
/// its time for the first part.
#[tokio::test]
async fn a_stream_opens_before_its_first_event() {
    let (run, cookies) = signed_in().await;
    let silent = Answer::sse(&[Frame::Comment(" soon".to_owned())]).left_open();
    run.fake().record("GET", EVENTS, silent);
    let with = [("cookie", cookies[1].as_str())];
    let path = format!("{}42/events", SITES[1].2);
    let open = Open::at(&run, CHAT, &path, &with);
    let open = tokio::time::timeout(Duration::from_secs(8), open).await;
    assert!(open.is_ok(), "it is not opened");
    drop(open);
    run.stop().await;
}

/// An event that is too large is the last, with the page's words and the mark.
/// A `failed` of industry's own has no mark, and what follows it goes on.
#[tokio::test]
async fn only_what_is_too_large_is_the_last_word() {
    let (run, cookies) = signed_in().await;
    let with = [("cookie", cookies[1].as_str())];
    let path = format!("{}42/events", SITES[1].2);
    let failed = "{\"status\":502,\"error\":\"Not now.\"}";
    // The name counts too.
    let room = (8 << 20) - "logbook".len();
    for (length, fits) in [(room, true), (room + 1, false)] {
        let long = "x".repeat(length);
        let frames = [
            part(None, "failed", failed),
            part(None, "head", "1"),
            part(None, "logbook", &long),
            part(None, "chat", "2"),
        ];
        run.fake().record("GET", EVENTS, Answer::sse(&frames));
        let mut open = Open::at(&run, CHAT, &path, &with).await;
        let first = open.next().await.expect("industry's own");
        assert_eq!(first, format!("event: failed\ndata: {failed}\n\n"));
        assert_eq!(
            open.next().await.as_deref(),
            Some("event: head\ndata: 1\n\n")
        );
        let next = open.next().await.expect("the long one or the last word");
        if fits {
            assert!(next == format!("event: logbook\ndata: {long}\n\n"));
            let chat = open.next().await;
            assert_eq!(chat.as_deref(), Some("event: chat\ndata: 2\n\n"));
        } else {
            let last = "event: failed\ndata: {\"error\":\"A part of this ticket is too large to be \
                 shown here, so this page is not kept up to date any more.\",\"last\":true}\n\n";
            assert_eq!(next, last);
        }
        assert_eq!(open.next().await, None);
    }
    run.stop().await;
}

/// The session is over while the look at the right to read has no answer.
#[tokio::test]
async fn a_stream_ends_with_its_session_though_industry_is_silent() {
    let (run, cookies) = signed_in().await;
    run.fake().record("GET", EVENTS, quiet());
    let with = [("cookie", cookies[1].as_str())];
    let path = format!("{}42/events", SITES[1].2);
    let mut open = Open::at(&run, CHAT, &path, &with).await;
    run.fake()
        .record("GET", "/v1/people/reads/acme", Answer::never());
    run.sign_out(LANDING, &cookies[0]).await;
    assert!(open.ends().await);
    run.stop().await;
}

/// A quiet stream says a comment now and then, and one that broke off just
/// ends: the page asks again by itself. A window that closes ends the call.
#[tokio::test]
async fn a_stream_is_kept_ends_and_leaves_nothing_open() {
    let (run, cookies) = signed_in().await;
    let with = [("cookie", cookies[1].as_str())];
    let path = format!("{}42/events", SITES[1].2);
    let broken = Answer::sse(&[part(None, "head", "1")]).and_then_bytes("event: chat\ndata: 2");
    for (answer, ends) in [
        (broken.clone().broken_off(), true),
        (broken, true),
        (quiet(), false),
    ] {
        run.fake().record("GET", EVENTS, answer);
        let mut open = Open::at(&run, CHAT, &path, &with).await;
        assert!(
            open.next()
                .await
                .is_some_and(|piece| piece.starts_with("event: head"))
        );
        if ends {
            assert_eq!(open.next().await, None, "half an event is none");
            continue;
        }
        let wait = tokio::time::timeout(Duration::from_secs(20), open.next());
        assert_eq!(
            wait.await.expect("a comment").as_deref(),
            Some(": keep\n\n")
        );
        let before = run.fake().open();
        drop(open);
        for _ in 0..300 {
            if run.fake().open() < before {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(run.fake().open() < before, "the call stays open");
    }
    run.stop().await;
}
