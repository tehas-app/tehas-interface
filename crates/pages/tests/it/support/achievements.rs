//! What industry does between GitHub's closed issues, a factory's history and
//! the Achievements panel: [`cards`] and what it calls are the lines of its
//! `crates/workshop-sync/src/achievements.rs`, [`Kept`], [`Closed`] and
//! [`Lines`] of its `achievements_kept.rs`, cut to what the panel's tests
//! use. The rule is industry's and stays there (the plan's section 2); the
//! copy here lets the moved tests start from the reads, as they did there.
//! [`WorkItem`] and [`Cycle`] stand in for the ports' ticket and
//! `factory_api`'s line, with the fields the rule reads, and [`Kept::read`]
//! is what industry's conversion to the page's model does.
//!
//! The stand-ins read less than industry does: parts come from `subIssues`
//! alone, every merged change counts, and an outcome that is not a string
//! reads as none. No test here reaches those cases.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, Utc};
use interface_model::achievements::{self as model, Card, Cards, Head, Mark, Tokens};
use serde_json::Value;

/// A closed ticket, as industry's board reads it.
#[derive(Clone)]
pub struct WorkItem {
    number: u64,
    title: String,
    text: String,
    /// When it was closed as completed.
    done: Option<i64>,
    epic: bool,
    parts: Vec<u64>,
    /// The sides of each merged change that closed it.
    merged: Vec<(u32, u32)>,
}

/// `issues` as GitHub gave them, read as the board reads them.
pub fn closed_items(issues: &[Value]) -> Vec<WorkItem> {
    let nodes = |v: &Value| v["nodes"].as_array().cloned().unwrap_or_default();
    let side = |v: &Value| u32::try_from(v.as_u64().unwrap_or(0)).unwrap_or(u32::MAX);
    issues
        .iter()
        .map(|v| {
            let parts: Vec<u64> = nodes(&v["subIssues"])
                .iter()
                .filter_map(|p| p["number"].as_u64())
                .collect();
            WorkItem {
                number: v["number"].as_u64().unwrap(),
                title: v["title"].as_str().unwrap_or("").to_owned(),
                text: v["body"].as_str().unwrap_or("").to_owned(),
                done: (v["state"] == "CLOSED" && v["stateReason"] != "NOT_PLANNED")
                    .then(|| v["closedAt"].as_str().and_then(time))
                    .flatten(),
                epic: !parts.is_empty() || nodes(&v["labels"]).iter().any(|l| l["name"] == "epic"),
                parts,
                merged: nodes(&v["closedByPullRequestsReferences"])
                    .iter()
                    .filter(|p| p["mergedAt"].is_string())
                    .map(|p| (side(&p["additions"]), side(&p["deletions"])))
                    .collect(),
            }
        })
        .collect()
}

