//! The questions an open live stream asks industry again and again: whether its
//! person may still read (27), and what the annexes are (30). Streams that would
//! ask the same thing at the same time ask it once (the plan's 2.7).
//!
//! Each stream looks every [`EVERY`]. All that ask one question look at one
//! moment ([`Looks::ticks`]), and the first of them asks. The others take its
//! answer. The moments of different questions lie apart, so that not all go out at
//! once.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use futures_util::FutureExt;
use futures_util::future::{BoxFuture, Shared};
use tokio::time::{Instant, Interval, MissedTickBehavior, interval_at};

use tehas_interface_auth::{Person, Reads};

use crate::serve::State;
use crate::sessions;
use crate::views::{self, Read};

/// How often a live stream asks whether its session still lives and whether it
/// may still be read.
pub(crate) const EVERY: Duration = Duration::from_secs(5);
/// How far apart the looks of one round lie. The question about the annexes is
/// one for all the streams of a person, so all of one round take one answer.
const APART: Duration = Duration::from_secs(1);

/// Who asks, by the handle, and about which factory.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) struct Asker {
    handle: Option<String>,
    factory: Option<String>,
}

impl Asker {
    pub(crate) fn of(person: Option<&Person>, factory: Option<&str>) -> Asker {
        Asker {
            handle: person.map(|p| p.handle().expose().to_owned()),
            factory: factory.map(str::to_owned),
        }
    }
}

pub(crate) struct Looks {
    /// From when the rounds are counted.
    began: Instant,
    reads: Asked<Asker, Reads>,
    annexes: Asked<Asker, Option<Arc<Read>>>,
}

impl Default for Looks {
    fn default() -> Looks {
        Looks {
            began: Instant::now(),
            reads: Asked::default(),
            annexes: Asked::default(),
        }
    }
}

impl Looks {
    /// The moments at which a stream of `who` looks. The first is within
    /// [`EVERY`] from now.
    pub(crate) fn ticks(&self, who: &Asker) -> Interval {
        let mut hash = DefaultHasher::new();
        who.hash(&mut hash);
        let of = self.began + APART.mul_f64((hash.finish() % 1000) as f64 / 1000.0);
        let past = of.elapsed().as_nanos() / EVERY.as_nanos();
        let rounds = u32::try_from(past).unwrap_or(u32::MAX).saturating_add(1);
        let mut ticks = interval_at(of + EVERY * rounds, EVERY);
        // Whoever waited long for an answer is with the others again after it.
        ticks.set_missed_tick_behavior(MissedTickBehavior::Skip);
        ticks
    }
}

/// Call 27 for `person` and `factory`, for the look of `at`. No answer is
/// [`Reads::Unsure`].
pub(crate) async fn reads(
    state: &Arc<State>,
    person: Option<&Person>,
    factory: &str,
    at: Instant,
) -> Reads {
    let who = Asker::of(person, Some(factory));
    let (inside, person) = (Arc::clone(&state.inside), person.cloned());
    let factory = factory.to_owned();
    let ask = async move { sessions::may_read(&inside, person.as_ref(), &factory).await };
    let answer = state.looks.reads.ask(who, at, ask).await;
    answer.unwrap_or(Reads::Unsure)
}

/// Call 30 for `person` and a look, or None where no answer comes. It waits for
/// no place among the reads, as there is one of it for each person.
pub(crate) async fn annexes(state: &Arc<State>, person: &Person) -> Option<Arc<Read>> {
    let who = Asker::of(Some(person), None);
    let (own, call) = (Arc::clone(state), sessions::call_for(person));
    let ask = async move {
        let answer = own.inside.annexes_at_once(&call).await;
        views::said(&own, answer).map(Arc::new)
    };
    state.looks.annexes.ask(who, lately(), ask).await.flatten()
}

/// The oldest question whose answer a look of now takes.
fn lately() -> Instant {
    let now = Instant::now();
    now.checked_sub(APART).unwrap_or(now)
}

/// The questions of one kind and when each was asked last.
struct Asked<K, V>(Mutex<HashMap<K, (Instant, Answer<V>)>>);

/// None where the question broke.
type Answer<V> = Shared<BoxFuture<'static, Option<V>>>;

impl<K, V> Default for Asked<K, V> {
    fn default() -> Asked<K, V> {
        Asked(Mutex::default())
    }
}

