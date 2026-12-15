//! What passes the door whole, and one annex beside another.

use tehas_interface_routes::build;
use tokio::io::AsyncWriteExt;

use crate::{FakePlant, asks, bench, door_of, json, text};

#[tokio::test]
async fn the_request_and_the_answer_pass_as_they_came() {
    let plant = FakePlant::says(json("201 Created", "location: /f/f1/9\r\n", r#"{"n": 9}"#)).await;
    let bench = bench(&plant);
    let path = "/annex/obeya/f/f1/ticket/%C3%A4?a=1&b=%2F..%2F&c=../x";
    let answer = bench.ask(asks("POST", path, "alice", "{\"a\": 1}")).await;
    assert_eq!(answer.status(), 201);
    assert_eq!(answer.headers()["content-type"], "application/json");
    assert_eq!(answer.headers()["location"], "/f/f1/9");
    assert_eq!(text(answer).await, r#"{"n": 9}"#);
    let seen = plant.only();
    assert_eq!(seen.method, "POST");
    assert_eq!(seen.target, "/f/f1/ticket/%C3%A4?a=1&b=%2F..%2F&c=../x");
    assert_eq!(seen.body, b"{\"a\": 1}");
}

#[tokio::test]
async fn a_plants_own_refusal_passes_as_it_came() {
    let problem = r#"{"type":"urn:obeya:held","title":"Held.","status":409,"by":"bob"}"#;
    for status in ["409 Conflict", "500 Oops", "401 Unauthorized", "504 Late"] {
        let length = problem.len();
        let plant = FakePlant::says(format!(
            "HTTP/1.1 {status}\r\ncontent-type: Application/Problem+JSON; charset=utf-8\r\n\
             content-length: {length}\r\n\r\n{problem}"
        ));
        let answer = bench(&plant.await).get("/annex/obeya/me").await;
        assert_eq!(answer.status().as_str(), &status[..3]);
        let kind = &answer.headers()["content-type"];
        assert_eq!(kind, "Application/Problem+JSON; charset=utf-8");
        assert_eq!(text(answer).await, problem);
    }
}

#[tokio::test]
async fn an_answer_with_no_body_needs_no_type() {
    let empty = [
        "204 No Content\r\n\r\n",
        "304 Not Modified\r\netag: \"a\"\r\n\r\n",
        "202 Accepted\r\ncontent-length: 0\r\n\r\n",
    ];
    for head in empty {
        let plant = FakePlant::says(format!("HTTP/1.1 {head}")).await;
        let answer = bench(&plant).get("/annex/obeya/me").await;
        assert_eq!(answer.status().as_str(), &head[..3]);
        assert_eq!(text(answer).await, "");
    }
}

#[tokio::test]
async fn a_head_says_the_length_it_does_not_send() {
    let head = "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 9000\r\n\r\n";
    let plant = FakePlant::says(head).await;
    let bench = bench(&plant);
    let answer = bench
        .ask(asks("HEAD", "/annex/obeya/me", "alice", ""))
        .await;
    assert_eq!(answer.status(), 200);
    assert_eq!(answer.headers()["content-length"], "9000");
    assert_eq!(text(answer).await, "");
    assert_eq!(plant.only().method, "HEAD");
}

#[tokio::test]
async fn a_plant_behind_a_proxy_is_asked_for_by_its_name() {
    let plant = FakePlant::says(json("200 OK", "", "{}")).await;
    let bench = bench(&plant);
    let named = crate::plant_at(&plant.url).named("obeya.example");
    bench.put("obeya", named.expect("a host"));
    bench.get("/annex/obeya/me").await;
    assert_eq!(plant.only().header("host"), Some("obeya.example"));
}

/// A plant that never answers holds up nobody else's, and not its own next
/// request either.
#[tokio::test]
async fn a_failing_plant_does_not_slow_another() {
    let slow = FakePlant::silent().await;
    let quick = FakePlant::does(|seen, mut stream| async move {
        let body = format!("{:?}", seen.target);
        let _ = stream.write_all(json("200 OK", "", &body).as_bytes()).await;
    })
    .await;
    let bench = bench(&slow);
    bench.register("kanban", &quick.url);
    let both = door_of("obeya").into_iter().chain(door_of("kanban"));
    let table = build(both).expect("a table");
    bench.site.serve(table).expect("a good table");

    let stuck = futures_util::future::join_all((0..50).map(|_| bench.get("/annex/obeya/me")));
    let fine = async {
        for _ in 0..10 {
            let answer = bench.get("/annex/kanban/me").await;
            assert_eq!(answer.status(), 200);
        }
    };
    tokio::select! {
        biased;
        _ = stuck => panic!("the slow plant answered first"),
        () = fine => {}
    }
}
