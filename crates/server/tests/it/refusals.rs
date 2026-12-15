//! What the door answers for itself, and what never reaches a plant.

use std::sync::atomic::Ordering;
use std::time::Duration;

use axum::body::Body;
use axum::http::Request;
use bytes::Bytes;
use futures_util::{StreamExt, stream};
use tehas_interface_server::Refusal;
use tokio::io::AsyncWriteExt;

use crate::{FakePlant, ORIGIN, asks, bench, bench_with, hasty, json, refused};

async fn fine() -> FakePlant {
    FakePlant::says(json("200 OK", "", "{}")).await
}

#[tokio::test]
async fn the_audience_is_checked_before_anything_is_forwarded() {
    let plant = fine().await;
    let bench = bench(&plant);
    let nobody = |path: &str| {
        let request = Request::builder().uri(path).body(Body::empty());
        request.expect("a request")
    };
    for path in [
        "/annex/obeya/me",
        "/annex/obeya/f/f1/a",
        "/annex/obeya/admin/a",
    ] {
        let answer = bench.ask(nobody(path)).await;
        refused(answer, Refusal::SignIn, 401, "sign-in").await;
    }
    for (path, login) in [("f/f1/a", "bob"), ("f/f2/a", "alice"), ("f/F1/a", "alice")] {
        let request = asks("GET", &format!("/annex/obeya/{path}"), login, "");
        refused(
            bench.ask(request).await,
            Refusal::NotReader,
            403,
            "forbidden",
        )
        .await;
    }
    let answer = bench.get("/annex/obeya/admin/a").await;
    refused(answer, Refusal::NotAdmin, 403, "forbidden").await;
    bench.people.unsure.store(true, Ordering::SeqCst);
    let answer = bench.get("/annex/obeya/f/f1/a").await;
    refused(answer, Refusal::Unsure, 502, "bad-gateway").await;
    assert!(plant.seen().is_empty());

    let root = asks("GET", "/annex/obeya/admin/a", "root", "");
    assert_eq!(bench.ask(root).await.status(), 200);
    assert_eq!(plant.only().target, "/admin/a");
}

#[tokio::test]
async fn a_change_is_made_from_the_sites_own_pages_alone() {
    let plant = fine().await;
    let bench = bench(&plant);
    let post = |origins: &[&str]| {
        let mut request = asks("POST", "/annex/obeya/f/f1/a", "alice", "{}");
        request.headers_mut().remove("origin");
        for origin in origins {
            let origin = origin.parse().expect("a value");
            request.headers_mut().append("origin", origin);
        }
        request
    };
    let elsewhere: [&[&str]; 6] = [
        &[],
        &["null"],
        &["https://obeya.industry.example"],
        &["http://industry.example"],
        &["https://industry.example.evil.example"],
        &[ORIGIN, "https://evil.example"],
    ];
    for origins in elsewhere {
        let answer = bench.ask(post(origins)).await;
        refused(answer, Refusal::Elsewhere, 403, "forbidden").await;
    }
    for method in ["DELETE", "PUT", "PATCH"] {
        let mut request = asks(method, "/annex/obeya/me", "alice", "");
        let evil = "https://evil.example".parse().expect("a value");
        request.headers_mut().insert("origin", evil);
        let answer = bench.ask(request).await;
        refused(answer, Refusal::Elsewhere, 403, "forbidden").await;
    }
    assert!(plant.seen().is_empty());
    assert_eq!(bench.ask(post(&[ORIGIN])).await.status(), 200);
    for method in ["DELETE", "PUT", "PATCH"] {
        let request = asks(method, "/annex/obeya/me", "alice", "");
        assert_eq!(bench.ask(request).await.status(), 200, "{method}");
    }
}

