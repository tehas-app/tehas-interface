//! `usage --json` and the lines of `live --json`: see
//! `docs/specs/2026-11-01-token-dashboard.md` and
//! `docs/specs/2026-11-03-live-token-line.md`.
//!
//! This is industry's `wire::usage`, with what its `workshop_sync` makes of
//! an answer for the token panel: [`Usage`], [`read_live`] and the colours'
//! [`Book`]. [`Sent`] is what industry answers of both on `ui.sock`.

use std::collections::BTreeMap;

use chrono::{DateTime, Duration, NaiveDate, NaiveDateTime, Utc};
use serde::{Deserialize, Serialize, Serializer};

// The fields marked `#[serde(default)]` were added after the first answer.
// A 1.0.x gate already sends each of them; the defaults keep the answer
// readable as its version only adds fields.

/// The `person` of a row that is a factory's own, or millwright's.
pub const NO_PERSON: &str = "-";

/// The `person` of the rows that are people's local work in one sum, in an
/// answer for somebody who is not signed in. No person can be called so.
pub const SOMEBODY: &str = "*";

/// The requests and tokens of one factory, pool and model in one span: a
/// projection of the gateway's `Key` and `Total`, which do not derive
/// `Serialize`, so a counter the gateway adds has to be added here too.
/// The names come from the records file and are kept as the file has them:
/// `render` is what makes them safe to print.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Group {
    /// The minute, the hour or the day, UTC.
    pub at: String,
    pub factory: String,
    /// The person whose local work it was, or [`NO_PERSON`] for the
    /// factory's own (spec `2026-11-02-developer-callers.md`, "Totals").
    #[serde(default)]
    pub person: String,
    /// The issue the request worked on, from `X-Tehas-Issue`. `None` for a
    /// person's work,
    /// which names no ticket, and for a record with no header, which is
    /// every line an older gateway wrote.
    pub issue: Option<u64>,
    pub pool: String,
    /// The model, or "-" when the record has none.
    pub model: String,
    pub requests: u64,
    /// Requests whose usage could not be read, kept apart from zero.
    pub unknown: u64,
    pub input: u64,
    pub output: u64,
    pub cached: u64,
    /// Requests whose speed is known: streamed and counted.
    #[serde(default)]
    pub timed: u64,
    /// Those requests' output tokens per second added up, in thousandths,
    /// so a reader can take the mean per request.
    #[serde(default)]
    pub rate_sum: u64,
}

/// Requests open at one moment, as `live.json` said.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Flight {
    pub factory: String,
    #[serde(default)]
    pub person: String,
    pub pool: String,
    pub model: String,
    pub requests: u64,
}

/// The last minutes of one factory, pool and model, added up.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Flow {
    pub factory: String,
    #[serde(default)]
    pub person: String,
    pub pool: String,
    pub model: String,
    pub requests: u64,
    pub unknown: u64,
    pub input: u64,
    pub output: u64,
    pub cached: u64,
    #[serde(default)]
    pub timed: u64,
    #[serde(default)]
    pub rate_sum: u64,
}

/// What one issue's requests spent: the input and output tokens of the
/// factory's own work on it, cached tokens left out because they are input
/// the server did not do again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssueTokens {
    pub input: u64,
    pub output: u64,
}

/// What `usage --json` prints. The workshop is built from this shape on its own:
/// see `docs/specs/2026-11-01-token-dashboard.md`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    pub at: String,
    /// When the gateway last said what was in flight, if that read.
    pub live_at: Option<String>,
    /// Bytes of the records file not yet in the totals.
    pub behind_bytes: u64,
    /// `None` when it is not known, which is not the same as nothing.
    pub in_flight: Option<Vec<Flight>>,
    pub last_5m: Vec<Flow>,
    /// The last 60 whole minutes added up, leaving out the one in progress,
    /// so the total moves once a minute.
    #[serde(default)]
    pub last_60m: Vec<Flow>,
    /// The same minutes as `last_5m` one by one.
    #[serde(default)]
    pub minutes: Vec<Group>,
    pub hours: Vec<Group>,
    pub days: Vec<Group>,
    /// What the one factory the request named spent on each issue it worked
    /// on, over the last eight days, keyed by that factory's name:
    /// `{"acme-web": {"101": {"input": 1200, "output": 300}}}`. There is one
    /// key at the top because `usage_db::answer_at` answers for one factory
    /// only (`gate::parse`), and the key names it: a reader that kept the
    /// whole answer has to say which factory's rows it is taking. An issue
    /// with nothing recorded is no key. A person's work is never in it: their
    /// tokens count toward their project and no ticket.
    #[serde(default)]
    pub by_issue: BTreeMap<String, BTreeMap<u64, IssueTokens>>,
    pub unreadable: u64,
    pub first_error: Option<String>,
}

