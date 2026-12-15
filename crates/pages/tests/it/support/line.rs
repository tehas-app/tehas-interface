//! What industry does between the status and the landing page's line panel:
//! [`stale`], [`rows`] and what they call are the lines of its
//! `crates/queue/src/line.rs`, [`columns`] of its
//! `crates/workshop/src/record.rs`, and [`line_rows`] is the head and the
//! problem cells that file's `panel` worked out as it drew. The logic is the
//! queue's and stays in industry (the plan's section 2); the copy here lets
//! the moved tests start from a status, as they did there.

use interface_model::LineRows;
use interface_model::line::{Queue, Record};
use interface_model::status::View;

/// Whether `r` is too old at `now` to stand for the line.
pub fn stale(r: &Record, now: i64) -> bool {
    now - r.at > r.fresh_for
}

/// A span of seconds as a person reads it.
pub fn span(seconds: i64) -> String {
    let s = seconds.max(0);
    match s {
        0..=119 => format!("{s} s"),
        120..=7199 => format!("{} min", s / 60),
        7200..=172_799 => format!("{} h", s / 3600),
        _ => format!("{} days", s / 86_400),
    }
}

fn tokens(n: u64) -> String {
    if n >= 1000 {
        format!("{}k", n / 1000)
    } else {
        n.to_string()
    }
}

/// One factory's column, or why it has none.
pub type Column = (String, Result<Record, String>);

fn queued(r: &Record, f: impl Fn(&Queue) -> String) -> String {
    r.queue.as_ref().map_or_else(|| "not read".to_owned(), f)
}

/// One row's cell of a record at a time.
type Cell = fn(&Record, i64) -> String;

const CELLS: [(&str, Cell); 13] = [
    ("Recorded", |r, now| {
        let age = format!("{} ago", span(now - r.at));
        if stale(r, now) {
            format!("{age}, stale")
        } else {
            age
        }
    }),
    ("Slots allowed", |r, _| {
        queued(r, |q| {
            q.slots.allowed.map_or_else(
                || "not decided".to_owned(),
                |a| format!("{a} of {}", q.slots.lanes),
            )
        })
    }),
    ("Slots busy", |r, _| queued(r, |q| q.slots.busy.to_string())),
    ("CanStart", |r, _| {
        queued(r, |q| q.counts.can_start.to_string())
    }),
    ("NeedsApproval", |r, _| {
        queued(r, |q| q.counts.needs_approval.to_string())
    }),
    ("Oldest NeedsApproval", |r, _| {
        queued(r, |q| {
            q.oldest_approval.map_or_else(|| "none".to_owned(), span)
        })
    }),
    ("Waits", |r, _| queued(r, |q| q.counts.waits.to_string())),
    ("Stuck", |r, _| queued(r, |q| q.counts.stuck.to_string())),
    ("Running", |r, _| {
        queued(r, |q| q.counts.running.to_string())
    }),
    ("Queue read", |r, now| {
        queued(r, |q| format!("{} ago", span(now - q.read_at)))
    }),
    ("Shift", |r, _| match &r.shift {
        None => "none up".to_owned(),
        Some(s) => format!(
            "{} min, context {} at start, peak {}",
            s.minutes,
            s.start_context
                .map_or_else(|| "not settled".to_owned(), tokens),
            tokens(s.peak)
        ),
    }),
    ("Last shift ended on", |r, _| {
        r.shift
            .as_ref()
            .and_then(|s| s.last_end.clone())
            .unwrap_or_else(|| "not seen".to_owned())
    }),
    ("Guard holds", |r, _| {
        r.holds.as_ref().map_or_else(
            || "not counted".to_owned(),
            |h| format!("{} on {}", h.count, h.day),
        )
    }),
];

/// The table's rows, each a label and one cell per column, at `now`. The
/// first row says how old each record is, and a stale one says so.
pub fn rows(columns: &[Column], now: i64) -> Vec<(&'static str, Vec<String>)> {
    CELLS
        .iter()
        .map(|(label, cell)| {
            let row = columns
                .iter()
                .map(|(_, r)| match r {
                    Ok(r) => cell(r, now),
                    Err(why) => format!("no record: {why}"),
                })
                .collect();
            (*label, row)
        })
        .collect()
}

/// The columns the status carries in `lines`: each factory with its record,
/// or why it has none.
pub fn columns(status: &View) -> Vec<Column> {
    status
        .lines
        .iter()
        .map(|l| {
            let record = match (&l.record, &l.problem) {
                (_, Some(why)) => Err(why.clone()),
                (Some(r), None) => Ok(r.clone()),
                (None, None) => Err("it has no record".to_owned()),
            };
            (l.factory.clone(), record)
        })
        .collect()
}

/// The table of `status` at `now`, as the page takes it.
pub fn line_rows(status: &View, now: i64) -> LineRows {
    let columns = columns(status);
    let stale_count = columns
        .iter()
        .filter(|(_, r)| r.as_ref().is_ok_and(|r| stale(r, now)))
        .count();
    let missing = columns.iter().filter(|(_, r)| r.is_err()).count();
    let head = match (stale_count, missing) {
        (0, 0) => "as of each factory's last pass".to_owned(),
        (s, m) => format!("{s} stale, {m} missing"),
    };
    let rows = rows(&columns, now)
        .into_iter()
        .map(|(label, cells)| {
            let cells = cells
                .into_iter()
                .zip(&columns)
                .map(|(c, (_, r))| {
                    let problem = match r {
                        Err(_) => true,
                        Ok(r) => label == "Recorded" && stale(r, now),
                    };
                    (c, problem)
                })
                .collect();
            (label.to_owned(), cells)
        })
        .collect();
    LineRows {
        head,
        columns: columns.into_iter().map(|(name, _)| name).collect(),
        rows,
    }
}
