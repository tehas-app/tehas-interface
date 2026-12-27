//! What is kept of the presses that went out, and for how long.

use tehas_interface_auth::Secret;

use super::*;

fn person(login: &str, handle: &str) -> Person {
    Person::new(login.to_owned(), Secret::new(handle), None)
}

fn id(presses: &Presses, n: usize) -> String {
    format!("{}-{n:032x}", presses.run())
}

fn begun(presses: &Arc<Presses>, n: usize, login: &str) -> Begun {
    presses.begin(id(presses, n), &person(login, login), "/a", b"{}")
}

fn first(presses: &Arc<Presses>, n: usize, login: &str) -> First {
    match begun(presses, n, login) {
        Begun::First(first) => first,
        _ => panic!("{n} of {login} does not go out"),
    }
}

fn end(first: First, body: impl Into<Bytes>) {
    let (head, ()) = axum::http::Response::new(()).into_parts();
    first.told(&head, &body.into());
}

/// What a press that comes again is told: its answer's body, or none when it is
/// not known.
async fn again(presses: &Arc<Presses>, n: usize, login: &str) -> Option<Bytes> {
    let Begun::Again(again) = begun(presses, n, login) else {
        panic!("{n} of {login} is not known");
    };
    let body = again.answer().await?.into_body();
    Some(
        axum::body::to_bytes(body, usize::MAX)
            .await
            .expect("a body"),
    )
}

#[tokio::test(start_paused = true)]
async fn an_id_is_kept_for_five_minutes_after_its_answer() {
    let presses = Presses::new();
    let press = first(&presses, 1, "person-1");
    // However long the answer takes.
    tokio::time::advance(KEPT * 3).await;
    assert!(presses.has_sent(&id(&presses, 1)));
    end(press, "one");
    tokio::time::advance(KEPT - Duration::from_secs(1)).await;
    let told = again(&presses, 1, "person-1").await;
    assert_eq!(told.as_deref(), Some(&b"one"[..]));
    tokio::time::advance(Duration::from_secs(1)).await;
    assert!(!presses.has_sent(&id(&presses, 1)));
    assert!(presses.kept().is_empty());
}

/// The one answered longest ago makes room, and of the same person. One under way
/// is never let go: there is no room for a new one instead.
#[tokio::test(start_paused = true)]
async fn a_person_has_so_many_and_all_have_so_many() {
    let presses = Presses::new();
    end(first(&presses, 9999, "person-2"), "");
    let mut open: Vec<First> = (0..OF_ONE)
        .map(|n| first(&presses, n, "person-1"))
        .collect();
    assert!(matches!(begun(&presses, 100, "person-1"), Begun::Full));
    for n in [7, 3] {
        tokio::time::advance(Duration::from_secs(1)).await;
        end(open.remove(n), "");
    }
    open.push(first(&presses, 100, "person-1"));
    assert!(!presses.has_sent(&id(&presses, 7)));
    assert!(presses.has_sent(&id(&presses, 3)));
    assert!(presses.has_sent(&id(&presses, 9999)));
    assert_eq!(presses.kept().len(), OF_ONE + 1);

    let mut others = Vec::new();
    let held = presses.kept().len();
    for n in held..IN_ALL {
        others.push(first(&presses, 10_000 + n, &format!("person-{n}")));
    }
    open.push(first(&presses, 20_000, "person-x"));
    assert_eq!(presses.kept().len(), IN_ALL);
    assert!(!presses.has_sent(&id(&presses, 9999)));
    others.push(first(&presses, 20_001, "person-y"));
    assert!(!presses.has_sent(&id(&presses, 3)));
    assert!(matches!(begun(&presses, 20_002, "person-z"), Begun::Full));
    assert_eq!(presses.kept().len(), IN_ALL);
}

/// An account has one share, whatever its login was at each sign-in, and another
/// account that has the login by now has its own.
#[test]
fn a_new_login_has_no_share_of_its_own() {
    let presses = Presses::new();
    let of =
        |login: &str, account: &str| person(login, login).with_account(Some(account.to_owned()));
    let people = [of("person-1", "101"), of("person-one", "101")];
    let takes = |n: usize, who: &Person| presses.begin(id(&presses, n), who, "/a", b"{}");
    let _open: Vec<_> = (0..OF_ONE).map(|n| takes(n, &people[n % 2])).collect();
    assert_eq!(presses.kept().len(), OF_ONE);
    for (n, who) in people.iter().enumerate() {
        assert!(matches!(takes(100 + n, who), Begun::Full), "{n}");
    }
    let other = takes(200, &of("person-1", "102"));
    assert!(matches!(other, Begun::First(_)));
}

/// Of the answers the oldest go when they are too long together. The id stays,
/// and is not known.
#[tokio::test(start_paused = true)]
async fn the_answers_have_so_many_bytes_together() {
    let presses = Presses::new();
    let long = Bytes::from(vec![b' '; BYTES / 2]);
    for n in 0..3 {
        end(first(&presses, n, "person-1"), long.clone());
        tokio::time::advance(Duration::from_secs(1)).await;
    }
    assert_eq!(again(&presses, 0, "person-1").await, None);
    for n in 1..3 {
        assert!(again(&presses, n, "person-1").await.is_some(), "{n}");
    }
    let waits = first(&presses, 3, "person-1");
    let Begun::Again(waiting) = begun(&presses, 3, "person-1") else {
        panic!("it is not known");
    };
    end(waits, vec![b' '; BYTES + 1]);
    assert_eq!(again(&presses, 3, "person-1").await, None);
    assert!(presses.has_sent(&id(&presses, 3)));
    drop(waiting);
}

/// A press whose task ended with nothing said is not known, and is not made
/// again.
#[tokio::test]
async fn a_press_that_ended_early_is_not_known() {
    let presses = Presses::new();
    let press = first(&presses, 1, "person-1");
    let Begun::Again(waiting) = begun(&presses, 1, "person-1") else {
        panic!("it is not known");
    };
    drop(press);
    assert!(waiting.answer().await.is_none());
    assert_eq!(again(&presses, 1, "person-1").await, None);
}

/// Each run has another mark, and an id begins with it.
#[test]
fn a_header_is_read_as_what_it_is() {
    let (here, other) = (Presses::new(), Presses::new());
    assert_ne!(here.run(), other.run());
    let read = |values: &[&str]| {
        let mut headers = HeaderMap::new();
        for value in values {
            headers.append(PRESS_HEADER, value.parse().expect("a value"));
        }
        match here.named(&headers) {
            Named::No => "none",
            Named::Id(_) => "id",
            Named::Odd => "odd",
            Named::OtherRun => "other run",
        }
    };
    let good = id(&here, 1);
    assert_eq!(read(&[]), "none");
    assert_eq!(read(&[&good]), "id");
    assert_eq!(read(&[&id(&other, 1)]), "other run");
    for odd in [
        "",
        "-",
        &good[17..],
        &good[..48],
        &format!("{good}0"),
        &format!("0{good}"),
        &format!("{}g", &good[..48]),
        &format!("{}A", &good[..48]),
        &format!("{good}-0"),
    ] {
        assert_eq!(read(&[odd]), "odd", "{odd}");
    }
    assert_eq!(read(&[&good, &good]), "odd");
}