/// How many seconds a line of `live --json` holds, the last for `end`.
pub const LIVE_SECONDS: usize = 300;

/// One factory, person, pool and model's tokens a second.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecondsRow {
    pub factory: String,
    pub person: String,
    pub pool: String,
    pub model: String,
    pub tokens: Vec<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seconds {
    pub end: String,
    pub rows: Vec<SecondsRow>,
}

/// One line of `live --json`: see `docs/specs/2026-11-03-live-token-line.md`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveLine {
    pub at: String,
    pub live_at: Option<String>,
    /// What is in flight, as in `usage --json`, so the page's count and
    /// rate move every second.
    pub in_flight: Option<Vec<Flight>>,
    /// `None` when it is not known, as for `in_flight`. Always written, so a
    /// line without it is not one.
    #[serde(deserialize_with = "crate::present")]
    pub seconds: Option<Seconds>,
}

/// A line of the gate's `live --json`, or why it is not one: a line that
/// does not read, or a row of the wrong length.
pub fn read_live(line: &str) -> Result<LiveLine, String> {
    let live: LiveLine = serde_json::from_str(line)
        .map_err(|_| "a line of the gate's live stream does not read".to_owned())?;
    whole(live)
}

/// `live`, when its seconds are as many as they must be and end at a time.
fn whole(live: LiveLine) -> Result<LiveLine, String> {
    if let Some(s) = &live.seconds {
        if DateTime::parse_from_rfc3339(&s.end).is_err() {
            return Err("the gate's live line: its end is not a time".to_owned());
        }
        if s.rows.iter().any(|r| r.tokens.len() != LIVE_SECONDS) {
            return Err(format!(
                "the gate's live line: a row is not {LIVE_SECONDS} seconds"
            ));
        }
    }
    Ok(live)
}

/// The body of `GET usage` on `ui.sock`: the gate's answer as it is, and beside
/// it the last line of the gate's `live --json`, so that a page has its graph
/// before the live stream begins, and the colours its models hold. A reader
/// that knows only the answer reads that one.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Sent<'a> {
    #[serde(flatten)]
    pub answer: &'a Answer,
    /// Left out when there is none, or when the last is too old to draw: what
    /// is too old is industry's to say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub live_line: Option<&'a LiveLine>,
    /// Which models of the answer and of the line hold a colour, as a table:
    /// `{"large": 1, "small": 2}`, from 1 to [`SLOTS`]. One that is not in it
    /// is drawn as `other`. No model that is in neither may be named.
    #[serde(serialize_with = "by_model")]
    pub colours: &'a Book,
}

fn by_model<S: Serializer>(book: &Book, to: S) -> Result<S::Ok, S::Error> {
    let held = book.iter().zip(1usize..);
    to.collect_map(held.filter_map(|(model, n)| Some((model.as_ref()?, n))))
}

/// The `live_line` of a body of [`Sent`]. One that does not read is none: the
/// answer beside it still stands.
pub fn sent_line(body: &[u8]) -> Option<LiveLine> {
    #[derive(Deserialize)]
    struct Beside {
        live_line: Option<LiveLine>,
    }
    let beside: Beside = serde_json::from_slice(body).ok()?;
    whole(beside.live_line?).ok()
}

