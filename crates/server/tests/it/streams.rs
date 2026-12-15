//! Server-sent events through the door.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::body::{Body, HttpBody};
use axum::http::Method;
use http_body_util::BodyExt;
use tehas_interface_server::{Limits, Refusal};
use tokio::io::AsyncWriteExt;
use tokio::sync::mpsc;

use crate::{FakePlant, asks, bench, bench_with, hasty, json, limits, refused, text};

const HEAD: &str = "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream; charset=utf-8\r\n\r\n";
const PATH: &str = "/annex/obeya/live/f1/events";

/// A plant that streams what the test tells it, when it does, and hangs up
/// when the test lets go of the sender.
async fn told() -> (FakePlant, mpsc::UnboundedSender<&'static str>) {
    let (tell, told) = mpsc::unbounded_channel::<&'static str>();
    let told = Arc::new(Mutex::new(Some(told)));
    let plant = FakePlant::does(move |_, mut stream| {
        let told = told.lock().expect("the words").take();
        async move {
            let mut told = told.expect("one stream a test");
            let _ = stream.write_all(HEAD.as_bytes()).await;
            while let Some(words) = told.recv().await {
                if stream.write_all(words.as_bytes()).await.is_err() {
                    return;
                }
            }
        }
    })
    .await;
    (plant, tell)
}

/// The next piece, None at the end, and Err when the stream broke.
async fn next(body: &mut Body) -> Option<Result<String, axum::Error>> {
    let frame = tokio::time::timeout(Duration::from_secs(10), body.frame());
    let frame = frame.await.expect("a piece in time")?;
    let bytes = frame.map(|f| f.into_data().expect("data"));
    Some(bytes.map(|b| String::from_utf8(b.to_vec()).expect("text")))
}

async fn some(body: &mut Body) -> String {
    next(body).await.expect("a piece").expect("a whole one")
}

#[tokio::test]
async fn each_event_comes_as_it_is_sent_however_long_the_stream() {
    let (plant, tell) = told().await;
    let answer = bench_with(&plant, hasty()).get(PATH).await;
    assert_eq!(answer.status(), 200);
    let kind = &answer.headers()["content-type"];
    assert_eq!(kind, "text/event-stream; charset=utf-8");
    assert_eq!(answer.headers()["x-content-type-options"], "nosniff");
    let mut body = answer.into_body();
    assert_eq!(body.size_hint().exact(), None);
    let from = Instant::now();
    for event in ["data: 1\n\n", "id: 2\r\ndata: 2\r\n\r\n", ": hello\n\n"] {
        // The plant waits for the test, so nothing else is on its way.
        tell.send(event).expect("the plant");
        assert_eq!(some(&mut body).await, event);
        tokio::time::sleep(hasty().answer_wait / 2).await;
    }
    assert!(from.elapsed() > hasty().answer_wait, "past the time limit");
    tell.send("data: un").expect("the plant");
    tell.send("finished\n").expect("the plant");
    drop(tell);
    let mut rest = String::new();
    while let Some(piece) = next(&mut body).await {
        rest += &piece.expect("a whole piece");
    }
    assert_eq!(rest, "data: unfinished\n");
}

#[tokio::test]
async fn a_quiet_stream_is_kept_open_by_comments_between_events() {
    let (plant, tell) = told().await;
    let quick = Limits {
        idle: Duration::from_millis(50),
        ..limits()
    };
    let mut body = bench_with(&plant, quick).get(PATH).await.into_body();
    assert_eq!(some(&mut body).await, ": keep\n\n");
    // Half an event: the comments go on, and none lands in it.
    tell.send("data: a\n").expect("the plant");
    assert_eq!(some(&mut body).await, ": keep\n\n");
    assert_eq!(some(&mut body).await, ": keep\n\n");
    tell.send("data: b\n\n").expect("the plant");
    let mut piece = some(&mut body).await;
    while piece == ": keep\n\n" {
        piece = some(&mut body).await;
    }
    assert_eq!(piece, "data: a\ndata: b\n\n");
}