/// `issues` by factory, read as [`closed_items`] reads them.
pub fn closed_by(issues: &BTreeMap<String, Vec<Value>>) -> BTreeMap<String, Vec<WorkItem>> {
    issues
        .iter()
        .map(|(f, v)| (f.clone(), closed_items(v)))
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CycleKind {
    Work,
    Plan,
}

/// One line of `tehas history --json`.
#[derive(Clone)]
pub struct Cycle {
    kind: CycleKind,
    issue: u64,
    started: Option<DateTime<Utc>>,
    ended: Option<DateTime<Utc>>,
    outcome: Option<String>,
    parked: Option<bool>,
    park_reason: Option<String>,
    failure_kind: Option<String>,
}

impl Cycle {
    /// `line` as a cycle or a planning turn, `None` for any other kind.
    fn of(line: &Value) -> Option<Cycle> {
        let word = |key: &str| line[key].as_str().map(str::to_owned);
        let moment = |key: &str| line[key].as_str().and_then(|t| t.parse().ok());
        Some(Cycle {
            kind: match line["kind"].as_str()? {
                "work" => CycleKind::Work,
                "plan" => CycleKind::Plan,
                _ => return None,
            },
            issue: line["issue"].as_u64()?,
            started: moment("started"),
            ended: moment("ended"),
            outcome: word("outcome"),
            parked: line["parked"].as_bool(),
            park_reason: word("parkReason"),
            failure_kind: word("failureKind"),
        })
    }
}

/// The closed issues of one factory, with the read that failed last when the
/// read did fail.
#[derive(Clone)]
pub struct Closed {
    failed: Option<(String, i64)>,
}

impl Closed {
    /// The issues of a read that worked, asked for at `since`: the page's
    /// model keeps neither.
    pub fn read(_issues: Vec<WorkItem>, _since: i64) -> Closed {
        Closed { failed: None }
    }
}

/// One factory's history lines, with the read that failed last when the read
/// did fail.
#[derive(Clone)]
pub struct Lines {
    lines: Vec<Cycle>,
    unreadable: usize,
    failed: Option<(String, i64)>,
}

/// The gate's history of `lines`, lines of tehas history as the gate prints
/// them, kept as a pass keeps it (`Lines::of`). A line that does not read as
/// a cycle is counted, as gate-client counts it.
pub fn history_lines(lines: Vec<Value>, _none: bool) -> Lines {
    let all = lines.len();
    let lines: Vec<Cycle> = lines.iter().filter_map(Cycle::of).collect();
    Lines {
        unreadable: all - lines.len(),
        lines,
        failed: None,
    }
}

/// What industry keeps of each factory's reads.
#[derive(Clone, Default)]
pub struct Kept {
    pub factories: BTreeMap<String, Factory>,
    pub history_off: bool,
}

#[derive(Clone, Default)]
pub struct Factory {
    pub closed: Option<Closed>,
    pub closed_at: Option<i64>,
    pub history: Option<Lines>,
    pub history_at: Option<i64>,
}

impl Kept {
    /// `factory`'s closed issues, read at `closed_at`, replacing the last
    /// read and its failure.
    pub fn set_closed(&mut self, factory: &str, closed: Closed, closed_at: i64) {
        let f = self.factories.entry(factory.to_owned()).or_default();
        f.closed = Some(closed);
        f.closed_at = Some(closed_at);
    }

    /// The closed-issue read of `factory` failed: the last good read stays,
    /// with why and when.
    pub fn closed_failed(&mut self, factory: &str, why: String, at: i64) {
        let f = self.factories.entry(factory.to_owned()).or_default();
        f.closed = Some(Closed {
            failed: Some((why, at)),
        });
        if f.closed_at.is_none() {
            f.closed_at = Some(at);
        }
    }

    /// `factory`'s history lines, as the gate printed them at `history_at`.
    pub fn set_history(&mut self, factory: &str, lines: Lines, history_at: i64) {
        let f = self.factories.entry(factory.to_owned()).or_default();
        f.history = Some(lines);
        f.history_at = Some(history_at);
    }

    /// The history read of `factory` failed: the last good read stays, with
    /// why and when.
    pub fn history_failed(&mut self, factory: &str, why: String, at: i64) {
        let f = self.factories.entry(factory.to_owned()).or_default();
        let last = f.history.take();
        f.history = Some(Lines {
            lines: last.as_ref().map(|l| l.lines.clone()).unwrap_or_default(),
            unreadable: last.as_ref().map_or(0, |l| l.unreadable),
            failed: Some((why, at)),
        });
        if f.history_at.is_none() {
            f.history_at = Some(at);
        }
    }

    /// The page's model of it.
    pub fn read(&self) -> model::Kept {
        let factory = |f: &Factory| model::Factory {
            closed_at: f.closed_at,
            closed_failed: f.closed.as_ref().and_then(|c| c.failed.clone()),
            history_at: f.history_at,
            history_failed: f.history.as_ref().and_then(|l| l.failed.clone()),
        };
        model::Kept {
            factories: self
                .factories
                .iter()
                .map(|(name, f)| (name.clone(), factory(f)))
                .collect(),
            history_off: self.history_off,
        }
    }
}

/// The window: work closed in the `DAYS` before `now`, in seconds since the
/// epoch. `cards` filters on this; the read that feeds it must be wider, see
/// [`READ_DAYS`].
pub const DAYS: i64 = 7;

/// How far back the closed-issues query must reach: one day wider than
/// [`DAYS`], as the spec's read of "issues closed since 8 days ago" says
/// (`docs/specs/2026-11-03-achievements.md`). A read of exactly `DAYS`
/// would drop the card at the window's edge depending on the moment the
/// panel is drawn, because the query and the filter are two reads of the
/// clock. #376 builds its `since` from this.
pub const READ_DAYS: i64 = DAYS + 1;

/// Below this much active time a card shows no throughput: a few lines in a
/// few seconds is not a rate. Seconds.
pub const MIN_ACTIVE_SECONDS: i64 = 6 * 60;

/// The longest a card's description may run, in characters.
const MAX_DESCRIPTION: usize = 140;

/// A day's seconds, for an epic's parts per day.
const DAY_SECONDS: i64 = 24 * 60 * 60;

/// The seconds of an hour, for hours.
const HOUR_SECONDS: i64 = 3600;

/// The most a run's own `seconds` may claim. A cycle is not longer than the
/// window: the panel is drawn every 10 minutes, so anything past the 8 days
/// the read keeps is a number the panel cannot mean, and an unbounded one
/// would move every rate it is divided by.
const MAX_RUN_SECONDS: i64 = READ_DAYS * DAY_SECONDS;

/// The most one pull request may add to a card's changed lines, the two
/// sides of a diff together. Past it the number is not a diff, and a card
/// that reads 18 billion lines is worse than one that shows none.
const MAX_CHANGED_LINES: u64 = 100_000;

/// The park reason that still counts as a cycle that went through: waiting
/// on a person to merge.
const PARK_ON_MERGE: &str = "merge";

/// The `outcome`s of `tehas history` that say a cycle went through: the ways
/// a try lands. This list is positive on purpose, as AGENTS.md' rule 2 asks:
/// `outcome` is a word the factory chooses, and a word the panel cannot name
/// is a try it cannot vouch for, so it counts as a try that did not go
/// through, never as a success that would move the percent and the medal.
/// `parked` is not among them: `park_reason` reads it as the park it is and
/// asks its reason, and a park on a merge went through.
const THROUGH: &[&str] = &["closed", "merged", "finished"];

/// The `outcome`s of `tehas history` that say the try did not go through by
/// itself, whatever else the line says: `interrupted` is what a run cut
/// short by a reboot or a deploy reads as
/// (`docs/specs/2026-10-17-industry.md`), and `failed` needs no guess.
const NOT_THROUGH: &[&str] = &["interrupted", "failed"];

/// Whether anything was recorded. A row of two 0s is no tokens.
fn recorded(t: &Tokens) -> bool {
    t.input > 0 || t.output > 0
}

/// The sum of two rows that does not wrap: a row that cannot be added
/// saturates rather than turning a week's spend into a smaller one, or
/// into nothing when it lands on 0.
fn add(one: Tokens, other: Tokens) -> Tokens {
    Tokens {
        input: one.input.saturating_add(other.input),
        output: one.output.saturating_add(other.output),
    }
}

/// `n` as a card's hours: the panel prints the number, so it stays a number
/// here and the unit belongs to the drawing (#377).
fn hours_of(seconds: i64) -> f64 {
    seconds as f64 / HOUR_SECONDS as f64
}

/// `n` as a card's days, for an epic's parts per day: the same shape as
/// [`hours_of`] with a longer unit, so a rate is written one way.
fn days_of(seconds: i64) -> f64 {
    seconds as f64 / DAY_SECONDS as f64
}

/// The head of no factory yet: the starting point of [`sum_heads`].
fn blank_head() -> Head {
    Head {
        factory: None,
        epics: 0,
        tickets: 0,
        uncredited: Some(0),
        hours: None,
        tokens: None,
        success: None,
        unreadable: Some(0),
    }
}

/// The history of one factory: its lines, as the caller owns them, read as
/// `factory_api::Cycle` by gate-client and kept by [`Lines::of`]. #376 reads
/// them and hands the pure function a list to borrow; nothing needs a
/// `'static` lifetime to call [`cards`].
///
/// `None` when the factory has no history: the gate answered
/// `{"api":1,"lines":null}`, or exited non-zero, which is not an empty list.
/// The gate's contract puts the exit status beside the null (the spec's
/// "Gate"), and an empty list is a read that answered "no lines", so the
/// caller folds both into `None` rather than let a failed read draw a card of
/// 0 hours.
pub type History<'a> = Option<&'a Lines>;

/// The gate's `by_issue` for one factory: tokens by issue, read from the
/// gate's rows by [`read_tokens`], not by hand, so the wire shape of a row
/// has one owner.
pub type IssueTokens = BTreeMap<u64, Tokens>;

/// One factory's rows of the gate's `by_issue` as tokens by issue.
pub fn read_tokens(rows: &Value) -> IssueTokens {
    rows.as_object()
        .expect("the fixture's by_issue reads")
        .iter()
        .map(|(issue, t)| {
            (
                issue.parse().expect("an issue's number"),
                Tokens {
                    input: t["input"].as_u64().expect("a count"),
                    output: t["output"].as_u64().expect("a count"),
                },
            )
        })
        .collect()
}

/// One factory's read, gathered in one pass over its nodes and one over its
/// history, so a card is a lookup and not a scan. Building a card never
/// walks the history again: see [`Runs`].
struct Read<'a> {
    /// Closed as completed in the window, by issue: the cards, and their
    /// order.
    closed: BTreeMap<u64, i64>,
    /// Every issue the read holds, so an epic's parts can be named before
    /// the window cuts them.
    known: BTreeMap<u64, &'a WorkItem>,
    /// The epics and their parts. Sub-issues or the `epic` label, as
    /// [`github::is_epic`] decides, which is the rule the queue uses too.
    epics: BTreeMap<u64, Vec<u64>>,
    /// Closed as completed in the window, whether or not it is a card: an
    /// epic counts its parts done among these.
    done: BTreeSet<u64>,
    /// The issues with work time: at least one cycle of the window, ended,
    /// with seconds above 0. Only these are credited to the factory: an issue
    /// built on the side, by a person or a merge outside the factory, has no
    /// cycle behind it. A planning turn alone is not work time. A factory with
    /// no history cannot say, so all its closed issues are drawn.
    timed: BTreeSet<u64>,
    /// Its ended runs of a named flow, by issue: what a card and the head are
    /// made of, from the one pass. See [`Runs`].
    runs: Runs<'a>,
    /// Lines of the read the panel could not read: a `kind` that is neither
    /// a cycle nor a planning turn, or a line that is not one of tehas
    /// history. Not folded into 0 hours: the head says how many it could not
    /// read, so a telemetry rename is not a factory that did no work.
    unreadable: usize,
}

