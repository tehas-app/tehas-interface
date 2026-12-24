//! How many reads go out at once, who waits, and which connections stay.

use std::sync::Arc;
use std::time::Duration;

use hyper::Method;
use tehas_interface_fake_industry::{Answer, FakeIndustry, people};
use tehas_interface_inside::{Call, Error, Inside, PersonHandle, PublicRequest, Reads};
use tokio::sync::Mutex;
use tokio::task::JoinHandle;

use crate::caller;

/// The reads that may be under way at once.
const READS_AT_ONCE: usize = 128;
/// The connections of ended reads that stay.
const IDLE_MAX: usize = 32;

/// Each test here has some hundred files open, so one runs at a time.
static ONE: Mutex<()> = Mutex::const_new(());

/// A server that answers `known` and 27 and a passed-on call, and never a
/// status.
async fn holding() -> FakeIndustry {
    let fake = FakeIndustry::start().await.expect("the fake binds");
    fake.record("GET", "/v1/status", Answer::never());
    let known = serde_json::json!({"factories": [], "repos": {}, "endpoints": []});
    fake.record("GET", "/v1/known", Answer::json(&known));
    fake.record_people("acme");
    let passed = Answer::bytes(200, "text/plain", "passed on");
    fake.record_prefix("POST /v1/public", passed);
    fake
}

/// `n` reads that nobody answers, all of them out.
async fn hold(fake: &FakeIndustry, inside: &Arc<Inside>, n: usize) -> Vec<JoinHandle<()>> {
    let held = (0..n)
        .map(|_| {
            let inside = Arc::clone(inside);
            tokio::spawn(async move { drop(inside.status(&Call::none()).await) })
        })
        .collect();
    until(|| fake.requests().len() == n).await;
    held
}

