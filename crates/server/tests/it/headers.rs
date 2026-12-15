//! Which headers pass, each way.

use std::collections::BTreeSet;

use axum::body::Body;
use axum::http::{HeaderMap, Request};

use crate::{FakePlant, ORIGIN, Seen, bench, json};

fn names(seen: &Seen) -> Vec<&str> {
    let mut names: Vec<&str> = seen.headers.iter().map(|(n, _)| n.as_str()).collect();
    names.sort_unstable();
    names
}

/// A browser that sends all it can, and forges what the door says.
fn forged(method: &str) -> axum::http::request::Builder {
    let all = [
        ("cookie", "session=alice"),
        ("origin", ORIGIN),
        ("authorization", "Bearer stolen"),
        ("proxy-authorization", "Basic x"),
        ("x-industry-person", "root"),
        ("x-industry-annex", "kanban"),
        ("x-industry-annex-key", "guess"),
        ("x-industry-door", "t=1,sig=00"),
        ("x-industry-apis", "annex=9.9"),
        ("x-industry-session", "s"),
        ("x-forwarded-proto", "gopher"),
        ("x-forwarded-host", "evil.example"),
        ("x-forwarded-for", "1.2.3.4"),
        ("forwarded", "for=1.2.3.4"),
        ("accept", "application/json"),
        ("content-type", "application/json"),
        ("if-none-match", "\"a\""),
        ("last-event-id", "7"),
        ("accept-encoding", "gzip"),
        ("user-agent", "browser"),
        ("referer", "https://industry.example/secret"),
        ("host", "industry.example"),
        ("te", "trailers"),
        ("upgrade", "websocket"),
        ("x-anything", "else"),
    ];
    let request = Request::builder().method(method).uri("/annex/obeya/f/f1/x");
    all.iter().fold(request, |r, (n, v)| r.header(*n, *v))
}

#[tokio::test]
async fn a_plant_is_sent_the_listed_headers_alone() {
    let plant = FakePlant::says(json("200 OK", "", "{}")).await;
    let request = forged("POST").body(Body::from("{}")).expect("a request");
    let answer = bench(&plant).ask(request).await;
    assert_eq!(answer.status(), 200);

    let seen = plant.only();
    let wanted = [
        "accept",
        "content-length",
        "content-type",
        "host",
        "if-none-match",
        "last-event-id",
        "x-forwarded-host",
        "x-forwarded-proto",
        "x-industry-annex",
        "x-industry-apis",
        "x-industry-door",
        "x-industry-person",
        "x-request-id",
    ];
    assert_eq!(names(&seen), wanted);
    let says = |name: &str| seen.header(name).expect(name);
    assert_eq!(says("accept"), "application/json");
    assert_eq!(says("content-length"), "2");
    assert_eq!(says("content-type"), "application/json");
    assert_eq!(format!("http://{}", says("host")), plant.url);
    assert_eq!(says("if-none-match"), "\"a\"");
    assert_eq!(says("last-event-id"), "7");
    assert_eq!(says("x-forwarded-host"), "industry.example");
    assert_eq!(says("x-forwarded-proto"), "https");
    assert_eq!(says("x-industry-annex"), "obeya");
    assert_eq!(says("x-industry-apis"), "annex=1.0,door=1.0");
    assert_eq!(says("x-industry-person"), "alice");
    assert!(says("x-industry-door").starts_with("t=1800000000,sig="));
}

#[tokio::test]
async fn a_header_the_connection_names_is_the_connections() {
    let plant = FakePlant::says(json("200 OK", "", "{}")).await;
    let request = forged("GET").header("connection", "close, Last-Event-ID");
    let request = request.body(Body::empty()).expect("a request");
    bench(&plant).ask(request).await;
    let seen = plant.only();
    assert_eq!(seen.header("last-event-id"), None);
    assert_eq!(seen.header("accept"), Some("application/json"));
}