impl<'a> Read<'a> {
    /// The one pass over `nodes` and `history` that gathers what the cards
    /// and the head of one factory need.
    fn of(nodes: &'a [WorkItem], history: Option<&'a Lines>, window: Window) -> Read<'a> {
        let known: BTreeMap<u64, &WorkItem> =
            nodes.iter().map(|node| (node.number, node)).collect();
        let mut closed = BTreeMap::new();
        let mut epics: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
        let mut done = BTreeSet::new();
        for node in nodes {
            let (issue, Some(at)) = (node.number, window.closed(node)) else {
                continue;
            };
            closed.insert(issue, at);
            done.insert(issue);
            if node.epic {
                // Its own parts only: an epic that names another epic is not
                // its parent, and a part is never its own.
                let parts = node
                    .parts
                    .iter()
                    .copied()
                    .filter(|p| *p != issue && !named_epic(&known, *p))
                    .collect();
                epics.insert(issue, parts);
            }
        }
        // The history, once: the issues with work time, its runs by issue,
        // and the lines it cannot name.
        let mut timed = BTreeSet::new();
        let mut runs = Runs::default();
        let mut unreadable = 0;
        if let Some(lines) = history {
            for line in &lines.lines {
                // The runs a card is made of, and the head's hours, are the
                // window's ended ones: one filter, so a card and its head
                // cannot count different runs.
                if window.ended(line) {
                    runs.push(line.issue, line);
                    if is_cycle(line) && seconds_of(line) > 0 {
                        timed.insert(line.issue);
                    }
                }
            }
            unreadable = lines.unreadable;
        }
        Read {
            closed,
            known,
            epics,
            done,
            timed,
            runs,
            unreadable,
        }
    }

    /// Whether the closed issue `issue` is credited to the factory: a ticket
    /// with work time of its own, or an epic with at least one part that has
    /// some (or work time of its own). An epic's planning turns, or a part's,
    /// are not work time, so an epic whose parts were all built on the side
    /// is no card.
    fn credited(&self, issue: u64) -> bool {
        self.timed.contains(&issue)
            || self
                .epics
                .get(&issue)
                .is_some_and(|parts| parts.iter().any(|p| self.timed.contains(p)))
    }

    /// The parts of epic `issue` a card counts: those with work time, or all
    /// of them when the factory has no history to say. Empty for a ticket.
    fn timed_parts(&self, issue: u64, has_history: bool) -> Vec<u64> {
        self.epics
            .get(&issue)
            .into_iter()
            .flatten()
            .copied()
            .filter(|p| !has_history || self.timed.contains(p))
            .collect()
    }
}

