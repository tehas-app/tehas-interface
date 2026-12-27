//! What the program and industry say to each other to sign a person in and
//! out: the bodies of the calls 25 to 29 on `ui.sock` (the design's 2.4 and
//! 3). Industry holds the person's token at the provider. No type here has a
//! place for one.
//!
//! What lets its holder act, or finish a sign-in, is a [`Secret`]. The text
//! of a serde error may repeat what was read, so whoever reads one of these
//! types says in words of its own that it did not read.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize};

/// A value that is never printed: `Debug` shows `Secret(..)`, and there is no
/// `Display`. It is written as plain text where it crosses `ui.sock`, which is
/// what sets it apart from the sign-in crate's type of this name.
#[derive(Clone, Serialize)]
#[serde(transparent)]
pub struct Secret(String);

impl Secret {
    /// Holds `value`.
    pub fn new(value: impl Into<String>) -> Secret {
        Secret(value.into())
    }

    /// The value, for the place that sends it or looks it up.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(..)")
    }
}

impl<'de> Deserialize<'de> for Secret {
    /// serde's own error names the value it met, so it is not passed on.
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Secret, D::Error> {
        String::deserialize(d)
            .map(Secret)
            .map_err(|_| serde::de::Error::custom("a secret that is no text"))
    }
}

/// 25 asks: the provider's address for a sign-in that starts on `site`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LinkAsk {
    /// The whole origin of the site the person is on, as in
    /// [`Origin::origin`](crate::hello::Origin::origin).
    pub site: String,
    /// What the provider sends back with its code.
    pub state: Secret,
}

/// 25 answers.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Link {
    /// Where the browser goes. The state is in it.
    pub url: Secret,
}

/// 26 asks: the person the provider signed in, for the code it sent.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExchangeAsk {
    /// The site the code came to, as in [`LinkAsk::site`].
    pub site: String,
    pub code: Secret,
}

/// 26 answers. The first three fields are there, and [`Exchanged::account`] may be.
/// A field more is refused, not passed over: it could be the person's token.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exchanged {
    pub login: String,
    /// What industry knows the person by from now on: 64 lower-case hex
    /// digits.
    pub handle: Secret,
    /// When the person's sign-in ends at the provider, in seconds since 1970.
    /// `null` when the provider names no end.
    #[serde(deserialize_with = "Option::deserialize")]
    pub ends_at: Option<i64>,
    /// The person's account at the provider, by the text that stays the same when
    /// their login changes. It is a text or it is not there: never `null`, and
    /// never empty.
    #[serde(
        default,
        deserialize_with = "named",
        skip_serializing_if = "Option::is_none"
    )]
    pub account: Option<String>,
}

/// A field that is a text where it is there.
fn named<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    String::deserialize(d).map(Some)
}

/// 27 answers: whether the person, or anybody at all when the call names
/// none, may read the factory's repository. A field more is refused: a word
/// with a condition beside it would be taken for the plain one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadsAnswer {
    pub reads: ReadsWord,
}

/// The four words of 27, spelled `yes`, `no`, `none` and `unsure`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "&'static str")]
pub enum ReadsWord {
    Yes,
    No,
    /// There is no factory of this name. Only a call that names a person hears
    /// it: nobody hears `no`, as for a factory that is not theirs to read.
    NoFactory,
    /// Industry could not find out.
    Unsure,
}

impl From<ReadsWord> for &'static str {
    fn from(word: ReadsWord) -> &'static str {
        match word {
            ReadsWord::Yes => "yes",
            ReadsWord::No => "no",
            ReadsWord::NoFactory => "none",
            ReadsWord::Unsure => "unsure",
        }
    }
}

impl TryFrom<String> for ReadsWord {
    type Error = &'static str;

    fn try_from(word: String) -> Result<ReadsWord, &'static str> {
        use ReadsWord::{No, NoFactory, Unsure, Yes};
        [Yes, No, NoFactory, Unsure]
            .into_iter()
            .find(|w| <&str>::from(*w) == word)
            .ok_or("not one of the four words")
    }
}