#[tokio::test]
async fn a_request_id_is_kept_when_it_is_plain_and_made_when_not() {
    let plant = FakePlant::says(json("200 OK", "", "{}")).await;
    let bench = bench(&plant);
    let long = "a".repeat(65);
    let sent: [&[&str]; 6] = [&["req-1.A_z"], &[], &["a b"], &[""], &[&long], &["a", "b"]];
    for ids in sent {
        let request = ids
            .iter()
            .fold(forged("GET"), |r, id| r.header("x-request-id", *id));
        let request = request.body(Body::empty()).expect("a request");
        bench.ask(request).await;
    }
    let seen = plant.seen();
    let ids: Vec<&str> = seen
        .iter()
        .map(|s| s.header("x-request-id").expect("an id"))
        .collect();
    assert_eq!(ids[0], "req-1.A_z");
    let made: BTreeSet<&str> = ids[1..].iter().copied().collect();
    assert_eq!(made.len(), 5, "each made one is its own: {ids:?}");
    let hex = |id: &&str| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit());
    assert!(made.iter().all(hex), "{ids:?}");
}

fn lines(headers: &HeaderMap) -> Vec<String> {
    let line = |(n, v): (&axum::http::HeaderName, &axum::http::HeaderValue)| {
        format!("{n}: {}", v.to_str().expect("text"))
    };
    let mut lines: Vec<String> = headers.iter().map(line).collect();
    lines.sort();
    lines
}

/// Each name here that is not on the crate page's list is one a browser or a
/// cache would obey, or one nobody knows.
#[tokio::test]
async fn a_person_is_sent_the_listed_headers_alone() {
    let passes = [
        "content-language: en",
        "etag: \"b\"",
        "last-modified: Tue, 15 Dec 2026 00:00:00 GMT",
        "retry-after: 5",
        "vary: accept",
        "vary: x-obeya",
    ];
    let stays = [
        "accept-ch: dpr",
        "accept-ranges: bytes",
        "access-control-allow-credentials: true",
        "access-control-allow-origin: https://evil.example",
        "alt-svc: h3=\":443\"",
        "cache-control: public, max-age=900",
        "cdn-cache-control: public, max-age=900",
        "clear-site-data: \"*\"",
        "content-disposition: attachment",
        "content-location: /a",
        "content-security-policy: default-src *",
        "critical-ch: dpr",
        "cross-origin-resource-policy: cross-origin",
        "date: Tue, 15 Dec 2026 00:00:00 GMT",
        "expires: Tue, 15 Dec 2099 00:00:00 GMT",
        "keep-alive: timeout=5",
        "link: </a.css>; rel=preload",
        "location: /f/f1/9",
        "proxy-authenticate: Basic",
        "referrer-policy: unsafe-url",
        "refresh: 0; url=https://evil.example",
        "sec-session-registration: (ES256); path=\"/a\"",
        "server: obeya",
        "service-worker-allowed: /",
        "set-cookie: __Host-industry_session=forged; Path=/; Secure",
        "set-cookie: b=2",
        "set-login: logged-out",
        "sourcemap: /a.map",
        "speculation-rules: \"/a.json\"",
        "strict-transport-security: max-age=0",
        "surrogate-control: max-age=900",
        "trailer: x-late",
        "upgrade: h2c",
        "use-as-dictionary: match=\"/*\"",
        "www-authenticate: Basic realm=\"industry\"",
        "x-content-type-options: sniff",
        "x-frame-options: ALLOWALL",
        "x-industry-door: t=1,sig=00",
        "x-obeya: yes",
    ];
    let all: Vec<&str> = passes.into_iter().chain(stays).collect();
    let more = all.join("\r\n") + "\r\n";
    let plant = FakePlant::says(json("200 OK", &more, "{}")).await;
    let answer = bench(&plant).get("/annex/obeya/me").await;
    assert_eq!(answer.status(), 200);
    let of_the_door = [
        "cache-control: private, no-cache",
        "content-length: 2",
        "content-security-policy: default-src 'none'; frame-ancestors 'none'",
        "content-type: application/json",
        "referrer-policy: no-referrer",
        "x-content-type-options: nosniff",
    ];
    let mut wanted: Vec<&str> = passes.into_iter().chain(of_the_door).collect();
    wanted.sort_unstable();
    assert_eq!(lines(answer.headers()), wanted);
}