/// A factory's history runs by issue, built in the one pass that reads the
/// lines. The hours of an epic are its own runs and its parts' put together,
/// which for a scan of every line a card would cost (cards x history), and
/// for a map is a lookup per issue.
#[derive(Default)]
struct Runs<'a>(BTreeMap<u64, Vec<&'a Cycle>>);

impl<'a> Runs<'a> {
    fn push(&mut self, issue: u64, run: &'a Cycle) {
        self.0.entry(issue).or_default().push(run);
    }

    /// The runs of one card: its own, and for an epic its parts' too. The
    /// design gives a ticket only its own cycles and planning turns, and an
    /// epic its own planning turns over every part's hours.
    fn of(&self, own: u64, parts: &[u64]) -> Vec<&'a Cycle> {
        let mut runs = self.0.get(&own).cloned().unwrap_or_default();
        for part in parts {
            if let Some(mine) = self.0.get(part) {
                runs.extend(mine.iter().copied());
            }
        }
        runs
    }
}

/// The cards of `issues` and `lines`, closed as completed in the `DAYS`
/// before `now` (seconds since the epoch).
///
/// `issues` are the nodes of each factory's closed-issues query, by
/// factory; `lines` the lines of that factory's `factory history`, by
/// factory; `tokens` the rows of `by_issue`, by factory and issue. The
/// caller reads the closed issues no closer than [`READ_DAYS`] before `now`.
///
/// An issue is a card when the factory's history holds work time for it: a
/// cycle of the window with seconds above 0, its own, or for an epic one of
/// its parts'. An issue closed by hand or built on the side, with no cycle
/// behind it, is not the factory's achievement, and the head counts how many
/// were left out. A factory that gave no history cannot say, so its closed
/// issues are all drawn, with no hours, and its head says there is none. A
/// part of an epic is a card of its own as well as one of its sums.
///
/// Every closed issue of every factory is built, not the 24 a group draws:
/// the head's counts are the whole window's, and a caller that reads every 10
/// minutes can build once and draw from the same `Cards`.
pub fn cards(
    issues: &BTreeMap<String, Vec<WorkItem>>,
    lines: &BTreeMap<String, History>,
    tokens: &BTreeMap<String, IssueTokens>,
    now: i64,
) -> Cards {
    let window = Window {
        since: now - DAYS * DAY_SECONDS,
        now,
    };
    // Each factory's read once, and its head from it: the All tab adds the
    // per-factory numbers instead of reading the whole dataset again.
    let mut all: Vec<Card> = Vec::new();
    let mut heads: Vec<(Head, usize)> = Vec::new();
    for (factory, nodes) in issues {
        let history = lines.get(factory).copied().flatten();
        let read = Read::of(nodes, history, window);
        let given = tokens.get(factory);
        for (&issue, &at) in &read.closed {
            if history.is_some() && !read.credited(issue) {
                continue;
            }
            let node = read.known[&issue];
            all.push(build(issue, node, factory, at, history, given, &read));
        }
        heads.push(head_of(
            factory.clone(),
            &read,
            given,
            history.is_some(),
            &read.runs,
        ));
    }
    let all_head = sum_heads(&heads);
    let mut heads: Vec<Head> = heads.into_iter().map(|(head, _)| head).collect();
    heads.insert(0, all_head);
    // Epics first, then tickets, each newest close first: the order the
    // panel draws, and a stable one that does not rest on the read's order.
    // The comparator is the card's whole identity (factory and issue break
    // every tie), so no two cards can be left in the order the read gave them.
    all.sort_by(|a, b| {
        b.epic
            .cmp(&a.epic)
            .then(b.closed_at.cmp(&a.closed_at))
            .then(b.factory.cmp(&a.factory))
            .then(a.issue.cmp(&b.issue))
    });
    // Epics sort first, so the split is one walk of the sorted cards.
    let epics = all.iter().take_while(|c| c.epic).cloned().collect();
    let tickets = all.iter().rev().take_while(|c| !c.epic).cloned().collect();
    Cards {
        epics,
        tickets,
        heads,
    }
}

