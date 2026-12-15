//! The door's key and its signature. The crate's page has the format.

use std::fmt;

use axum::http::HeaderValue;
use ring::{hkdf, hmac};

/// What sets the door's key apart from any other made of an annex's key.
const LABEL: &[u8] = b"door";

/// The key the door signs one annex's requests with. It is never printed.
#[derive(Clone)]
pub struct DoorKey(hmac::Key);

/// An annex key shorter than [`DoorKey::ANNEX_KEY_MIN`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShortKey;

impl DoorKey {
    /// The shortest annex key taken, in bytes, as industry holds its keys to.
    pub const ANNEX_KEY_MIN: usize = 32;

    /// The door key of an annex, from the annex key as its variable spells it.
    pub fn derive(annex_key: &[u8]) -> Result<DoorKey, ShortKey> {
        if annex_key.len() < DoorKey::ANNEX_KEY_MIN {
            return Err(ShortKey);
        }
        let secret = hkdf::Salt::new(hkdf::HKDF_SHA256, &[]).extract(annex_key);
        let okm = secret.expand(&[LABEL], hmac::HMAC_SHA256);
        Ok(DoorKey(
            okm.expect("32 bytes are within HKDF's reach").into(),
        ))
    }

    /// The value of `x-industry-door`. None of the parts holds a line break:
    /// each is part of a request line or a header.
    pub(crate) fn sign(&self, method: &str, target: &str, t: i64, login: &str) -> HeaderValue {
        let text = format!("{method}\n{target}\n{t}\n{login}");
        let tag = hmac::sign(&self.0, text.as_bytes());
        let value = format!("t={t},sig={}", hex(tag.as_ref()));
        let mut value = HeaderValue::from_str(&value).expect("digits and letters");
        value.set_sensitive(true);
        value
    }
}

/// Two keys are the same when they sign the same.
impl PartialEq for DoorKey {
    fn eq(&self, other: &DoorKey) -> bool {
        self.sign("", "", 0, "") == other.sign("", "", 0, "")
    }
}

impl Eq for DoorKey {}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl fmt::Debug for DoorKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DoorKey")
    }
}

impl fmt::Display for ShortKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "an annex key is {} bytes at least",
            DoorKey::ANNEX_KEY_MIN
        )
    }
}

impl std::error::Error for ShortKey {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_signature_is_never_printed() {
        let key = DoorKey::derive(&[b'a'; 32]).expect("a long key");
        let value = key.sign("GET", "/me", 1, "alice");
        assert!(value.is_sensitive());
        assert_eq!(format!("{value:?}"), "Sensitive");
    }
}
