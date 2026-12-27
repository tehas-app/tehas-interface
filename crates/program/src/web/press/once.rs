//! One press is one call, also when the browser sends it again. When a
//! connection ends after a press has gone out and before its answer, a browser
//! may repeat the request by itself, and the page's script does not learn of it.
//! So a page gives each press an id, in the header [`PRESS_HEADER`], and a
//! request that comes with an id a second time makes no call: it waits for the
//! answer of the first and is told the same.
//!
//! An id is the mark of this run of the program, which the page got when it was
//! drawn, a `-`, and 32 random hex digits. What an id has done is known only to
//! the run that saw it, so a press with another run's mark is answered that it
//! is not known.
//!
//! An id is held to the sign-in, the address and the body it came with first.
//! It is kept for [`KEPT`] after its answer, at the most [`OF_ONE`] of a person
//! and [`IN_ALL`]; a new one then takes the place of the one answered longest
//! ago. The answers have [`BYTES`] together. An id whose answer went is still an
//! id that was sent: it is answered that it is not known.

use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use axum::http::HeaderMap;
use axum::response::Response;
use bytes::Bytes;
use sha2::{Digest, Sha256};
use tokio::sync::watch;
use tokio::time::Instant;

use tehas_interface_auth::Person;
use tehas_interface_inside::PRESS_HEADER;

const KEPT: Duration = Duration::from_secs(5 * 60);
const OF_ONE: usize = 64;
const IN_ALL: usize = 4096;
const BYTES: usize = 32 << 20;

/// The presses that named an id, of this run of the program.
pub(crate) struct Presses {
    run: String,
    kept: Mutex<HashMap<String, Sent>>,
}

/// One id that was sent.
struct Sent {
    /// Whose it is, as their share is counted.
    whose: String,
    sign_in: [u8; 32],
    what: [u8; 32],
    /// The answer once it is there, and none when it is not kept any more.
    answer: Option<watch::Receiver<Option<Told>>>,
    /// When the press was answered, and how long the answer is.
    ended: Option<(Instant, usize)>,
}

/// What a page was told, to be told again.
#[derive(Clone)]
pub(super) struct Told {
    head: axum::http::response::Parts,
    body: Bytes,
}

/// What the header of a press says.
pub(super) enum Named {
    /// Nothing: a page that gives its presses no id.
    No,
    Id(String),
    /// It is no id.
    Odd,
    /// It is one of another run of the program.
    OtherRun,
}

/// What becomes of a press that names an id.
pub(super) enum Begun {
    /// It goes out, and says here what came of it.
    First(First),
    /// It went out before: this is its answer, once there is one.
    Again(Again),
    /// The id was sent by another sign-in.
    OtherSignIn,
    /// The id was sent to another address or with another body.
    Other,
    /// There is no place for one more.
    Full,
}

pub(super) struct Again(Option<watch::Receiver<Option<Told>>>);

impl Again {
    /// What the first one was told, or none when that is not known.
    pub(super) async fn answer(self) -> Option<Response> {
        let mut answer = self.0?;
        let told = answer.wait_for(Option::is_some).await.ok()?.clone()?;
        Some(Response::from_parts(told.head, told.body.into()))
    }
}

/// The place of a press that goes out. Dropped with nothing said, as when its
/// task ended early, it leaves an id of which no more is known.
pub(super) struct First {
    of: Arc<Presses>,
    id: String,
    tell: watch::Sender<Option<Told>>,
    long: Option<usize>,
}

impl First {
    pub(super) fn told(mut self, head: &axum::http::response::Parts, body: &Bytes) {
        self.long = Some(body.len());
        self.tell.send_replace(Some(Told {
            head: head.clone(),
            body: body.clone(),
        }));
    }
}