/// One card: the issue's own numbers, and, for an epic, its parts' too.
fn build(
    number: u64,
    issue: &WorkItem,
    factory: &str,
    closed_at: i64,
    history: Option<&Lines>,
    given: Option<&IssueTokens>,
    read: &Read,
) -> Card {
    let epic = read.epics.contains_key(&number);
    // The card's field lists every part, so "2 of 5 parts" reads against the
    // whole epic; the runs, `parts_done` and the tokens read only the parts
    // with work time, since a part built on the side is not the factory's.
    let parts = read.epics.get(&number).cloned().unwrap_or_default();
    let timed = read.timed_parts(number, history.is_some());
    let runs = history.map(|_| read.runs.of(number, &timed));
    let cycles: Vec<&Cycle> = runs
        .as_ref()
        .map(|runs| runs.iter().copied().filter(|r| is_cycle(r)).collect())
        .unwrap_or_default();
    // The seconds of untrusted lines added so far, saturating: a run that
    // claims more than the window cannot turn the card's hours into a
    // negative number or a medal it did not earn.
    let seconds = runs
        .as_ref()
        .map(|runs| {
            runs.iter()
                .fold(0i64, |sum, r| sum.saturating_add(seconds_of(r)))
        })
        .unwrap_or_default();
    let active = seconds >= MIN_ACTIVE_SECONDS;
    let changed = changed_lines(issue);
    let parts_done = timed.iter().filter(|p| read.done.contains(p)).count();
    Card {
        factory: factory.to_owned(),
        issue: number,
        title: issue.title.clone(),
        description: description(&issue.text),
        closed_at,
        epic,
        parts_done,
        hours: history.map(|_| round1(hours_of(seconds))),
        seconds: history.map(|_| seconds),
        throughput: lines_per_hour(changed, active, history.is_some(), seconds),
        // The design's table divides an epic's parts by its active day: the
        // hours it was worked on, as a day of 24 hours. A ticket, and an
        // epic whose parts are all open, has no such rate.
        parts_per_day: (epic && active && parts_done > 0)
            .then_some(parts_done as f64 / days_of(seconds)),
        lines: active.then_some(changed).filter(|n| *n > 0),
        success: share(&cycles),
        mark: mark(&cycles),
        tokens: tokens_of(epic, number, &timed, given),
        parts,
    }
}

/// Changed lines per active hour, `None` when the card shows no rate at all:
/// no history, a run too short to be a rate, or no merged pull request the
/// read says was merged. The gate is the one `lines` and `throughput` share,
/// so the two lines of a card can never disagree.
fn lines_per_hour(changed: u64, active: bool, has_history: bool, seconds: i64) -> Option<f64> {
    (has_history && active && changed > 0).then(|| changed as f64 / hours_of(seconds))
}

