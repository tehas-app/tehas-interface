//! How many reads go out at once, who waits, and which connections stay.

use std::sync::Arc;
use std::time::Duration;

use hyper::Method;
use tehas_interface_fake_industry::{Answer, FakeIndustry, people};
use tehas_interface_inside::{Call, Error, Inside, PersonHandle, PublicRequest, Reads, Share};
use tokio::sync::Mutex;
use tokio::task::JoinHandle;

use crate::caller;

/// The reads that may be under way at once.
const READS_AT_ONCE: usize = 128;
/// The reads that one person may have under way at once.
const READS_OF_ONE: usize = 16;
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
    fake.record_prefix("GET /v1/public", passed);
    fake
}

/// `n` reads that nobody answers, all of them out, and of no share.
async fn hold(fake: &FakeIndustry, inside: &Arc<Inside>, n: usize) -> Vec<JoinHandle<()>> {
    let call = Call::none().share(Share::Program);
    hold_for(&call, fake, inside, n).await
}

/// The same for `call`.
async fn hold_for(
    call: &Call,
    fake: &FakeIndustry,
    inside: &Arc<Inside>,
    n: usize,
) -> Vec<JoinHandle<()>> {
    let before = fake.requests().len();
    let held = (0..n)
        .map(|_| {
            let (inside, call) = (Arc::clone(inside), call.clone());
            tokio::spawn(async move { drop(inside.status(&call).await) })
        })
        .collect();
    until(|| fake.requests().len() == before + n).await;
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
/// while every place is taken: the gate's question and the call itself. The sign-in's calls neither.
#[tokio::test]
async fn a_press_and_a_passed_on_call_wait_for_no_place() {
    let _one = ONE.lock().await;
    let fake = holding().await;
    let inside = Arc::new(caller(&fake));
    let _held = hold(&fake, &inside, READS_AT_ONCE).await;
    let began = tokio::time::Instant::now();
    let call = Call::none().person(PersonHandle::new(people::HANDLE));
    assert_eq!(inside.reads("acme", &call).await, Reads::Yes);
    inside.sign_out(&call).await.expect("28");
    let call = PublicRequest::new(Method::GET, "acme.example.org", "/host/ticket/7");
    let answer = inside.public(call).await.expect("32");
    assert_eq!(answer.body.bytes().await.expect("its body"), "passed on");
    let took = began.elapsed();
    assert!(took < Duration::from_secs(1), "something waited: {took:?}");
}

/// One person has sixteen reads at once, by all their sign-ins together. The next one
/// waits for its own eight seconds and does not go out, and goes out when one of
/// theirs ends. Another person's go out at once, and so do those of nobody.
#[tokio::test]
async fn one_person_has_a_share_of_the_places() {
    let _one = ONE.lock().await;
    let fake = holding().await;
    let inside = Arc::new(caller(&fake));
    let of = |whose: &str, handle: &str| {
        let whose = Share::Person(whose.to_owned());
        Call::none().person(PersonHandle::new(handle)).share(whose)
    };
    let mut held = Vec::new();
    for n in 0..READS_OF_ONE {
        let (inside, call) = (
            Arc::clone(&inside),
            of("account 1", &format!("h-{}", n % 3)),
        );
        held.push(tokio::spawn(
            async move { drop(inside.status(&call).await) },
        ));
    }
    until(|| fake.requests().len() == READS_OF_ONE).await;
    let more = {
        let (inside, call) = (Arc::clone(&inside), of("account 1", "h-9"));
        tokio::spawn(async move { inside.known(&call).await })
    };
    tokio::time::sleep(Duration::from_millis(100)).await;
    for call in [of("account 2", "h-1"), Call::none()] {
        let began = tokio::time::Instant::now();
        inside.known(&call).await.expect("another's");
        assert!(began.elapsed() < Duration::from_secs(1), "{call:?}");
    }
    assert_eq!(
        reads_of(&fake, "/v1/known"),
        2,
        "it went out past the share"
    );
    held[0].abort();
    more.await.expect("no panic").expect("a place of theirs");
    // One of theirs is free: taken again, the next finds none.
    let again = {
        let (inside, call) = (Arc::clone(&inside), of("account 1", "h-0"));
        tokio::spawn(async move { drop(inside.status(&call).await) })
    };
    until(|| reads_of(&fake, "/v1/status") == READS_OF_ONE + 1).await;
    tokio::time::pause();
    let began = tokio::time::Instant::now();
    let why = unanswered(inside.known(&of("account 1", "h-0"))).await;
    let took = began.elapsed();
    assert!(why.contains("found no place"), "{why}");
    let eight = Duration::from_secs(8);
    assert!(
        (eight..eight + Duration::from_secs(1)).contains(&took),
        "{took:?}"
    );
    again.abort();
}

/// Who has waited for their own share still has the two seconds of everybody for a
/// place among all. A visitor's read has two for both, so that no crowd of them
/// piles up.
#[tokio::test]
async fn the_wait_for_one_s_share_is_beside_the_wait_for_a_place() {
    let _one = ONE.lock().await;
    let fake = holding().await;
    let inside = Arc::new(caller(&fake));
    let person = Call::none().person(PersonHandle::new("h-1"));
    let person = person.share(Share::Person("account 1".to_owned()));
    let own = hold_for(&person, &fake, &inside, READS_OF_ONE).await;
    let visitors = hold_for(&Call::none(), &fake, &inside, 64).await;
    let _rest = hold(&fake, &inside, READS_AT_ONCE - READS_OF_ONE - 64).await;
    tokio::time::pause();
    let waits = async |call: &Call| {
        let began = tokio::time::Instant::now();
        let why = unanswered(inside.known(call)).await;
        assert!(why.contains("found no place"), "{why}");
        began.elapsed().as_secs()
    };
    // One of their own ends after six seconds, and somebody else has its place.
    let program = Call::none().share(Share::Program);
    let next = {
        let (inside, call) = (Arc::clone(&inside), program.clone());
        async move { drop(inside.status(&call).await) }
    };
    let mut taken = None;
    let ends = async {
        tokio::time::sleep(Duration::from_secs(6)).await;
        taken = Some(tokio::spawn(next));
        tokio::task::yield_now().await;
        own[0].abort();
    };
    let nobody = Call::none();
    let (visits, took, ()) = tokio::join!(waits(&nobody), waits(&person), ends);
    assert_eq!((visits, took), (2, 8));
    for one in own.iter().chain(&visitors).chain(&taken) {
        one.abort();
    }
}

/// Who waits for a place of their own share holds none of all the places: one person
/// asks for more than there are, and another reads at once meanwhile.
#[tokio::test]
async fn who_waits_for_their_share_holds_no_place() {
    let _one = ONE.lock().await;
    let fake = holding().await;
    let inside = Arc::new(caller(&fake));
    let of = |whose: &str| {
        let whose = Share::Person(whose.to_owned());
        let person = PersonHandle::new("h-1");
        Call::none().person(person).share(whose)
    };
    let asked: Vec<_> = (0..200)
        .map(|_| {
            let (inside, call) = (Arc::clone(&inside), of("account 1"));
            tokio::spawn(async move { drop(inside.status(&call).await) })
        })
        .collect();
    until(|| fake.requests().len() == READS_OF_ONE).await;
    let began = tokio::time::Instant::now();
    inside.known(&of("account 2")).await.expect("another's");
    let took = began.elapsed();
    assert!(took < Duration::from_secs(1), "{took:?}");
    assert_eq!(reads_of(&fake, "/v1/status"), READS_OF_ONE);
    for one in asked {
        one.abort();
    }
}

/// All who are not signed in have half of the places together. While industry says
/// nothing they fill it, and somebody signed in still reads at once.
#[tokio::test]
async fn visitors_leave_half_of_the_places() {
    const VISITORS: usize = 64;
    let _one = ONE.lock().await;
    let fake = holding().await;
    let inside = Arc::new(caller(&fake));
    let _held = hold_for(&Call::none(), &fake, &inside, VISITORS).await;
    let more = {
        let inside = Arc::clone(&inside);
        tokio::spawn(async move { drop(inside.status(&Call::none()).await) })
    };
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(reads_of(&fake, "/v1/status"), VISITORS);
    let began = tokio::time::Instant::now();
    let person = Call::none().person(PersonHandle::new("h-1"));
    let person = person.share(Share::Person("account 1".to_owned()));
    inside.known(&person).await.expect("a place");
    assert!(began.elapsed() < Duration::from_secs(1));
    more.abort();
    tokio::time::pause();
    let why = unanswered(inside.known(&Call::none())).await;
    assert!(why.contains("found no place"), "{why}");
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
        let host = format!("acme.example.org:{port}");
        let call = PublicRequest::new(Method::GET, host, "/host/ticket/7");
        let answer = inside.public(call).await.expect("32");
        answer.body.bytes().await.expect("its body");
    }
    until(|| fake.open() == 0).await;
    assert_eq!(fake.connections(), 5);
}
