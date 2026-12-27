//! The program's log of what anybody can bring about, over and over: a line is
//! written once, and for a minute after it the same one is only counted. Then
//! the number goes out in one line. Which lines there are is the program's own
//! choice of words, so the table is as short as they are few.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::runtime::Handle;
use tokio::time::Instant;

/// How long the same line is counted and not written.
const EVERY: Duration = Duration::from_secs(60);

#[derive(Clone)]
pub(crate) struct Lines(Arc<Inner>);

struct Inner {
    write: Box<dyn Fn(&str) + Send + Sync>,
    /// How often each line written in the last minute came again.
    held: Mutex<HashMap<String, u64>>,
}

impl Default for Lines {
    /// The lines of the program's log.
    fn default() -> Lines {
        Lines::to(|line| eprintln!("industry-interface: {line}"))
    }
}

impl Lines {
    pub(crate) fn to(write: impl Fn(&str) + Send + Sync + 'static) -> Lines {
        Lines(Arc::new(Inner {
            write: Box::new(write),
            held: Mutex::default(),
        }))
    }

    pub(crate) fn say(&self, line: &str) {
        // With no runtime nobody would say the number.
        let Ok(runtime) = Handle::try_current() else {
            return (self.0.write)(line);
        };
        {
            let mut held = self.0.held.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(n) = held.get_mut(line) {
                *n += 1;
                return;
            }
            held.insert(line.to_owned(), 0);
        }
        (self.0.write)(line);
        let (inner, line) = (Arc::clone(&self.0), line.to_owned());
        runtime.spawn(async move {
            tokio::time::sleep(EVERY).await;
            let held = {
                let mut held = inner.held.lock().unwrap_or_else(PoisonError::into_inner);
                held.remove(&line).unwrap_or_default()
            };
            if held > 0 {
                (inner.write)(&format!("{line} ({held} more in the last minute)"));
            }
        });
    }
}

/// How many names a visitor chose the log may name in one [`HOUR`]. Each is one
/// line of less than 600 bytes, so a day has 384 of them at the most, or 400
/// where the first hour began the day before: less than 250 KB, whoever asks
/// for however many names.
const NAMES: usize = 16;

/// How much of such a name it shows.
const NAME_MAX: usize = 100;

/// After it the names are counted from none again, so a stranger who brings
/// [`NAMES`] of them hides the next one for no longer.
const HOUR: Duration = Duration::from_secs(3600);

/// The names the log has said in this hour that a visitor chose: each once, and a
/// few in all, so nobody fills the log with them.
#[derive(Default)]
pub(crate) struct Names(Mutex<Option<(Instant, BTreeSet<String>)>>);

impl Names {
    /// `name` as the log says it, cut and in quotes on one line, unless it was
    /// said already or there were enough. The last one is said to be the last.
    pub(crate) fn new_one(&self, name: &str) -> Option<String> {
        let cut: String = name.chars().take(NAME_MAX).collect();
        let name = format!("{:?}", cut.to_ascii_lowercase());
        let mut hour = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        hour.take_if(|(began, _)| began.elapsed() >= HOUR);
        let (_, said) = hour.get_or_insert_with(|| (Instant::now(), BTreeSet::new()));
        if said.len() == NAMES || !said.insert(name.clone()) {
            return None;
        }
        let last = if said.len() == NAMES {
            " (the last name said in this hour)"
        } else {
            ""
        };
        Some(name + last)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn the_same_line_is_written_once_a_minute_and_then_counted() {
        let written = Arc::new(Mutex::new(Vec::new()));
        let lines = {
            let written = Arc::clone(&written);
            Lines::to(move |line| written.lock().unwrap().push(line.to_owned()))
        };
        let taken = || std::mem::take(&mut *written.lock().unwrap());
        for _ in 0..1500 {
            lines.say("one");
        }
        lines.say("another");
        assert_eq!(taken(), ["one", "another"]);
        tokio::time::sleep(EVERY + Duration::from_secs(1)).await;
        // One that came once has nothing more to say.
        assert_eq!(taken(), ["one (1499 more in the last minute)"]);
        lines.say("one");
        assert_eq!(taken(), ["one"]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_visitor_s_names_are_few_in_an_hour_short_and_on_one_line() {
        let names = Names::default();
        let long = "a".repeat(5000);
        let said = names.new_one(&long).expect("a new one");
        assert_eq!(said, format!("\"{}\"", "a".repeat(100)));
        assert_eq!(names.new_one(&long), None, "once");
        assert_eq!(
            names.new_one("B\n\u{1b}[2J\"").expect("new"),
            r#""b\n\u{1b}[2j\"""#
        );
        let more: Vec<_> = (0..1000)
            .filter_map(|n| names.new_one(&format!("n{n}.example")))
            .collect();
        assert_eq!(more.len(), 14, "{more:?}");
        assert_eq!(
            more[13],
            "\"n13.example\" (the last name said in this hour)"
        );
        assert!(!more[12].contains("last"));
        tokio::time::sleep(HOUR - Duration::from_secs(1)).await;
        assert_eq!(names.new_one("later.example"), None);
        tokio::time::sleep(Duration::from_secs(1)).await;
        for name in ["later.example", "n13.example"] {
            assert_eq!(names.new_one(name), Some(format!("{name:?}")));
        }
    }
}
