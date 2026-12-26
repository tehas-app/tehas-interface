//! How many sign-ins are under way at once, and that one visitor cannot take
//! every place.

use std::sync::Arc;

use tehas_interface_auth::places::Who;
use tehas_interface_auth::{COOKIE, NONCE};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::{Got, HANDLE, Provider, Rig, title};

const FROM_YOU: &str = "Many sign-ins are under way, some of them from your network. Reload this page in a few seconds.";
const FROM_ALL: &str = "Many sign-ins are under way. Reload this page in a few seconds.";

fn at(n: usize) -> Who {
    Who::at(format!("192.0.2.{n}").parse().expect("an address"))
}

/// A rig whose starts or trades wait for `gate`.
fn waiting(starts: bool, gate: &Arc<Semaphore>) -> Arc<Rig> {
    let held = Some(Arc::clone(gate));
    let provider = if starts {
        Provider {
            link_held: held,
            ..Provider::default()
        }
    } else {
        Provider {
            held,
            ..Provider::default()
        }
    };
    Arc::new(Rig::with("http", "tehas", provider))
}

/// The answers under way, and the ones that came at once.
struct Asked {
    s: Arc<Rig>,
    open: JoinSet<Got>,
}

impl Asked {
    fn new(s: &Arc<Rig>) -> Asked {
        Asked {
            s: Arc::clone(s),
            open: JoinSet::new(),
        }
    }

    /// Asks `path` as `who`: the answer, or None where it waits.
    async fn ask(&mut self, who: Who, path: &str, nonce: &str) -> Option<Got> {
        let (s, path, nonce) = (Arc::clone(&self.s), path.to_owned(), nonce.to_owned());
        self.open.spawn(async move {
            let with = [("cookie", nonce.as_str())];
            s.of(who, "industry", "GET", &path, &with).await
        });
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }
        self.open.try_join_next().map(|got| got.expect("no panic"))
    }

    /// Asks for a start, or for the end of a sign-in of its own.
    async fn one(&mut self, starts: bool, who: Who) -> Option<Got> {
        if starts {
            return self.ask(who, "/auth/signin?back=%2F", "").await;
        }
        let (path, nonce) = begun(&self.s).await;
        self.ask(who, &path, &nonce).await
    }
}

/// The way back of a sign-in that begins now, and its browser's cookie.
async fn begun(s: &Rig) -> (String, String) {
    let (state, nonce) = s.start_sign_in("industry").await;
    (format!("/auth/callback?code=good&state={state}"), nonce)
}

/// One address has half of the places and no more. Another gets in beside it.
#[tokio::test]
async fn one_address_leaves_half_to_the_others() {
    for (starts, half, share) in [(true, 16, 4), (false, 32, 8)] {
        let gate = Arc::new(Semaphore::new(0));
        let s = waiting(starts, &gate);
        let mut asked = Asked::new(&s);
        for n in 0..half {
            assert!(asked.one(starts, at(1)).await.is_none(), "{n}");
        }
        let got = asked.one(starts, at(1)).await.expect("no place");
        assert_eq!((got.status, title(&got).as_str()), (429, FROM_YOU));
        assert_eq!(got.headers["retry-after"], "5");
        for n in 0..share {
            assert!(asked.one(starts, at(2)).await.is_none(), "{n}");
        }
        let got = asked.one(starts, at(2)).await.expect("no place");
        assert_eq!(got.status, 429);
        // As one ends, its place is another's. An answer at a time.
        gate.add_permits(1);
        assert!(asked.open.join_next().await.is_some());
        assert!(asked.one(starts, at(3)).await.is_none());
    }
}

/// Where no address is named, a quarter is left for whoever has one.
#[tokio::test]
async fn visitors_with_no_address_leave_a_quarter() {
    for (starts, most) in [(true, 24), (false, 48)] {
        let gate = Arc::new(Semaphore::new(0));
        let s = waiting(starts, &gate);
        let mut asked = Asked::new(&s);
        for n in 0..most {
            assert!(asked.one(starts, Who::Unnamed).await.is_none(), "{n}");
        }
        let got = asked.one(starts, Who::Unnamed).await.expect("no place");
        assert_eq!((got.status, title(&got).as_str()), (503, FROM_ALL));
        assert_eq!(got.headers["retry-after"], "5");
        for n in 0..most / 3 {
            assert!(asked.one(starts, at(n)).await.is_none(), "{n}");
        }
        let got = asked.one(starts, at(200)).await.expect("no place");
        assert_eq!((got.status, title(&got).as_str()), (503, FROM_ALL));
    }
}

/// Whoever finds no place on the way back has lost nothing: the same address
/// finishes the sign-in later. The page is for a person, and says no code.
#[tokio::test]
async fn a_way_back_with_no_place_is_good_a_little_later() {
    let gate = Arc::new(Semaphore::new(0));
    let s = waiting(false, &gate);
    let mut asked = Asked::new(&s);
    for _ in 0..32 {
        assert!(asked.one(false, at(1)).await.is_none());
    }
    let (path, nonce) = begun(&s).await;
    let with = [("cookie", nonce.as_str()), ("accept", "text/html")];
    let got = s.of(at(1), "industry", "GET", &path, &with).await;
    assert_eq!(got.status, 429);
    assert!(got.body.contains(FROM_YOU), "{}", got.body);
    assert!(!got.body.contains("code="), "{}", got.body);
    assert_eq!(got.headers["cache-control"], "private, no-store");
    assert!(got.set().is_empty(), "its cookie stays: {:?}", got.set());
    gate.add_permits(33);
    while asked.open.join_next().await.is_some() {}
    let got = s.of(at(1), "industry", "GET", &path, &with).await;
    assert_eq!(got.status, 303, "{}", got.body);
    got.cookie(COOKIE);
}

/// A way back that is nobody's takes no place, however many there are.
#[tokio::test]
async fn junk_takes_no_place() {
    let gate = Arc::new(Semaphore::new(0));
    let s = waiting(false, &gate);
    let junk = format!("/auth/callback?code=good&state={}", "0".repeat(64));
    let mut asked = Asked::new(&s);
    for _ in 0..32 {
        assert!(asked.one(false, at(1)).await.is_none());
    }
    // It meets its own answer, and not that there is no place.
    let nonce = format!("{NONCE}=x");
    let got = asked.ask(at(1), &junk, &nonce).await.expect("an answer");
    assert_eq!(got.status, 400);
}

/// A trade goes on when its browser has gone, so it has its place until it
/// ends. A start's goes with the browser.
#[tokio::test]
async fn a_browser_that_goes_frees_a_start_and_not_a_trade() {
    for (starts, half) in [(true, 16), (false, 32)] {
        let gate = Arc::new(Semaphore::new(0));
        let s = waiting(starts, &gate);
        let mut asked = Asked::new(&s);
        for _ in 0..half {
            assert!(asked.one(starts, at(1)).await.is_none());
        }
        asked.open.shutdown().await;
        let next = asked.one(starts, at(1)).await;
        assert_eq!(next.is_none(), starts, "a start is free, a trade is not");
        // Each trade nobody waits for gives its handle back, and its place.
        if !starts {
            gate.add_permits(half);
            assert_eq!(s.told().await, vec![HANDLE; half]);
            assert!(asked.one(starts, at(1)).await.is_none());
        }
    }
}