/// The tokens a card shows. `by_issue` records one row per issue: a ticket
/// shows its own row, once, however many cycles ran on it, and an epic shows
/// the sum over the parts it counts, only when every one has a row, since a
/// part with none would make the sum a guess. A card is drawn only when a
/// cycle worked on it, and a cycle spends tokens, so a card with a row always
/// shows it. Never 0.
fn tokens_of(epic: bool, own: u64, parts: &[u64], given: Option<&IssueTokens>) -> Option<Tokens> {
    let given = given?;
    let recorded = |n: u64| given.get(&n).copied().filter(recorded);
    if !epic {
        return recorded(own);
    }
    if parts.is_empty() {
        return None;
    }
    let mut sum = Tokens::default();
    for part in parts {
        let t = recorded(*part)?;
        sum = add(sum, t);
    }
    Some(sum)
}

/// The head of one tab from the one pass over its factory, and the cycles
/// behind its success: the numbers a head is made of, counted from the read and
/// its runs, never re-derived from the nodes. Hours and success are the whole
/// history's, not only the cards': the head counts every cycle of the window,
/// on a card or not.
fn head_of(
    factory: String,
    read: &Read,
    tokens: Option<&IssueTokens>,
    has_history: bool,
    runs: &Runs,
) -> (Head, usize) {
    let mut went = 0usize;
    let mut cycles = 0usize;
    let mut hours = 0.0;
    // Every ended run of a flow the panel can name: the hours are a cycle's
    // and a planning turn's, the percent only the cycles'. `runs` is already
    // the window's and the named ones, the one filter `cards` uses too.
    for run in runs.0.values().flatten() {
        hours += hours_of(seconds_of(run));
        if is_cycle(run) {
            cycles += 1;
            went += usize::from(went_through(run));
        }
    }
    let (mut epics, mut tickets, mut uncredited) = (0usize, 0usize, 0usize);
    for &issue in read.closed.keys() {
        if has_history && !read.credited(issue) {
            uncredited += 1;
        } else if read.epics.contains_key(&issue) {
            epics += 1;
        } else {
            tickets += 1;
        }
    }
    let mut sum = Tokens::default();
    if let Some(rows) = tokens {
        for t in rows.values().filter(|t| recorded(t)) {
            sum = add(sum, *t);
        }
    }
    let head = Head {
        factory: Some(factory),
        epics,
        tickets,
        uncredited: has_history.then_some(uncredited),
        // No history is no hours, not 0; a history the panel could not read
        // says so in `unreadable`, and is not silently 0 either.
        hours: has_history.then_some(round1(hours)),
        tokens: Some(sum).filter(recorded),
        success: (cycles > 0).then(|| percent(went, cycles)),
        unreadable: has_history.then_some(read.unreadable),
    };
    (head, cycles)
}

/// The All tab: the per-factory heads added, so the whole dataset is read
/// once and not once per tab.
fn sum_heads(heads: &[(Head, usize)]) -> Head {
    let mut out = blank_head();
    let (mut went, mut cycles) = (0usize, 0usize);
    let mut sum = Tokens::default();
    for (h, counted) in heads {
        out.epics += h.epics;
        out.tickets += h.tickets;
        // A factory whose history did not answer contributes nothing to the
        // All tab's hours, as it never did: but one that did is enough for
        // the tab to have a number at all.
        if let Some(at) = h.hours {
            out.hours = Some(out.hours.unwrap_or(0.0) + at);
        }
        if let Some(n) = h.uncredited {
            out.uncredited = Some(out.uncredited.unwrap_or(0) + n);
        }
        if let Some(n) = h.unreadable {
            out.unreadable = Some(out.unreadable.unwrap_or(0) + n);
        }
        if let Some(count) = h.success {
            let c = *counted;
            cycles += c;
            went += c * usize::from(count) / 100;
        }
        if let Some(t) = h.tokens {
            sum = add(sum, t);
        }
    }
    out.tokens = Some(sum).filter(recorded);
    out.success = (cycles > 0).then(|| percent(went, cycles));
    out
}

/// The window, in seconds since the epoch.
#[derive(Clone, Copy, Debug)]
struct Window {
    since: i64,
    now: i64,
}

impl Window {
    /// When `issue` was closed as completed in the window: `None` when it is
    /// open, was closed as not planned, or was closed outside the window. An
    /// issue reopened since GitHub says `state` OPEN again, so it is out by
    /// the first test. Each gate reads its key and fails closed: a node that
    /// does not say it is a closed completed issue is not one.
    fn closed(&self, issue: &WorkItem) -> Option<i64> {
        let at = issue.done?;
        (at >= self.since && at <= self.now).then_some(at)
    }

    /// Whether a run ended in the window: a line with no `ended` that reads
    /// has not ended.
    fn ended(&self, run: &Cycle) -> bool {
        run.ended
            .is_some_and(|at| (self.since..=self.now).contains(&at.timestamp()))
    }
}

/// Whether the read names `n` as an epic. An epic that names another epic is
/// not its parent: only a ticket is a part.
fn named_epic(known: &BTreeMap<u64, &WorkItem>, n: u64) -> bool {
    known.get(&n).is_some_and(|i| i.epic)
}

/// Whether a line is a cycle.
fn is_cycle(run: &Cycle) -> bool {
    run.kind == CycleKind::Work
}