/// The `colours` of a body of [`Sent`], or None where industry sends none that
/// read. A number that is no colour of the page's, or that another model has, is
/// left out: its model is drawn as `other`, never in a wrong colour.
pub fn sent_colours(body: &[u8]) -> Option<Book> {
    #[derive(Deserialize)]
    struct Beside {
        colours: Option<BTreeMap<String, u64>>,
    }
    let beside: Beside = serde_json::from_slice(body).ok()?;
    let mut book = Book::default();
    for (model, n) in beside.colours? {
        let slot = usize::try_from(n).ok().and_then(|n| n.checked_sub(1));
        if let Some(free @ None) = slot.and_then(|at| book.get_mut(at)) {
            *free = Some(model);
        }
    }
    Some(book)
}

/// How many models hold a colour. The theme's stage colours carry no more
/// that can be told apart; see the note on `.m1` in `chat.css`.
pub const SLOTS: usize = 6;

/// The days the token panel draws, counted back from an answer's moment.
pub const USAGE_DAYS: i64 = 30;

/// Which model holds which colour. Kept between reads and restarts: a
/// colour follows its model, not its rank.
pub type Book = [Option<String>; SLOTS];

/// An answer of the gate's `usage --json` that reads, with its moment
/// parsed: the slots are counted back from it. It crosses a process boundary
/// as the answer, and is read again on the other side.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(try_from = "Answer", into = "Answer")]
pub struct Usage {
    pub at: DateTime<Utc>,
    answer: Answer,
}

impl std::ops::Deref for Usage {
    type Target = Answer;

    fn deref(&self) -> &Answer {
        &self.answer
    }
}

impl TryFrom<Answer> for Usage {
    type Error = String;

    fn try_from(answer: Answer) -> Result<Usage, String> {
        Usage::read(answer)
    }
}

impl From<Usage> for Answer {
    fn from(u: Usage) -> Answer {
        u.answer
    }
}

impl Usage {
    /// `answer` as the panel draws it, or why it is not one. An answer whose
    /// times do not read is refused, so a part of it cannot show as nothing.
    pub fn read(answer: Answer) -> Result<Usage, String> {
        let at = DateTime::parse_from_rfc3339(&answer.at)
            .map_err(|_| format!("the gate's usage: {:?} is not a time", answer.at))?
            .with_timezone(&Utc);
        // The slots are counted back from `at`, and that must not panic.
        if at.checked_sub_signed(Duration::days(USAGE_DAYS)).is_none() {
            return Err("the gate's usage has a time out of range".to_owned());
        }
        for r in &answer.hours {
            NaiveDateTime::parse_from_str(&format!("{}:00", r.at), "%Y-%m-%dT%H:%M")
                .map_err(|_| format!("the gate's usage: {:?} is not an hour", r.at))?;
        }
        for r in &answer.minutes {
            NaiveDateTime::parse_from_str(&r.at, "%Y-%m-%dT%H:%M")
                .map_err(|_| format!("the gate's usage: {:?} is not a minute", r.at))?;
        }
        for r in &answer.days {
            NaiveDate::parse_from_str(&r.at, "%Y-%m-%d")
                .map_err(|_| format!("the gate's usage: {:?} is not a day", r.at))?;
        }
        Ok(Usage { at, answer })
    }

    /// The answer as the gate printed it.
    pub fn answer(&self) -> &Answer {
        &self.answer
    }

    /// The answer as one factory may see it: the rows of `factory` only, and
    /// no `first_error`, whose text can come from any line of the records.
    /// The count in `unreadable` stays, and a missing `in_flight` stays
    /// missing, since "not known" is not "none". Done before drawing, so a
    /// mistake there cannot leak a row.
    ///
    /// `by_issue` is narrowed too, down to the one row of `factory`: leaving
    /// the whole map in would keep every other factory's tokens in what a
    /// factory's page is drawn from.
    pub fn narrow(&self, factory: &str) -> Usage {
        let mut a = self.answer.clone();
        if let Some(f) = a.in_flight.as_mut() {
            f.retain(|r| r.factory == factory);
        }
        a.last_5m.retain(|r| r.factory == factory);
        a.last_60m.retain(|r| r.factory == factory);
        for rows in [&mut a.minutes, &mut a.hours, &mut a.days] {
            rows.retain(|r| r.factory == factory);
        }
        a.by_issue.retain(|f, _| f == factory);
        a.first_error = None;
        Usage {
            at: self.at,
            answer: a,
        }
    }
}