/// 29 asks: a one-use code for the page of an annex that the person has open.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FrameAsk {
    /// The annex's whole origin.
    pub origin: String,
    /// The SHA-256 of the verifier the annex's page keeps, in base64url with
    /// no padding: 43 characters.
    pub challenge: Secret,
}

/// 29 answers.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FrameCode {
    /// 64 lower-case hex digits, good once.
    pub code: Secret,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_type_prints_a_secret() {
        let s = || Secret::new("hush-1");
        let site = || "https://industry.example.org".to_owned();
        let login = "person-1".to_owned();
        let printed = [
            format!("{:?}", s()),
            format!(
                "{:?}",
                LinkAsk {
                    site: site(),
                    state: s()
                }
            ),
            format!("{:?}", Link { url: s() }),
            format!(
                "{:?}",
                ExchangeAsk {
                    site: site(),
                    code: s()
                }
            ),
            format!(
                "{:?}",
                Exchanged {
                    login,
                    handle: s(),
                    ends_at: None,
                    account: None
                }
            ),
            format!(
                "{:?}",
                FrameAsk {
                    origin: site(),
                    challenge: s()
                }
            ),
            format!("{:?}", FrameCode { code: s() }),
        ];
        for text in printed {
            assert!(text.contains("Secret(..)"), "{text}");
            assert!(!text.contains("hush"), "{text}");
        }
        let e = serde_json::from_str::<FrameCode>(r#"{"code":4711}"#).expect_err("no text");
        assert!(!e.to_string().contains("4711"), "{e}");
    }

    #[test]
    fn the_end_of_a_sign_in_is_named_or_null() {
        let read = |end: &str| {
            let text = format!(r#"{{"login":"person-1","handle":"h"{end}}}"#);
            serde_json::from_str::<Exchanged>(&text).map(|who| who.ends_at)
        };
        assert_eq!(
            read(r#","ends_at":1800000000"#).ok(),
            Some(Some(1_800_000_000))
        );
        assert_eq!(read(r#","ends_at":null"#).ok(), Some(None));
        for odd in ["", r#","ends_at":"1800000000""#, r#","ends_at":1.5"#] {
            assert!(read(odd).is_err(), "{odd}");
        }
    }

    #[test]
    fn an_account_is_a_text_or_is_not_there() {
        for (more, account) in [("", None), (r#","account":"4711""#, Some("4711"))] {
            let text = format!(r#"{{"login":"person-1","handle":"h","ends_at":null{more}}}"#);
            let who: Exchanged = serde_json::from_str(&text).expect("reads");
            assert_eq!(who.account.as_deref(), account);
            assert_eq!(serde_json::to_string(&who).expect("writes"), text);
        }
        for odd in [r#""account":null"#, r#""account":4711"#, r#""number":"1""#] {
            let text = format!(r#"{{"login":"person-1","handle":"h","ends_at":null,{odd}}}"#);
            assert!(serde_json::from_str::<Exchanged>(&text).is_err(), "{odd}");
        }
    }

    #[test]
    fn the_four_words_are_exact() {
        for (reads, text) in [
            (ReadsWord::Yes, r#"{"reads":"yes"}"#),
            (ReadsWord::No, r#"{"reads":"no"}"#),
            (ReadsWord::NoFactory, r#"{"reads":"none"}"#),
            (ReadsWord::Unsure, r#"{"reads":"unsure"}"#),
        ] {
            let answer = ReadsAnswer { reads };
            assert_eq!(serde_json::to_string(&answer).expect("writes"), text);
            let read: ReadsAnswer = serde_json::from_str(text).expect("reads");
            assert_eq!(read, answer);
        }
        for odd in [
            r#""Yes""#,
            r#""yes ""#,
            r#"{"yes":null}"#,
            "true",
            "null",
            "1",
        ] {
            let text = format!(r#"{{"reads":{odd}}}"#);
            assert!(
                serde_json::from_str::<ReadsAnswer>(&text).is_err(),
                "{text}"
            );
        }
    }
}
