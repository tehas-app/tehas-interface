//! The program's log of what anybody can bring about, over and over: a line is
//! written once, and for a minute after it the same one is only counted. Then
//! the number goes out in one line. Which lines there are is the program's own
//! choice of words, so the table is as short as they are few.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::runtime::Handle;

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
}