impl Drop for First {
    fn drop(&mut self) {
        let mut kept = self.of.kept();
        if let Some(sent) = kept.get_mut(&self.id) {
            sent.ended = Some((Instant::now(), self.long.unwrap_or(0)));
            if self.long.is_none() {
                sent.answer = None;
            }
        }
        let long = |s: &Sent| s.answer.as_ref().and(s.ended).map_or(0, |(_, long)| long);
        while kept.values().map(long).sum::<usize>() > BYTES {
            let answered = kept.values_mut().filter(|s| long(s) > 0);
            let Some(oldest) = answered.min_by_key(|s| s.ended.map(|(at, _)| at)) else {
                return;
            };
            oldest.answer = None;
        }
    }
}

impl Presses {
    pub(crate) fn new() -> Arc<Presses> {
        Arc::new(Presses {
            // Random, and only to be another one than the last run's.
            run: format!("{:016x}", RandomState::new().hash_one(())),
            kept: Mutex::default(),
        })
    }

    /// The mark of this run, for the pages it draws.
    pub(crate) fn run(&self) -> &str {
        &self.run
    }

    pub(super) fn named(&self, headers: &HeaderMap) -> Named {
        if !headers.contains_key(PRESS_HEADER) {
            return Named::No;
        }
        let mut values = headers.get_all(PRESS_HEADER).iter();
        let one = values.next().and_then(|v| v.to_str().ok());
        let hex = |s: &str, long| {
            s.len() == long && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        };
        let read = one.filter(|_| values.next().is_none());
        let read = read.and_then(|id| Some((id, id.split_once('-')?)));
        match read {
            Some((id, (run, rest))) if hex(run, 16) && hex(rest, 32) => {
                if run == self.run {
                    Named::Id(id.to_owned())
                } else {
                    Named::OtherRun
                }
            }
            _ => Named::Odd,
        }
    }

    /// Takes the press `id` of `person` to the address `at` with `body`.
    pub(super) fn begin(
        self: &Arc<Self>,
        id: String,
        person: &Person,
        at: &str,
        body: &[u8],
    ) -> Begun {
        let sign_in = Sha256::digest(person.handle().expose()).into();
        let what = Sha256::new()
            .chain_update((at.len() as u64).to_le_bytes())
            .chain_update(at)
            .chain_update(body)
            .finalize()
            .into();
        let mut kept = self.kept();
        if let Some(sent) = kept.get(&id) {
            return if sent.sign_in != sign_in {
                Begun::OtherSignIn
            } else if sent.what != what {
                Begun::Other
            } else {
                Begun::Again(Again(sent.answer.clone()))
            };
        }
        let whose = person.counted_as();
        let own = |s: &Sent| s.whose == whose;
        if !room(&mut kept, OF_ONE, own) || !room(&mut kept, IN_ALL, |_| true) {
            return Begun::Full;
        }
        let (tell, answer) = watch::channel(None);
        let sent = Sent {
            whose,
            sign_in,
            what,
            answer: Some(answer),
            ended: None,
        };
        kept.insert(id.clone(), sent);
        Begun::First(First {
            of: Arc::clone(self),
            id,
            tell,
            long: None,
        })
    }

    /// Whether a press with `id` went out, whoever asks: one who has signed out
    /// is nobody by then. Only the page that made the id knows it.
    pub(super) fn has_sent(&self, id: &str) -> bool {
        self.kept().contains_key(id)
    }

    /// The ids that are kept now.
    fn kept(&self) -> MutexGuard<'_, HashMap<String, Sent>> {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        kept.retain(|_, s| s.ended.is_none_or(|(at, _)| at.elapsed() < KEPT));
        kept
    }
}

/// Whether there is room for one more of those `of` names, of `max`. The one
/// answered longest ago makes it; one that is under way never does.
fn room(kept: &mut HashMap<String, Sent>, max: usize, of: impl Fn(&Sent) -> bool) -> bool {
    if kept.values().filter(|s| of(s)).count() < max {
        return true;
    }
    let ended = kept.iter().filter(|(_, s)| of(s) && s.ended.is_some());
    let oldest = ended.min_by_key(|(_, s)| s.ended.map(|(at, _)| at));
    let oldest = oldest.map(|(id, _)| id.clone());
    oldest.is_some_and(|id| kept.remove(&id).is_some())
}

#[cfg(test)]
mod tests;
