//! What an answer is made of when it speaks of all factories (2 to 6, 8, 9 and
//! 30): industry gives a person what they may read and nothing else, and says
//! beside it which reading of their rights that was.

use std::fmt;

use serde::{Deserialize, Serialize};

/// The event of the live stream of all factories that says the same, with a
/// [`SeenData`]: first of all, and whenever it changes.
pub const SEEN_EVENT: &str = "seen";

/// The rights an answer was made by. Two answers with one [`Seen`] were made for
/// the same factories. It names none, and tells nothing of others: neither which
/// nor how many nor that there are any.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Seen {
    /// Whether industry is still asking if the person may read some factory, so
    /// that something may be missing for now.
    pub waiting: bool,
    mark: String,
}

/// The data of a [`SEEN_EVENT`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeenData {
    pub seen: Seen,
}

const WHOLE: &str = "whole";
const WAITING: &str = "waiting";

impl Seen {
    /// What `value`, the header's of the answer, says: a word, a space, and 16 lowercase hex
    /// digits. None for anything else.
    pub fn read(value: &str) -> Option<Seen> {
        let (word, mark) = value.split_once(' ')?;
        let waiting = match word {
            WHOLE => false,
            WAITING => true,
            _ => return None,
        };
        let hex = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
        let whole = mark.len() == 16 && mark.bytes().all(hex);
        whole.then(|| Seen {
            waiting,
            mark: mark.to_owned(),
        })
    }
}

impl fmt::Display for Seen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let word = if self.waiting { WAITING } else { WHOLE };
        write!(f, "{word} {}", self.mark)
    }
}

impl TryFrom<String> for Seen {
    type Error = &'static str;

    fn try_from(value: String) -> Result<Seen, &'static str> {
        Seen::read(&value).ok_or("not a word and a mark")
    }
}

impl From<Seen> for String {
    fn from(seen: Seen) -> String {
        seen.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_word_and_a_mark_read() {
        for (value, waiting) in [
            ("whole 3f2a9c01d4e5b677", false),
            ("waiting 3f2a9c01d4e5b677", true),
        ] {
            let seen = Seen::read(value).expect(value);
            assert_eq!(seen.waiting, waiting);
            assert_eq!(seen.to_string(), value);
            let data = SeenData { seen };
            let json = format!(r#"{{"seen":"{value}"}}"#);
            assert_eq!(serde_json::to_string(&data).unwrap(), json);
            assert_eq!(serde_json::from_str::<SeenData>(&json).unwrap(), data);
        }
        for value in [
            "",
            "whole",
            "whole ",
            "3f2a9c01d4e5b677",
            "Whole 3f2a9c01d4e5b677",
            "whole  3f2a9c01d4e5b677",
            "whole 3f2a9c01d4e5b677 ",
            "whole 3F2A9C01D4E5B677",
            "whole 3f2a9c01d4e5b67",
            "whole 3f2a9c01d4e5b6777",
            "whole 3f2a9c01d4e5b67g",
            "none 3f2a9c01d4e5b677",
        ] {
            assert_eq!(Seen::read(value), None, "{value:?}");
        }
    }
}
