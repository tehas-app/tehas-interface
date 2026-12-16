//! The peer check of `ui.sock`, as the fake holds it and the client
//! meets it (the design's 2.1): the socket admits the uid it waits for
//! and refuses every other, before a word is read.

use tehas_interface_fake_industry::{Answer, FakeIndustry, peer_uid};
use tehas_interface_inside::{Call, Error};

use crate::caller;

fn known_answer() -> Answer {
    Answer::json(&serde_json::json!({
        "factories": [], "repos": {}, "endpoints": [],
    }))
}

#[tokio::test]
async fn the_peer_the_socket_waits_for_is_let_in() {
    // The rule holds with its own uid named: the call passes and is seen.
    let own = peer_uid().expect("the uid of this process");
    let fake = FakeIndustry::accepting_uid(own)
        .await
        .expect("the fake binds");
    fake.record("GET", "/v1/known", known_answer());
    caller(&fake)
        .known(&Call::none())
        .await
        .expect("the peer is let in");
    assert_eq!(fake.refusals(), 0, "its own uid is nobody's refusal");
    assert_eq!(fake.requests().len(), 1);
}

#[tokio::test]
async fn a_foreign_peer_is_refused_before_a_word_is_read() {
    // `ui.sock` refuses every uid but `interface`'s — millwright and pi
    // included (the design's 2.1). The refused peer gets nothing at all,
    // which the client reads as the quiet of no industry, and the fake
    // keeps the refusal and none of the call.
    let own = peer_uid().expect("the uid of this process");
    let fake = FakeIndustry::accepting_uid(own + 1)
        .await
        .expect("the fake binds");
    fake.record("GET", "/v1/known", known_answer());
    match caller(&fake).known(&Call::none()).await {
        Err(Error::Quiet(_)) => {}
        other => panic!("a refused peer meets the quiet, not {other:?}"),
    }
    assert_eq!(fake.refusals(), 1, "the refusal is counted");
    assert!(
        fake.requests().is_empty(),
        "and no word of the call was read"
    );
}
