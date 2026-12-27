//! By which rights a page was drawn. What a page shows of all factories comes
//! from a few answers of industry's, each made for the person and marked with a
//! [`Seen`]. The page carries one value for all of them. Its script compares it
//! with the live stream's, and draws the page anew when the two differ.

use tehas_interface_model::Known;
use tehas_interface_model::seen::Seen;

/// What the answers of one page say together.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Rights {
    /// The one value of all of them. None where they differ, since the rights
    /// changed while the page was made, and where there is no answer.
    seen: Option<Seen>,
    waiting: bool,
}

impl Rights {
    /// Of a page with `answers`, None for a read that brought nothing. `known` is
    /// whether the list of the factories itself was among them.
    pub(crate) fn of(known: bool, answers: impl IntoIterator<Item = Option<Seen>>) -> Rights {
        let mut seen: Vec<Seen> = answers.into_iter().flatten().collect();
        seen.dedup();
        let one = seen.len() == 1;
        let waiting = !known || seen.len() > 1 || seen.iter().any(|s| s.waiting);
        Rights {
            seen: seen.pop().filter(|_| one),
            waiting,
        }
    }

    /// Whether something the person may read may be missing on the page.
    pub(crate) fn waiting(&self) -> bool {
        self.waiting
    }

    /// The value the page carries: empty where it has no one value, which is
    /// like none that a stream brings.
    pub(crate) fn value(&self) -> String {
        self.seen.as_ref().map(Seen::to_string).unwrap_or_default()
    }
}

/// An answer with the value it came with, apart.
pub(crate) fn apart<T, S: Into<Option<Seen>>, E>(
    read: Result<(T, S), E>,
) -> (Result<T, E>, Option<Seen>) {
    match read {
        Ok((read, seen)) => (Ok(read), seen.into()),
        Err(e) => (Err(e), None),
    }
}

/// The factories the person of a page may read, as industry names them to them.
#[derive(Clone, Debug, Default)]
pub(crate) struct Readable {
    /// None where industry gave no answer.
    pub(crate) known: Option<Known>,
    pub(crate) seen: Option<Seen>,
}

impl Readable {
    pub(crate) fn has(&self, factory: &str) -> bool {
        let known = self.known.as_ref();
        known.is_some_and(|known| known.factories.contains(factory))
    }

    /// Whether a factory that is not among them may be one of them.
    pub(crate) fn may_miss(&self) -> bool {
        self.known.is_none() || self.waiting()
    }

    /// Whether industry is still finding out what the person may read.
    pub(crate) fn waiting(&self) -> bool {
        self.seen.as_ref().is_some_and(|seen| seen.waiting)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_has_the_one_value_of_its_answers_or_waits() {
        let seen = |value: &str| Seen::read(value);
        let (a, b) = ("whole 00000000000000aa", "whole 00000000000000bb");
        let open = "waiting 00000000000000aa";
        for (known, answers, value, waiting) in [
            (true, vec![seen(a), None, seen(a)], a, false),
            (true, vec![seen(a), seen(b), seen(a)], "", true),
            (true, vec![seen(open), seen(open)], open, true),
            (true, vec![seen(open), seen(a)], "", true),
            (false, vec![None, seen(a)], a, true),
            (false, vec![None, None], "", true),
        ] {
            let rights = Rights::of(known, answers.clone());
            let got = (rights.value(), rights.waiting());
            assert_eq!(got, (value.to_owned(), waiting), "{answers:?}");
        }
    }
}