#[tokio::test]
async fn what_is_not_registered_is_404_to_the_signed_in_and_401_to_the_rest() {
    let plant = fine().await;
    let bench = bench(&plant);
    let asked = [
        ("GET", "/annex/obeya/"),
        ("GET", "/annex/obeya/other"),
        ("GET", "/annex/obeya/me/more"),
        ("GET", "/annex/obeya/door"),
        ("GET", "/annex/obeya/f/f1"),
        ("GET", "/annex/obeya/f/f%31/a"),
        ("GET", "/annex/Obeya/me"),
        ("GET", "/annex/kanban/me"),
        ("PUT", "/annex/obeya/f/f1/a"),
        ("OPTIONS", "/annex/obeya/me"),
    ];
    for (method, path) in asked {
        let answer = bench.ask(asks(method, path, "alice", "")).await;
        refused(answer, Refusal::NoRoute, 404, "not-found").await;
        let mut request = asks(method, path, "alice", "");
        request.headers_mut().remove("cookie");
        refused(bench.ask(request).await, Refusal::SignIn, 401, "sign-in").await;
    }
    let head = asks("HEAD", "/annex/obeya/f/f1/a", "alice", "");
    assert_eq!(bench.ask(head).await.status(), 404, "GET brings no HEAD");
    // An annex taken out of the settings while its table is still served.
    bench.plants.0.lock().expect("the plants").clear();
    let answer = bench.get("/annex/obeya/me").await;
    refused(answer, Refusal::NoRoute, 404, "not-found").await;
    assert!(plant.seen().is_empty());
}

#[tokio::test]
async fn a_path_that_tries_to_leave_its_prefix_goes_nowhere() {
    let plant = fine().await;
    let bench = bench(&plant);
    let paths = [
        "/annex/obeya/f/f1/../../admin/a",
        "/annex/obeya/f/f1/./a",
        "/annex/obeya/f/f1/%2e%2e/%2E%2E/admin/a",
        "/annex/obeya/f/f1/..%2f..%2fadmin",
        "/annex/obeya/f/f1/%2fadmin",
        "/annex/obeya/f/f1//admin",
        "/annex/obeya/f/f1/%5c..%5cadmin",
        "/annex/obeya/f/f1/%252e%252e/admin",
        "/annex/obeya/f/f1/%00",
        "/annex/obeya/f/f1/%0d%0ax-industry-person:root",
        "/annex/obeya/f/f1/%zz",
        "/annex/obeya/f/f1/%ff",
        "/annex/obeya/f/f1/..;/..;a=1/admin/a",
        "/annex/obeya/f/f1/..%3b/admin/a",
        "/annex/obeya/f/f1/;a=1/admin",
        "//evil.example/annex/obeya/me",
        "/annex/obeya/../../me",
    ];
    for path in paths {
        let answer = bench.get(path).await;
        refused(answer, Refusal::Unplain, 400, "bad-request").await;
    }
    let odd = [
        Bytes::from_static(b"/annex/obeya/me?a=\xc3\xa4"),
        Bytes::from_static(b"/annex/obeya/me?a=\xff"),
    ];
    for uri in odd {
        let mut request = asks("GET", "/", "alice", "");
        let Ok(uri) = axum::http::Uri::from_maybe_shared(uri) else {
            continue;
        };
        *request.uri_mut() = uri;
        refused(
            bench.ask(request).await,
            Refusal::Unplain,
            400,
            "bad-request",
        )
        .await;
    }
    assert!(plant.seen().is_empty());

    bench
        .get("/annex/obeya/me?x=/../../admin/a&y=//evil.example/?")
        .await;
    let seen = plant.only();
    assert_eq!(seen.target, "/me?x=/../../admin/a&y=//evil.example/?");
}

#[tokio::test]
async fn a_body_too_big_or_broken_never_reaches_the_plant() {
    let plant = fine().await;
    let bench = bench(&plant);
    let post = |body: Body| {
        let mut request = asks("POST", "/annex/obeya/f/f1/a", "alice", "");
        *request.body_mut() = body;
        request
    };
    let chunks = |n: usize| stream::iter((0..n).map(|_| Ok::<_, std::io::Error>("0123456789")));

    let answer = bench.ask(post(Body::from(vec![b'a'; 1001]))).await;
    refused(answer, Refusal::TooLarge, 413, "too-large").await;
    let answer = bench.ask(post(Body::from_stream(chunks(101)))).await;
    refused(answer, Refusal::TooLarge, 413, "too-large").await;
    let mut declared = post(Body::from_stream(
        stream::pending::<std::io::Result<Bytes>>(),
    ));
    let length = "1001".parse().expect("a value");
    declared.headers_mut().insert("content-length", length);
    refused(
        bench.ask(declared).await,
        Refusal::TooLarge,
        413,
        "too-large",
    )
    .await;

    let broken = chunks(3).chain(stream::iter([Err(std::io::Error::other("gone"))]));
    let answer = bench.ask(post(Body::from_stream(broken))).await;
    refused(answer, Refusal::Unread, 400, "bad-request").await;
    let stuck = chunks(3).chain(stream::pending());
    let hurried = bench_with(&plant, hasty());
    let answer = hurried.ask(post(Body::from_stream(stuck))).await;
    refused(answer, Refusal::Unread, 400, "bad-request").await;
    assert!(plant.seen().is_empty());

    let answer = bench.ask(post(Body::from_stream(chunks(100)))).await;
    assert_eq!(answer.status(), 200);
    assert_eq!(plant.only().body.len(), 1000);
}