#[tokio::test]
async fn an_event_that_never_ends_breaks_the_stream_at_the_bound() {
    let (plant, tell) = told().await;
    let mut body = bench(&plant).get(PATH).await.into_body();
    tell.send("data: 1\n\n").expect("the plant");
    assert_eq!(some(&mut body).await, "data: 1\n\n");
    for _ in 0..11 {
        tell.send("0123456789").expect("the plant");
    }
    let broken = next(&mut body).await.expect("a piece");
    assert!(broken.is_err());
    assert!(next(&mut body).await.is_none());
}

#[tokio::test]
async fn a_plant_that_dies_mid_stream_breaks_it() {
    let chunked = "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\n\
        transfer-encoding: chunked\r\n\r\n9\r\ndata: 1\n\n\r\n5\r\nda";
    let plant = FakePlant::says(chunked).await;
    let mut body = bench(&plant).get(PATH).await.into_body();
    assert_eq!(some(&mut body).await, "data: 1\n\n");
    assert!(next(&mut body).await.expect("a piece").is_err());
    assert!(next(&mut body).await.is_none());
}

#[tokio::test]
async fn a_stream_ends_when_its_persons_session_does() {
    // Told by an event: it is not sent.
    let (plant, tell) = told().await;
    let site = bench(&plant);
    let mut body = site.get(PATH).await.into_body();
    tell.send("data: 1\n\n").expect("the plant");
    assert_eq!(some(&mut body).await, "data: 1\n\n");
    site.people.gone.store(true, Ordering::SeqCst);
    tell.send("data: 2\n\n").expect("the plant");
    assert!(next(&mut body).await.is_none());

    // Told by nothing, and the same for who may no longer read it.
    let often = Limits {
        check: Duration::from_millis(50),
        ..limits()
    };
    for ends in ["gone", "barred", "unsure"] {
        let (plant, tell) = told().await;
        let site = bench_with(&plant, often);
        let mut body = site.get(PATH).await.into_body();
        tell.send("data: 1\n\n").expect("the plant");
        assert_eq!(some(&mut body).await, "data: 1\n\n");
        let flag = match ends {
            "gone" => &site.people.gone,
            "barred" => &site.people.barred,
            _ => &site.people.unsure,
        };
        flag.store(true, Ordering::SeqCst);
        assert!(next(&mut body).await.is_none(), "{ends}");
    }
}

/// The plant's connection goes with the person's.
#[tokio::test]
async fn a_person_who_leaves_frees_the_plant() {
    let (plant, tell) = told().await;
    let answer = bench(&plant).get(PATH).await;
    drop(answer);
    let gone = async {
        // The fake plant stops, and lets go of the words, once a write fails.
        while tell.send("data: 1\n\n").is_ok() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    let gone = tokio::time::timeout(Duration::from_secs(10), gone);
    gone.await.expect("the plant to notice");
}

#[tokio::test]
async fn a_route_that_streams_may_also_answer_data() {
    let problem = json("404 Not Found", "", "{}");
    let site = bench(&FakePlant::says(problem).await);
    let answer = site.get(PATH).await;
    assert_eq!(answer.status(), 404);
    assert_eq!(text(answer).await, "{}");

    let plant = FakePlant::says(HEAD).await;
    let request = asks(Method::HEAD.as_str(), PATH, "alice", "");
    let answer = bench(&plant).ask(request).await;
    assert_eq!(answer.status(), 200);
    assert_eq!(text(answer).await, "");
}

#[tokio::test]
async fn a_stream_is_plain_text_on_a_route_that_names_it() {
    let packed = HEAD.replace("\r\n\r\n", "\r\ncontent-encoding: gzip\r\n\r\n");
    let answer = bench(&FakePlant::says(packed).await).get(PATH).await;
    refused(answer, Refusal::NotData, 502, "bad-gateway").await;
    let answer = bench(&FakePlant::says(HEAD).await)
        .get("/annex/obeya/me")
        .await;
    refused(answer, Refusal::NotData, 502, "bad-gateway").await;
}

#[tokio::test]
async fn a_stream_that_does_not_begin_is_504() {
    let plant = FakePlant::silent().await;
    let answer = bench_with(&plant, hasty()).get(PATH).await;
    refused(answer, Refusal::Late, 504, "internal").await;
}