async fn until(is: impl Fn() -> bool) {
    for _ in 0..500 {
        if is() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!("it never came to that");
}

fn reads_of(fake: &FakeIndustry, path: &str) -> usize {
    fake.requests().iter().filter(|r| r.path == path).count()
}

/// One place short of all taken, a read goes out at once.
#[tokio::test]
async fn the_last_place_is_a_place() {
    let _one = ONE.lock().await;
    let fake = holding().await;
    let inside = Arc::new(caller(&fake));
    let _held = hold(&fake, &inside, READS_AT_ONCE - 1).await;
    inside.known(&Call::none()).await.expect("the last place");
}

/// With every place taken a read waits two seconds and no longer, and does not
/// go out.
#[tokio::test]
async fn a_read_past_the_places_waits_two_seconds() {
    let _one = ONE.lock().await;
    let fake = holding().await;
    let inside = Arc::new(caller(&fake));
    let _held = hold(&fake, &inside, READS_AT_ONCE).await;
    tokio::time::pause();
    let began = tokio::time::Instant::now();
    let got = inside.known(&Call::none()).await;
    let took = began.elapsed();
    assert!(
        matches!(&got, Err(Error::Quiet(why)) if why.contains("no place")),
        "{got:?}"
    );
    let two = Duration::from_secs(2);
    assert!((two..two * 2).contains(&took), "{took:?}");
    assert_eq!(reads_of(&fake, "/v1/known"), 0);
}

/// What a read says that is not answered.
async fn unanswered<T>(read: impl Future<Output = Result<T, Error>>) -> String {
    match read.await {
        Err(Error::Quiet(why)) => why,
        Err(other) => format!("{other:?}"),
        Ok(_) => "it was answered".to_owned(),
    }
}

/// Each of the reads needs a place, a stream too: with every one taken, none
/// goes out.
#[tokio::test]
async fn every_read_takes_a_place() {
    let _one = ONE.lock().await;
    let fake = holding().await;
    let inside = Arc::new(caller(&fake));
    let _held = hold(&fake, &inside, READS_AT_ONCE).await;
    let call = Call::none();
    tokio::time::pause();
    let (of_all, of_one) = tokio::join!(
        async {
            <[String; 8]>::from(tokio::join!(
                unanswered(inside.hello(&call)),
                unanswered(inside.status(&call)),
                unanswered(inside.usage(&call)),
                unanswered(inside.live(None, None, &call)),
                unanswered(inside.known(&call)),
                unanswered(inside.activity(&call)),
                unanswered(inside.line(&call)),
                unanswered(inside.annexes(&call)),
            ))
        },
        async {
            <[String; 9]>::from(tokio::join!(
                unanswered(inside.factories(&call)),
                unanswered(inside.milestones("acme", &call)),
                unanswered(inside.releases("acme", &call)),
                unanswered(inside.ticket("acme", 7, &call)),
                unanswered(inside.ticket_events("acme", 7, None, &call)),
                unanswered(inside.lines("acme", None, &call)),
                unanswered(inside.events("acme", None, None, &call)),
                unanswered(inside.queue("acme", &call)),
                unanswered(inside.waits("acme", &call)),
            ))
        },
    );
    for why in of_all.iter().chain(&of_one) {
        assert!(why.contains("found no place"), "{why}");
    }
    assert_eq!(fake.requests().len(), READS_AT_ONCE);
}

/// A read has its place until its answer is whole, and not only until the
/// answer begins.
#[tokio::test]
async fn a_place_is_held_for_the_whole_read() {
    let _one = ONE.lock().await;
    let fake = holding().await;
    let begun = Answer::bytes(200, "application/json", "{").left_open();
    fake.record("GET", "/v1/status", begun);
    let inside = Arc::new(caller(&fake));
    let _held = hold(&fake, &inside, READS_AT_ONCE).await;
    // Time for the answers to begin.
    tokio::time::sleep(Duration::from_millis(300)).await;
    tokio::time::pause();
    let why = unanswered(inside.known(&Call::none())).await;
    assert!(why.contains("found no place"), "{why}");
}

/// A read that waits goes out when one before it ends, here because its caller
/// went.
#[tokio::test]
async fn a_place_is_free_again_when_a_caller_goes() {
    let _one = ONE.lock().await;
    let fake = holding().await;
    let inside = Arc::new(caller(&fake));
    let held = hold(&fake, &inside, READS_AT_ONCE).await;
    let waits = {
        let inside = Arc::clone(&inside);
        tokio::spawn(async move { inside.known(&Call::none()).await })
    };
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(
        reads_of(&fake, "/v1/known"),
        0,
        "it went out past the places"
    );
    held[0].abort();
    waits.await.expect("no panic").expect("the place came free");
}

/// What a press or a passed-on call needs takes no place, so it goes through
/// while every place is taken: the gate's question, the read behind it, and the
/// call itself. The sign-in's calls neither.
#[tokio::test]
async fn a_press_and_a_passed_on_call_wait_for_no_place() {
    let _one = ONE.lock().await;
    let fake = holding().await;
    let inside = Arc::new(caller(&fake));
    let _held = hold(&fake, &inside, READS_AT_ONCE).await;
    let began = tokio::time::Instant::now();
    let call = Call::none().person(PersonHandle::new(people::HANDLE));
    assert_eq!(inside.reads("acme", &call).await, Reads::Yes);
    inside.known_at_once(&Call::none()).await.expect("5");
    inside.sign_out(&call).await.expect("28");
    let press = PublicRequest::new(Method::POST, "chat.example.org", "/api/acme/messages");
    let answer = inside.public(press).await.expect("32");
    assert_eq!(answer.body.bytes().await.expect("its body"), "passed on");
    let took = began.elapsed();
    assert!(took < Duration::from_secs(1), "something waited: {took:?}");
}

/// A stream has its place only until it begins.
#[tokio::test]
async fn an_open_stream_holds_no_place() {
    let _one = ONE.lock().await;
    let fake = holding().await;
    let quiet = Answer::bytes(200, "text/event-stream", ": hello\n\n").left_open();
    fake.record("GET", "/v1/live", quiet);
    let inside = Arc::new(caller(&fake));
    let mut open = Vec::new();
    for _ in 0..=READS_AT_ONCE {
        open.push(inside.live(None, None, &Call::none()).await.expect("4"));
    }
    inside.known(&Call::none()).await.expect("a place is free");
}

/// After a burst the connections up to [`IDLE_MAX`] stay for the next reads,
/// and within a minute with nothing to do they are gone.
#[tokio::test]
async fn idle_connections_are_few_and_end() {
    let _one = ONE.lock().await;
    let fake = holding().await;
    let known = serde_json::json!({"factories": [], "repos": {}, "endpoints": []});
    let late = Answer::json(&known).after(Duration::from_millis(200));
    fake.record("GET", "/v1/known", late);
    let inside = Arc::new(caller(&fake));
    let burst = |n: usize| {
        let reads = (0..n).map(|_| {
            let inside = Arc::clone(&inside);
            tokio::spawn(async move { inside.known(&Call::none()).await })
        });
        reads.collect::<Vec<_>>()
    };
    for read in burst(3 * IDLE_MAX) {
        read.await.expect("no panic").expect("5");
    }
    until(|| fake.open() == IDLE_MAX).await;
    let made = fake.connections();
    for read in burst(IDLE_MAX) {
        read.await.expect("no panic").expect("5");
    }
    assert_eq!(fake.connections(), made, "a kept connection was not used");

    tokio::time::pause();
    tokio::time::sleep(Duration::from_secs(29)).await;
    assert_eq!(fake.open(), IDLE_MAX, "closed too early");
    tokio::time::sleep(Duration::from_secs(32)).await;
    tokio::time::resume();
    until(|| fake.open() == 0).await;
}

/// A passed-on call leaves no connection behind, whatever its `Host` says.
#[tokio::test]
async fn a_passed_on_call_leaves_no_connection() {
    let _one = ONE.lock().await;
    let fake = holding().await;
    let inside = caller(&fake);
    for port in 1..=5 {
        let host = format!("chat.example.org:{port}");
        let press = PublicRequest::new(Method::POST, host, "/api/acme/messages");
        let answer = inside.public(press).await.expect("32");
        answer.body.bytes().await.expect("its body");
    }
    until(|| fake.open() == 0).await;
    assert_eq!(fake.connections(), 5);
}
