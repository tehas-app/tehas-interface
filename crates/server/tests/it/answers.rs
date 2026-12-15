//! What passes the door whole, and one annex beside another.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tehas_interface_routes::build;
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;

use crate::{Bench, FakePlant, asks, bench, bench_with, door_of, json, limits, plant_at, text};

#[tokio::test]
async fn the_request_and_the_answer_pass_as_they_came() {
    let plant = FakePlant::says(json("201 Created", "etag: \"9\"\r\n", r#"{"n": 9}"#)).await;
    let bench = bench(&plant);
    let path = "/annex/obeya/f/f1/ticket/%C3%A4?a=1&b=%2F..%2F&c=../x";
    let answer = bench.ask(asks("POST", path, "alice", "{\"a\": 1}")).await;
    assert_eq!(answer.status(), 201);
    assert_eq!(answer.headers()["content-type"], "application/json");
    assert_eq!(answer.headers()["etag"], "\"9\"");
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
        assert_eq!(kind, "application/problem+json");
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
        assert!(!answer.headers().contains_key("content-type"));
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
    serve_both(&bench);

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

fn serve_both(bench: &Bench) {
    let both = door_of("obeya").into_iter().chain(door_of("kanban"));
    let table = build(both).expect("a table");
    bench.site.serve(table).expect("a good table");
}

/// A plant that keeps its connections, and what it saw of them: how many are
/// open, and the hosts each was asked for.
#[derive(Clone, Default)]
struct Kept {
    open: Arc<AtomicUsize>,
    hosts: Arc<Mutex<Vec<BTreeSet<String>>>>,
}

impl Kept {
    async fn plant(&self) -> FakePlant {
        let kept = self.clone();
        FakePlant::does(move |first, stream| {
            let kept = kept.clone();
            async move {
                kept.open.fetch_add(1, Ordering::SeqCst);
                kept.serve(first.header("host"), stream).await;
                kept.open.fetch_sub(1, Ordering::SeqCst);
            }
        })
        .await
    }

    async fn serve(&self, host: Option<&str>, mut stream: TcpStream) {
        let mut host = host.expect("a host").to_owned();
        let mine = {
            let mut hosts = self.hosts.lock().expect("the hosts");
            hosts.push(BTreeSet::new());
            hosts.len() - 1
        };
        loop {
            self.hosts.lock().expect("the hosts")[mine].insert(host);
            // Long enough that requests sent at once are open at once.
            tokio::time::sleep(Duration::from_millis(20)).await;
            let _ = stream.write_all(json("200 OK", "", "{}").as_bytes()).await;
            let Some(next) = crate::read(&mut stream).await else {
                return;
            };
            host = next.header("host").expect("a host").to_owned();
        }
    }

    /// Waits until `n` connections are open.
    async fn falls_to(&self, n: usize) {
        let there = async {
            while self.open.load(Ordering::SeqCst) != n {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        let there = tokio::time::timeout(Duration::from_secs(10), there).await;
        let open = self.open.load(Ordering::SeqCst);
        assert!(there.is_ok(), "{open} are open, not {n}");
    }
}

/// Two annexes behind one proxy, which tells them apart by the host alone.
#[tokio::test]
async fn no_connection_is_shared_by_two_plants() {
    let kept = Kept::default();
    let proxy = kept.plant().await;
    let bench = bench(&proxy);
    for name in ["obeya", "kanban"] {
        let named = plant_at(&proxy.url).named(&format!("{name}.example"));
        bench.put(name, named.expect("a host"));
    }
    serve_both(&bench);
    for _ in 0..4 {
        for name in ["obeya", "kanban"] {
            let answer = bench.get(&format!("/annex/{name}/me")).await;
            assert_eq!(text(answer).await, "{}");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
    let hosts = kept.hosts.lock().expect("the hosts").clone();
    assert!(hosts.iter().all(|h| h.len() == 1), "{hosts:?}");
    assert!(hosts.len() < 8, "none was used again: {hosts:?}");
}

/// An annex that moves behind its proxy is another plant to it.
#[tokio::test]
async fn a_plant_that_changed_is_asked_on_a_new_connection() {
    let kept = Kept::default();
    let proxy = kept.plant().await;
    let bench = bench(&proxy);
    for name in ["old.example", "new.example"] {
        let named = plant_at(&proxy.url).named(name);
        bench.put("obeya", named.expect("a host"));
        for _ in 0..2 {
            assert_eq!(text(bench.get("/annex/obeya/me").await).await, "{}");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
    let hosts = kept.hosts.lock().expect("the hosts").clone();
    assert!(hosts.iter().all(|h| h.len() == 1), "{hosts:?}");
}

#[tokio::test]
async fn a_time_without_end_is_no_error() {
    let endless = crate::Limits {
        request_wait: Duration::MAX,
        answer_wait: Duration::MAX,
        idle: Duration::MAX,
        check: Duration::MAX,
        spare: Duration::MAX,
        ..limits()
    };
    let kept = Kept::default();
    let site = bench_with(&kept.plant().await, endless);
    for _ in 0..2 {
        assert_eq!(text(site.get("/annex/obeya/me").await).await, "{}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let events = "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\n\r\n: a\n\n";
    let site = bench_with(&FakePlant::says(events).await, endless);
    let answer = site.get("/annex/obeya/live/f1/a").await;
    assert_eq!(text(answer).await, ": a\n\n");
}

#[tokio::test]
async fn a_plants_spare_connections_are_few_and_do_not_stay() {
    let kept = Kept::default();
    let plant = kept.plant().await;
    let patient = bench(&plant);
    let many = |bench| async move {
        let asked = (0..20).map(|_| Bench::get(bench, "/annex/obeya/me"));
        for answer in futures_util::future::join_all(asked).await {
            assert_eq!(answer.status(), 200);
        }
    };
    many(&patient).await;
    kept.falls_to(8).await;

    let kept = Kept::default();
    let plant = kept.plant().await;
    let short = bench_with(
        &plant,
        crate::Limits {
            spare: Duration::from_millis(100),
            ..limits()
        },
    );
    many(&short).await;
    assert_eq!(short.get("/annex/obeya/me").await.status(), 200);
    kept.falls_to(0).await;
}