/// Whether a cycle went through: it landed by a word the panel knows, no
/// failure, and parked only on a person to merge. The rule of the design's
/// "Success and the marks": any other park, a failure or an interrupted
/// cycle is a try that did not go through.
fn went_through(run: &Cycle) -> bool {
    if run
        .failure_kind
        .as_deref()
        .is_some_and(|kind| !kind.is_empty())
    {
        return false;
    }
    // Parked, or not: only a wait on a merge went through.
    if let Some(reason) = park_reason(run) {
        return reason == PARK_ON_MERGE;
    }
    // The `outcome` the history prints says how the run ended. One of the
    // words that never landed is a try that did not go through whatever the
    // other keys say, and so is any word the panel cannot name: a new one
    // from tehas must not raise the percent and the medal on the strength of
    // not being on a list of failures.
    match run.outcome.as_deref() {
        Some(outcome) => THROUGH.contains(&outcome) && !NOT_THROUGH.contains(&outcome),
        // A run that says nothing about how it ended, and is not parked: all
        // the panel has is the history's own list of ended runs, as the
        // design reads it, so it stands as a try that went through.
        None => true,
    }
}

/// The reason a run ended parked, `None` when it did not end parked. A line
/// says it with its `parked` flag, or, without one, with the `outcome` its
/// history prints for a run that ended waiting.
fn park_reason(run: &Cycle) -> Option<&str> {
    let parked = run
        .parked
        .unwrap_or(run.outcome.as_deref() == Some("parked"));
    parked.then(|| run.park_reason.as_deref().unwrap_or(""))
}

/// Seconds a run worked, or `None` when the line cannot say: one that has not
/// ended, or one whose times do not read. `None` is not 0: the head sums what reads, and
/// [`Read::unreadable`] says how many lines did not, so an unreadable run is
/// "not recorded" and not a cycle of no hours.
fn read_seconds(run: &Cycle) -> Option<i64> {
    match (run.started, run.ended) {
        // A span longer than the window is not a cycle: the panel cannot
        // tell it from a clock that read the wrong year, so it reads no
        // hours rather than thousands.
        (Some(started), Some(ended)) => ended
            .timestamp()
            .checked_sub(started.timestamp())
            .filter(|span| (0..=MAX_RUN_SECONDS).contains(span)),
        _ => None,
    }
}

/// Seconds a run worked: no time for a line the panel cannot read, as the
/// head's counts are sums of what reads. The panel says how many lines it
/// could not read, so a 0 here is never the whole story.
fn seconds_of(run: &Cycle) -> i64 {
    read_seconds(run).unwrap_or(0)
}

/// The changed lines of the issue's pull requests that were merged.
fn changed_lines(issue: &WorkItem) -> u64 {
    issue
        .merged
        .iter()
        // Each side is clamped before it is added, so a number that is not
        // a diff cannot wrap the card's lines into 18 billion of them.
        .map(|(added, deleted)| {
            let part = |n: u32| u64::from(n).min(MAX_CHANGED_LINES / 2);
            part(*added)
                .saturating_add(part(*deleted))
                .min(MAX_CHANGED_LINES)
        })
        .sum::<u64>()
        .min(MAX_CHANGED_LINES)
}

/// `body` as a card's description: the first paragraph of prose, with
/// markdown stripped, cut at `MAX_DESCRIPTION` characters on a word. A body
/// that is only a heading, a fence or a list of parts holds no prose and
/// gives "".
fn description(body: &str) -> String {
    let mut out = String::new();
    for word in strip_markdown(&first_paragraph(body))
        .split_whitespace()
        .filter(|w| !w.is_empty())
    {
        let n = out.chars().count() + usize::from(!out.is_empty()) + word.chars().count();
        if n > MAX_DESCRIPTION {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}

/// The first paragraph of prose: blank lines, headings, list items, quotes,
/// rules and fenced code hold none, and the paragraph ends at the first blank
/// line after it began.
fn first_paragraph(body: &str) -> String {
    let mut paragraph: Vec<String> = Vec::new();
    let mut fence = false;
    for line in body.lines() {
        let t = line.trim();
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = !fence;
            paragraph.clear();
            continue;
        }
        if fence || is_rule(t) || t.starts_with('#') || is_list_item(t) {
            paragraph.clear();
            continue;
        }
        if t.is_empty() {
            if !paragraph.is_empty() {
                break;
            }
            continue;
        }
        paragraph.push(t.to_owned());
    }
    paragraph.join(" ")
}

fn is_rule(line: &str) -> bool {
    let no_space: String = line.chars().filter(|c| *c != ' ').collect();
    no_space.len() >= 3
        && no_space
            .bytes()
            .all(|b| b == b'-' || b == b'*' || b == b'_')
}

fn is_list_item(line: &str) -> bool {
    let t = line.trim_start();
    if ["- ", "* ", "+ ", "> "].iter().any(|m| t.starts_with(m)) {
        return true;
    }
    let digits = t.bytes().take_while(u8::is_ascii_digit).count();
    digits > 0 && (t[digits..].starts_with(". ") || t[digits..].starts_with(".\t"))
}

/// The phrase's markdown marks gone: emphasis and code ticks, links left as
/// their text and images as their alt text. A link spans the spaces between
/// its brackets and its target, so this reads the whole paragraph, not one
/// word, and gives back the words that remain. The words hold printable
/// characters only: a control codepoint or a bidi override in an issue body
/// would otherwise reach the card's text, where the page's escaping leaves it
/// alone, and a terminal or a plain-text line would act on it.
fn strip_markdown(phrase: &str) -> String {
    let chars: Vec<char> = phrase.chars().filter(|c| printable(*c)).collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        // A link, or an image with its alt text: the words in the brackets,
        // the target gone. A phrase may hold more than one.
        if matches!(chars[i], '[' | '!') {
            let start = i + usize::from(chars[i] == '!');
            if let Some(next) = link(&chars, start, &mut out) {
                i = next;
                continue;
            }
        }
        // An emphasis or code mark: the word it wraps is written, it is not.
        if !matches!(chars[i], '`' | '*' | '_') {
            out.push(chars[i]);
        }
        i += 1;
    }
    out
}