/// A name in `connection` takes away a plant's header and none of the door's.
#[tokio::test]
async fn a_plants_connection_takes_nothing_of_the_doors() {
    let more = "etag: \"b\"\r\nvary: accept\r\n\
         connection: close, content-type, Cache-Control, etag\r\n\
         connection: content-security-policy, x-content-type-options, referrer-policy\r\n";
    let plant = FakePlant::says(json("200 OK", more, "{}")).await;
    let answer = bench(&plant).get("/annex/obeya/me").await;
    let wanted = [
        "cache-control: private, no-cache",
        "content-length: 2",
        "content-security-policy: default-src 'none'; frame-ancestors 'none'",
        "content-type: application/json",
        "referrer-policy: no-referrer",
        "vary: accept",
        "x-content-type-options: nosniff",
    ];
    assert_eq!(lines(answer.headers()), wanted);
}

/// A browser's `connection` takes nothing of what the plant is told either.
#[tokio::test]
async fn a_browsers_connection_takes_nothing_of_the_doors() {
    let plant = FakePlant::says(json("200 OK", "", "{}")).await;
    let names = [
        "x-industry-annex",
        "x-industry-person",
        "x-industry-door",
        "x-industry-apis",
        "x-request-id",
        "x-forwarded-proto",
        "x-forwarded-host",
        "host",
    ];
    let request = forged("GET").header("connection", names.join(", "));
    let request = request.body(Body::empty()).expect("a request");
    assert_eq!(bench(&plant).ask(request).await.status(), 200);
    let seen = plant.only();
    assert!(names.iter().all(|n| seen.header(n).is_some()), "{seen:?}");
    assert_eq!(seen.header("x-industry-person"), Some("alice"));
}

/// The door writes the type itself, whatever the plant's spelling.
#[tokio::test]
async fn the_type_is_the_doors_own_text() {
    let said = [
        ("application/json", "application/json"),
        (
            "APPLICATION/Json ;Charset=\"utf-8\"; a=b",
            "application/json",
        ),
        ("application/problem+json;v=1", "application/problem+json"),
    ];
    for (said, written) in said {
        let head = format!("HTTP/1.1 200 OK\r\ncontent-type: {said}\r\n");
        let plant = FakePlant::says(head + "content-length: 2\r\n\r\n{}").await;
        let answer = bench(&plant).get("/annex/obeya/me").await;
        assert_eq!(answer.status(), 200, "{said}");
        let types = answer.headers().get_all("content-type").iter();
        assert_eq!(types.collect::<Vec<_>>(), [written]);
    }
}

/// A line break in a value ends the header: what follows is a header of its
/// own, held to the same rules, or the whole answer is refused.
#[tokio::test]
async fn a_line_break_in_a_plants_header_smuggles_nothing() {
    let breaks = [
        ("x-a: 1\nset-cookie: a=1\r\n", 200),
        ("x-a: 1\r\nset-cookie: a=1\r\n", 200),
        ("x-a: 1\rset-cookie: a=1\r\n", 502),
        ("x-a: 1\r\n set-cookie: a=1\r\n", 502),
        ("x-a: 1\0set-cookie: a=1\r\n", 502),
    ];
    for (more, status) in breaks {
        let plant = FakePlant::says(json("200 OK", more, "{}")).await;
        let answer = bench(&plant).get("/annex/obeya/me").await;
        assert_eq!(answer.status(), status, "{more:?}");
        let lines = lines(answer.headers());
        let smuggled = |l: &String| l.contains("a=1") || l.starts_with("x-a");
        assert!(!lines.iter().any(smuggled), "{lines:?}");
    }
}

#[tokio::test]
async fn a_plant_may_keep_an_answer_out_of_every_cache() {
    let more = "cache-control: private, No-Store\r\n";
    let plant = FakePlant::says(json("200 OK", more, "{}")).await;
    let answer = bench(&plant).get("/annex/obeya/me").await;
    assert_eq!(answer.headers()["cache-control"], "no-store");
}