#[tokio::test]
async fn a_plant_that_is_slow_answers_504() {
    let head = "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 9\r\n\r\n{";
    for said in ["", "HTTP/1.1 200 OK\r\n", head] {
        let plant = FakePlant::does(move |_, mut stream| async move {
            let _ = stream.write_all(said.as_bytes()).await;
            tokio::time::sleep(Duration::from_secs(60)).await;
        })
        .await;
        let answer = bench_with(&plant, hasty()).get("/annex/obeya/me").await;
        refused(answer, Refusal::Late, 504, "internal").await;
    }
}

#[tokio::test]
async fn a_plant_that_breaks_answers_502() {
    let chunked = "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\n\
        transfer-encoding: chunked\r\n\r\n5\r\n{\"a\":\r\n";
    let head = "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 9\r\n\r\n{";
    let huge = format!("HTTP/1.1 200 OK\r\nx-a: {}\r\n\r\n", "a".repeat(20_000));
    let many = format!("HTTP/1.1 200 OK\r\n{}\r\n", "x-a: a\r\n".repeat(200));
    for said in [
        "",
        "HTTP/1.1 200 OK\r\n",
        "SSH-2.0\r\n\r\n",
        head,
        chunked,
        &huge,
        &many,
    ] {
        let plant = FakePlant::says(said).await;
        let answer = bench(&plant).get("/annex/obeya/me").await;
        refused(answer, Refusal::Broke, 502, "bad-gateway").await;
    }
    let plant = fine().await;
    let bench = bench(&plant);
    bench.register("obeya", "http://127.0.0.1:1");
    let answer = bench.get("/annex/obeya/me").await;
    refused(answer, Refusal::Broke, 502, "bad-gateway").await;
}

/// Another reader of the same bytes could see a second answer in them.
#[tokio::test]
async fn an_answer_of_two_lengths_is_502() {
    let chunks = "2\r\n{}\r\n0\r\n\r\n";
    let answers = [
        "content-length: 2\r\ncontent-length: 5\r\n\r\n{}   ".to_owned(),
        "content-length: 2\r\ncontent-length: 2\r\n\r\n{}".to_owned(),
        "content-length: 2, 5\r\n\r\n{}   ".to_owned(),
        format!("content-length: 2\r\ntransfer-encoding: chunked\r\n\r\n{chunks}"),
        format!("transfer-encoding: chunked\r\ncontent-length: 12\r\n\r\n{chunks}"),
    ];
    for said in answers {
        let said = format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\n{said}");
        let plant = FakePlant::says(said).await;
        let answer = bench(&plant).get("/annex/obeya/me").await;
        refused(answer, Refusal::Broke, 502, "bad-gateway").await;
    }
}

#[tokio::test]
async fn an_answer_that_is_too_big_is_502() {
    let declared = json("200 OK", "", &"1".repeat(2001));
    let chunked = format!(
        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\n\
         transfer-encoding: chunked\r\n\r\n7d1\r\n{}\r\n0\r\n\r\n",
        "1".repeat(2001)
    );
    for said in [declared, chunked] {
        let plant = FakePlant::says(said).await;
        let answer = bench(&plant).get("/annex/obeya/me").await;
        refused(answer, Refusal::Oversized, 502, "bad-gateway").await;
    }
    // One that says so is refused at once, not when its body has come.
    let plant = FakePlant::does(|_, mut stream| async move {
        let head = json("200 OK", "", &"1".repeat(2001));
        let head = &head.as_bytes()[..head.len() - 2000];
        let _ = stream.write_all(head).await;
        tokio::time::sleep(Duration::from_secs(60)).await;
    })
    .await;
    let answer = bench_with(&plant, hasty()).get("/annex/obeya/me").await;
    refused(answer, Refusal::Oversized, 502, "bad-gateway").await;
    let plant = FakePlant::says(json("200 OK", "", &"1".repeat(2000))).await;
    let answer = bench(&plant).get("/annex/obeya/me").await;
    assert_eq!(answer.status(), 200);
}