/// Whether a character of a body may stand on a card: printable, so the
/// card's words cannot carry terminal control codes or reorder themselves
/// visually. Tabs are kept as a space would be; `is_control` covers the C0 and
/// C1 ranges and DEL, and the directional overrides, isolates, marks and
/// zero-width joiners are dropped by name, since a reader cannot tell what
/// they hide.
fn printable(c: char) -> bool {
    const HIDDEN: &[char] = &[
        '\u{200b}', '\u{200c}', '\u{200d}', '\u{200e}', '\u{200f}', '\u{202a}', '\u{202b}',
        '\u{202c}', '\u{202d}', '\u{202e}', '\u{2060}', '\u{2061}', '\u{2062}', '\u{2063}',
        '\u{2064}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}', '\u{feff}',
    ];
    c == '\t' || !(c.is_control() || HIDDEN.contains(&c))
}

/// A whole link in `chars`, beginning at the `[` at `start`: its text is
/// written and its target skipped. A link is a `[` at `start` and a `]` to
/// close it; a `(url)` or `[ref]` after that goes with it. A bracket that
/// never closes is prose and keeps its characters. Returns the index to carry
/// on from.
fn link(chars: &[char], start: usize, out: &mut String) -> Option<usize> {
    if chars.get(start) != Some(&'[') {
        return None;
    }
    let depth = chars.get(start + 1..)?.iter().position(|c| *c == ']')?;
    let close = start + 1 + depth;
    // The text is written either way: what follows the `]` only decides
    // whether its target is dropped with it, so `[text]` alone gives text.
    out.extend(chars[start + 1..close].iter());
    let open = *chars.get(close + 1)?;
    if open != '(' && open != '[' {
        return Some(close + 1);
    }
    let last = if open == '(' { ')' } else { ']' };
    let end = chars.get(close + 2..)?.iter().position(|c| *c == last)?;
    Some(close + 2 + end + 1)
}

/// One decimal, the rounding both the head's hours and a rate share, so the
/// panel and the cards cannot round the same number two ways. How a number is
/// written, with its unit, is the drawing's: #377 prints `h`, `lines/h` and
/// `parts/day` beside these values, as `usage` does with its own `compact`.
fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

/// The share of cycles that went through, whole percent, rounded. A share is
/// 0..=100, so the total stays in a `u8` however many cycles are added.
fn percent(part: usize, whole: usize) -> u8 {
    let part = u64::try_from(part).unwrap_or(u64::MAX);
    let whole = u64::try_from(whole).unwrap_or(u64::MAX).max(1);
    u8::try_from((part * 100 + whole / 2) / whole).unwrap_or(100)
}

/// The percent of `cycles` that went through, `None` when there is none.
fn share(cycles: &[&Cycle]) -> Option<u8> {
    (!cycles.is_empty()).then(|| percent(went(cycles), cycles.len()))
}

fn went(cycles: &[&Cycle]) -> usize {
    cycles.iter().filter(|c| went_through(c)).count()
}

/// The mark of `cycles`: gold when every one went through, silver at 2 in 3,
/// bronze at 1 in 3, none below that or with no cycle at all.
fn mark(cycles: &[&Cycle]) -> Mark {
    if cycles.is_empty() {
        return Mark::None;
    }
    let (went, tries) = (went(cycles), cycles.len());
    if went == tries {
        Mark::Gold
    } else if went * 3 >= tries * 2 {
        Mark::Silver
    } else if went * 3 >= tries {
        Mark::Bronze
    } else {
        Mark::None
    }
}

/// An RFC 3339 time as seconds since the epoch, `None` when it does not read.
/// GitHub gives UTC with a `Z`, and so does the factory's history.
pub fn time(text: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(text)
        .ok()
        .map(|t| t.timestamp())
}
