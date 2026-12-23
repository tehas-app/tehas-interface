//! A sign-in under way, held by the browser it began in and not by this
//! program. The state that goes to the provider or to the landing site, and
//! the cookie that stays with the browser, each carry a mark that only this
//! run of the program can make. So nothing is kept for a sign-in that nobody
//! finishes, however many are started, and none is dropped for another.
//!
//! - The state is 64 hex digits: when it was made, a part of a random id, and
//!   the mark of the two with the site and the [`Kind`].
//! - Whether it is too old is read from the state, never from the cookie's age.
//! - The cookie's value is the mark of that state with the path to go back to,
//!   and the path. Who has seen the state alone cannot make it.
//!
//! The key is random, made at the first use and kept in memory alone. A
//! restart ends the sign-ins under way, as it signs everyone out.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::hmac;
use ring::rand::SystemRandom;
use sha2::{Digest, Sha256};

use crate::auth::{STATE_TTL, STATES_MAX, lock};
use crate::secrets::{hex, same};

/// The bytes of a state before its mark: five of the time, the rest random.
const HEAD: usize = 16;
/// The bytes of the time.
const AT: usize = 5;

/// What a state was made for. One is never taken for the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A sign-in at the provider.
    Provider,
    /// A hand-off from the landing site.
    HandOff,
}

impl Kind {
    fn name(self) -> &'static [u8] {
        match self {
            Kind::Provider => b"provider",
            Kind::HandOff => b"hand-off",
        }
    }
}

/// The marks of one run, and the states that were used up.
#[derive(Default)]
pub(crate) struct Marks {
    key: OnceLock<hmac::Key>,
    /// Each state that was used, with when, until it is too old anyway.
    used: Mutex<HashMap<String, i64>>,
}

impl Marks {
    fn key(&self) -> Result<&hmac::Key, String> {
        if let Some(key) = self.key.get() {
            return Ok(key);
        }
        let key = hmac::Key::generate(hmac::HMAC_SHA256, &SystemRandom::new())
            .map_err(|_| "the system random source failed".to_owned())?;
        Ok(self.key.get_or_init(|| key))
    }

    /// The mark of `parts`, each told from the next by its length. The first
    /// says what is marked, so no mark stands for a thing of another kind.
    fn mark(&self, parts: &[&[u8]]) -> Result<hmac::Tag, String> {
        let mut c = hmac::Context::with_key(self.key()?);
        for part in parts {
            c.update(&(part.len() as u64).to_be_bytes());
            c.update(part);
        }
        Ok(c.sign())
    }

    fn state_of(&self, kind: Kind, site: &str, head: &[u8]) -> Result<String, String> {
        let mark = self.mark(&[
            b"tehas-interface sign-in state",
            kind.name(),
            site.as_bytes(),
            head,
        ])?;
        Ok(hex(&[head, &mark.as_ref()[..32 - HEAD]].concat()))
    }

    /// A new state for `site`, made from the random `id`.
    pub(crate) fn state(
        &self,
        kind: Kind,
        site: &str,
        id: &str,
        now: i64,
    ) -> Result<String, String> {
        let mut head = [0u8; HEAD];
        head[..AT].copy_from_slice(&now.to_be_bytes()[8 - AT..]);
        head[AT..].copy_from_slice(&Sha256::digest(id.as_bytes())[..HEAD - AT]);
        self.state_of(kind, site, &head)
    }

    /// Whether `state` is one this run made for `site`, in the last
    /// [`STATE_TTL`] seconds. It may have been used.
    pub(crate) fn is_ours(&self, kind: Kind, site: &str, state: &str, now: i64) -> bool {
        let Some(head) = head_of(state) else {
            return false;
        };
        let mut at = [0u8; 8];
        at[8 - AT..].copy_from_slice(&head[..AT]);
        let ours = self.state_of(kind, site, &head);
        ours.is_ok_and(|s| same(s.as_bytes(), state.as_bytes()))
            && now - i64::from_be_bytes(at) <= STATE_TTL
    }

    /// The value of the cookie for the browser `state` was made for, who will
    /// come back to `path`.
    pub(crate) fn cookie(&self, site: &str, state: &str, path: &str) -> Result<String, String> {
        let mark = self.mark(&[
            b"tehas-interface sign-in browser",
            site.as_bytes(),
            state.as_bytes(),
            path.as_bytes(),
        ])?;
        let path = URL_SAFE_NO_PAD.encode(path);
        Ok(format!("{}.{path}", hex(mark.as_ref())))
    }

    /// The path in `cookie`, when it is the one made with `state` on `site`.
    pub(crate) fn path(&self, site: &str, state: &str, cookie: &str) -> Option<String> {
        let (_, path) = cookie.split_once('.')?;
        let path = String::from_utf8(URL_SAFE_NO_PAD.decode(path).ok()?).ok()?;
        let ours = self.cookie(site, state, &path).ok()?;
        same(ours.as_bytes(), cookie.as_bytes()).then_some(path)
    }

    pub(crate) fn is_used(&self, state: &str) -> bool {
        lock(&self.used).contains_key(state)
    }

    /// Uses `state` up, one that is ours. False when it was used before. It
    /// takes the state's cookie or a signed-in person, and whoever starts a
    /// sign-in has its state and cookie. So anybody can use up more than
    /// [`STATES_MAX`], and the oldest is then forgotten: with its cookie and
    /// within its time it is good again. The provider's code and the hand-off's
    /// are good once whatever is forgotten here.
    pub(crate) fn use_up(&self, state: &str, now: i64) -> bool {
        let mut used = lock(&self.used);
        used.retain(|_, at| now - *at <= STATE_TTL);
        if used.contains_key(state) {
            return false;
        }
        if used.len() >= STATES_MAX {
            let oldest = used.iter().min_by_key(|(_, at)| **at);
            if let Some(oldest) = oldest.map(|(k, _)| k.clone()) {
                used.remove(&oldest);
            }
        }
        used.insert(state.to_owned(), now);
        true
    }
}

/// The part of a state before its mark, when it has a state's shape.
fn head_of(state: &str) -> Option<[u8; HEAD]> {
    let plain = |b: u8| matches!(b, b'0'..=b'9' | b'a'..=b'f');
    if state.len() != 64 || !state.bytes().all(plain) {
        return None;
    }
    let mut head = [0u8; HEAD];
    for (i, b) in head.iter_mut().enumerate() {
        *b = u8::from_str_radix(state.get(2 * i..2 * i + 2)?, 16).ok()?;
    }
    Some(head)
}