#[tokio::test]
async fn an_answer_that_is_not_data_is_502() {
    let types = [
        "content-type: text/html\r\n",
        "content-type: text/html; a=application/json\r\n",
        "content-type: application/jsonp\r\n",
        "content-type: application/javascript\r\n",
        "content-type: image/svg+xml\r\n",
        "content-type: text/event-stream\r\n",
        "content-type: application/json\r\ncontent-type: text/html\r\n",
        "content-type: \r\n",
        "",
        // A browser would take the last type of these.
        "content-type: application/json;x, text/html\r\n",
        "content-type: application/json;x, text/javascript\r\n",
        "content-type: application/json, application/json\r\n",
        "content-type: application/json;a=\"b, text/html\"\r\n",
        "content-type: application/json\r\ncontent-type: application/json\r\n",
        // And these are no type at all.
        "content-type: application/json;\r\n",
        "content-type: application/json;x\r\n",
        "content-type: application/json;=x\r\n",
        "content-type: application/json;a=\"b\r\n",
        "content-type: application/json;a=b c\r\n",
        "content-type: application/json;a=\u{e9}\r\n",
        "content-type: application/json a=b\r\n",
        "content-type: application/json\r\ncontent-encoding: gzip\r\n",
    ];
    for kind in types {
        for status in ["200 OK", "404 Not Found", "500 Oops"] {
            let answer = format!("HTTP/1.1 {status}\r\n{kind}content-length: 2\r\n\r\n{{}}");
            let plant = FakePlant::says(answer).await;
            let answer = bench(&plant).get("/annex/obeya/me").await;
            refused(answer, Refusal::NotData, 502, "bad-gateway").await;
        }
    }
}

/// Only what an answer of data needs. 101 is the one below 200 that is the
/// plant's last word.
#[tokio::test]
async fn a_status_that_is_not_listed_is_502() {
    let listed = [
        200, 201, 202, 204, 304, 400, 401, 403, 404, 405, 409, 410, 412, 413, 415, 422, 428, 429,
        500, 501, 502, 503, 504,
    ];
    let plant = FakePlant::does(|seen, mut stream| async move {
        let (_, status) = seen.target.split_once('?').expect("a status");
        let kind = match seen.target.starts_with("/live/") {
            true => "text/event-stream",
            false => "application/json",
        };
        let more = "connection: close, upgrade\r\nupgrade: h2c";
        let answer = format!("HTTP/1.1 {status} So\r\ncontent-type: {kind}\r\n{more}\r\n\r\n");
        let _ = stream.write_all(answer.as_bytes()).await;
    })
    .await;
    let bench = bench(&plant);
    for status in [101].into_iter().chain(200..1000) {
        let answer = bench.get(&format!("/annex/obeya/me?{status}")).await;
        if listed.contains(&status) {
            assert_eq!(answer.status().as_u16(), status);
            assert!(answer.extensions().get::<Refusal>().is_none(), "{status}");
        } else {
            refused(answer, Refusal::NotData, 502, "bad-gateway").await;
        }
    }
    // A stream is a 200 and nothing else.
    for status in listed {
        let path = format!("/annex/obeya/live/f1/a?{status}");
        for method in ["GET", "HEAD"] {
            let answer = bench.ask(asks(method, &path, "alice", "")).await;
            let passed = answer.extensions().get::<Refusal>().is_none();
            assert_eq!(passed, status == 200, "{method} {status}");
        }
    }
}

#[tokio::test]
async fn a_redirect_is_neither_followed_nor_passed() {
    let elsewhere = fine().await;
    for status in ["301", "302", "303", "307", "308"] {
        let location = format!("location: {}/stolen\r\n", elsewhere.url);
        let plant = FakePlant::says(json(&format!("{status} Go"), &location, "{}")).await;
        let answer = bench(&plant).get("/annex/obeya/me").await;
        assert!(!answer.headers().contains_key("location"));
        refused(answer, Refusal::NotData, 502, "bad-gateway").await;
        assert_eq!(plant.seen().len(), 1);
    }
    assert!(elsewhere.seen().is_empty());
}