impl<K: Eq + Hash, V: Clone + Send + Sync + 'static> Asked<K, V> {
    /// The answer to `key` that was asked for at `from` or later, by `ask` when
    /// nobody has. A look that comes late, after a slow answer, takes none from
    /// the beginning of its round ([`lately`]). The question goes on when the
    /// stream that asked has gone, since others may wait for it.
    async fn ask(
        &self,
        key: K,
        from: Instant,
        ask: impl Future<Output = V> + Send + 'static,
    ) -> Option<V> {
        let from = from.max(lately());
        let answer = {
            let mut asked = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            asked.retain(|_, (when, _)| when.elapsed() < EVERY);
            match asked.get(&key) {
                Some((when, answer)) if *when >= from => answer.clone(),
                _ => {
                    let answer = tokio::spawn(ask).map(Result::ok).boxed().shared();
                    asked.insert(key, (Instant::now(), answer.clone()));
                    answer
                }
            }
        };
        answer.await
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    /// Asks `asked` for `key` from now on, and counts the questions.
    async fn one(asked: &Asked<u8, usize>, key: u8, from: Instant, n: &Arc<AtomicUsize>) -> usize {
        let n = Arc::clone(n);
        let ask = async move {
            tokio::time::sleep(Duration::from_millis(100)).await;
            n.fetch_add(1, Ordering::Relaxed) + 1
        };
        asked.ask(key, from, ask).await.expect("an answer")
    }

    #[tokio::test(start_paused = true)]
    async fn who_looks_at_the_same_time_shares_an_answer_and_none_takes_an_older_one() {
        let (asked, n) = (Asked::default(), Arc::default());
        let now = Instant::now();
        let both = tokio::join!(one(&asked, 1, now, &n), one(&asked, 1, now, &n));
        assert_eq!(both, (1, 1));
        // Also when it has come already.
        assert_eq!(one(&asked, 1, now, &n).await, 1);
        assert_eq!(one(&asked, 2, now, &n).await, 2);
        // The next look asks anew.
        assert_eq!(one(&asked, 1, Instant::now(), &n).await, 3);
        // Whoever asked goes, and the other has the answer all the same.
        let next = Instant::now() + Duration::from_millis(1);
        tokio::time::sleep(Duration::from_millis(1)).await;
        let gone = tokio::time::timeout(Duration::from_millis(50), one(&asked, 1, next, &n));
        let (gone, stays) = tokio::join!(gone, one(&asked, 1, next, &n));
        assert!(gone.is_err());
        assert_eq!(stays, 4);
        // Who comes late takes no answer of long ago.
        tokio::time::sleep(APART * 2).await;
        assert_eq!(one(&asked, 1, next, &n).await, 5);
        // Nothing is kept for long.
        tokio::time::sleep(EVERY).await;
        one(&asked, 3, Instant::now(), &n).await;
        assert_eq!(asked.0.lock().expect("no one broke").len(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn the_looks_of_one_asker_are_at_one_moment_and_those_of_others_apart() {
        let looks = Looks::default();
        let who = |n: usize| Asker::of(None, Some(&format!("plant-{n}")));
        let first = looks.ticks(&who(0)).tick().await;
        // A stream that opens later looks at the same moments.
        tokio::time::sleep(Duration::from_millis(12_345)).await;
        let from = Instant::now();
        let mut ticks = looks.ticks(&who(0));
        let later = ticks.tick().await;
        assert!(later > from && later <= from + EVERY);
        assert_eq!((later - first).as_nanos() % EVERY.as_nanos(), 0);
        // And so does one that waited for an answer.
        tokio::time::sleep(Duration::from_millis(7_000)).await;
        ticks.tick().await;
        let after = ticks.tick().await;
        assert_eq!((after - first).as_nanos() % EVERY.as_nanos(), 0);
        let mut at = Vec::new();
        for n in 0..100 {
            let next = looks.ticks(&who(n)).tick().await;
            at.push((next - looks.began).as_millis() % EVERY.as_millis());
        }
        assert!(at.iter().all(|at| *at < APART.as_millis()), "{at:?}");
        at.sort_unstable();
        at.dedup();
        assert!(at.len() > 80, "{at:?}");
    }
}
