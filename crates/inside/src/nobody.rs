//! What an answer of industry's holds when it was asked for nobody, a
//! [`Call`](crate::Call) with no person. The pages for somebody who is not
//! signed in are drawn from it alone.
//!
//! Each function here writes down what they get, value by value. A field that
//! is new does not compile until it is named here, or is left out of the
//! milestones, so that somebody has said that anybody may read it. Two kinds of
//! value are not for anybody:
//!
//! - the name or the login of a person. A person's local work is told as one
//!   sum, whose person is [`usage::SOMEBODY`];
//! - a sentence that a person or an agent wrote, and the text of an error, as
//!   an address or a path can stand in either. In its place are words of this
//!   program's own, which say as much as the kind of the thing does.
//!
//! What industry reads from the repository itself, as the title of an issue or
//! of a milestone, is public there and is here too.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use bytes::Bytes;
use serde_json::{Map, Value, json};
use tehas_interface_model::seen::SEEN_EVENT;
use tehas_interface_model::usage::{self, Answer, Flight, Flow, Group, LiveLine, SecondsRow};
use tehas_interface_model::{activity, alerts, line, liveness, status};

use crate::client::UsageRead;
use crate::live::Event;

/// Who `pressed_by` names when industry made a release by itself.
const INDUSTRY: &str = "industry";

/// Said before the first read and after one that failed, as it is true of both.
const NO_VIEW: &str = "There are no milestones to show now. They are read every few minutes.";

/// The status, of the factories that are in it.
pub(crate) fn status(v: status::View) -> status::View {
    status::View {
        api: v.api,
        at: v.at,
        pools: v.pools.into_iter().map(pool).collect(),
        liveness: v.liveness.into_iter().map(part).collect(),
        features: v.features,
        lines: v.lines.into_iter().map(line).collect(),
        disk: None,
        hold: v.hold || v.disk.is_some_and(|d| d.hold.holding),
        annexes: v.annexes.into_iter().map(annex).collect(),
    }
}

fn pool(p: status::Pool) -> status::Pool {
    status::Pool {
        name: p.name,
        ceiling: p.ceiling,
        max_wait: p.max_wait,
        running: p.running,
        factories: p.factories.into_iter().map(factory).collect(),
    }
}

fn factory(f: status::Factory) -> status::Factory {
    status::Factory {
        name: f.name,
        priority: f.priority,
        tag: f.tag,
        installed: f.installed,
        running: f.running,
        cycles: f.cycles,
        plan: f.plan,
        // One of a few words of industry's own.
        why: f.why,
        held: f.held,
        stuck: f.stuck,
        stuck_for: f.stuck_for,
        blockers: Vec::new(),
        problem: f.problem.map(|_| "It has a problem.".to_owned()),
        alerts: f.alerts.into_iter().map(alert).collect(),
    }
}

fn alert(a: alerts::Alert) -> alerts::Alert {
    let text = match a.kind {
        alerts::Kind::Paused => "It takes no new work.",
        alerts::Kind::Frozen => "Issues wait, and no cycle has started or ended for a while.",
        alerts::Kind::HeldByOne => "One issue holds up the others.",
        alerts::Kind::Liveness => "A part of industry that it needs is failing.",
    };
    alerts::Alert {
        kind: a.kind,
        since: a.since,
        text: text.to_owned(),
        link: String::new(),
    }
}

fn part(p: liveness::Part) -> liveness::Part {
    liveness::Part {
        name: p.name,
        failing_since: p.failing_since,
        why: p.why.map(|_| "it did not pass its check".to_owned()),
    }
}

fn line(l: line::Line) -> line::Line {
    line::Line {
        factory: l.factory,
        record: l.record.map(record),
        problem: l.problem.map(|_| "no record".to_owned()),
    }
}

/// Numbers, times and two short words of industry's own: a day, and what ended
/// a shift.
fn record(r: line::Record) -> line::Record {
    line::Record {
        factory: r.factory,
        at: r.at,
        fresh_for: r.fresh_for,
        queue: r.queue.map(|q| line::Queue {
            read_at: q.read_at,
            slots: line::Slots {
                lanes: q.slots.lanes,
                allowed: q.slots.allowed,
                busy: q.slots.busy,
                busy_unsure: q.slots.busy_unsure,
            },
            counts: line::Counts {
                can_start: q.counts.can_start,
                needs_approval: q.counts.needs_approval,
                waits: q.counts.waits,
                stuck: q.counts.stuck,
                running: q.counts.running,
                held: q.counts.held,
                in_review: q.counts.in_review,
            },
            oldest_approval: q.oldest_approval,
        }),
        shift: r.shift.map(|s| line::Shift {
            started: s.started,
            minutes: s.minutes,
            start_context: s.start_context,
            peak: s.peak,
            last_end: s.last_end,
        }),
        holds: r.holds.map(|h| line::Holds {
            day: h.day,
            count: h.count,
        }),
    }
}

fn annex(a: status::Annex) -> status::Annex {
    status::Annex {
        name: a.name,
        factories: a.factories,
        release: a.release,
        reachable: a.reachable,
        view_list_at: a.view_list_at,
        fault: a.fault.map(|_| "the last ask of it failed".to_owned()),
    }
}

/// What millwright did. The verb is the agent's own word too.
pub(crate) fn acts(all: Vec<activity::Act>) -> Vec<activity::Act> {
    let act = |a: activity::Act| activity::Act {
        seq: a.seq,
        at: a.at,
        factory: a.factory,
        issue: a.issue,
        verb: "changed".to_owned(),
        detail: String::new(),
    };
    // What was no change stays none.
    all.into_iter()
        .filter(activity::is_action)
        .map(act)
        .collect()
}

/// The token use, the seconds that came last and the colours of the models in both,
/// which the rows name.
pub(crate) fn usage(read: UsageRead) -> Result<UsageRead, String> {
    let a = read.usage.answer();
    let usage = usage::Usage::read(Answer {
        at: a.at.clone(),
        live_at: a.live_at.clone(),
        behind_bytes: a.behind_bytes,
        in_flight: a.in_flight.as_deref().map(rows),
        last_5m: rows(&a.last_5m),
        last_60m: rows(&a.last_60m),
        minutes: rows(&a.minutes),
        hours: rows(&a.hours),
        days: rows(&a.days),
        by_issue: a.by_issue.clone(),
        unreadable: a.unreadable,
        first_error: None,
    })?;
    Ok(UsageRead {
        usage,
        live: read.live.as_ref().map(live),
        colours: read.colours,
    })
}

/// An event of the stream of seconds. What is no line of the gate's says
/// nothing, and the page skips it as it does any such line. What the stream says
/// of the rights it is made by is for whoever has them.
pub(crate) fn event(said: Event) -> Event {
    if said.event == SEEN_EVENT {
        return said;
    }
    let kept = said.line().ok();
    let kept = kept.and_then(|l| serde_json::to_string(&live(&l)).ok());
    Event {
        id: said.id,
        event: said.event,
        data: kept.unwrap_or_default(),
    }
}

fn live(line: &LiveLine) -> LiveLine {
    LiveLine {
        at: line.at.clone(),
        live_at: line.live_at.clone(),
        in_flight: line.in_flight.as_deref().map(rows),
        seconds: line.seconds.as_ref().map(|s| usage::Seconds {
            end: s.end.clone(),
            rows: rows(&s.rows),
        }),
    }
}

/// A row of numbers that has a person.
trait Row: Clone {
    fn person(&mut self) -> &mut String;
    /// All that says whose its numbers are, but for the person.
    fn key(&self) -> [String; 5];
    fn add(&mut self, other: &Self);
}

/// `rows`, those of people's local work added up for each time, factory, pool
/// and model.
fn rows<R: Row>(all: &[R]) -> Vec<R> {
    let mut out: Vec<R> = Vec::new();
    let mut at = HashMap::new();
    for row in all {
        let mut row = row.clone();
        let own = matches!(row.person().as_str(), "" | usage::NO_PERSON);
        let person = if own {
            usage::NO_PERSON
        } else {
            usage::SOMEBODY
        };
        person.clone_into(row.person());
        match at.entry((own, row.key())) {
            Entry::Vacant(e) => {
                e.insert(out.len());
                out.push(row);
            }
            Entry::Occupied(e) => out[*e.get()].add(&row),
        }
    }
    out
}

impl Row for Group {
    fn person(&mut self) -> &mut String {
        &mut self.person
    }

    fn key(&self) -> [String; 5] {
        let issue = self.issue.map_or_else(String::new, |n| n.to_string());
        let of = [&self.at, &self.factory, &self.pool, &self.model].map(String::clone);
        let [at, factory, pool, model] = of;
        [at, factory, issue, pool, model]
    }

    fn add(&mut self, other: &Group) {
        self.requests += other.requests;
        self.unknown += other.unknown;
        self.input += other.input;
        self.output += other.output;
        self.cached += other.cached;
        self.timed += other.timed;
        self.rate_sum += other.rate_sum;
    }
}

/// The key of a row with no time and no issue.
fn plain_key(of: [&String; 3]) -> [String; 5] {
    let [factory, pool, model] = of.map(String::clone);
    [String::new(), factory, String::new(), pool, model]
}

impl Row for Flight {
    fn person(&mut self) -> &mut String {
        &mut self.person
    }

    fn key(&self) -> [String; 5] {
        plain_key([&self.factory, &self.pool, &self.model])
    }

    fn add(&mut self, other: &Flight) {
        self.requests += other.requests;
    }
}

impl Row for Flow {
    fn person(&mut self) -> &mut String {
        &mut self.person
    }

    fn key(&self) -> [String; 5] {
        plain_key([&self.factory, &self.pool, &self.model])
    }

    fn add(&mut self, other: &Flow) {
        self.requests += other.requests;
        self.unknown += other.unknown;
        self.input += other.input;
        self.output += other.output;
        self.cached += other.cached;
        self.timed += other.timed;
        self.rate_sum += other.rate_sum;
    }
}

impl Row for SecondsRow {
    fn person(&mut self) -> &mut String {
        &mut self.person
    }

    fn key(&self) -> [String; 5] {
        plain_key([&self.factory, &self.pool, &self.model])
    }

    fn add(&mut self, other: &SecondsRow) {
        for (mine, more) in self.tokens.iter_mut().zip(&other.tokens) {
            *mine += more;
        }
    }
}

/// What `kept` makes of each field of `of`, by its name and in its place, and
/// null where `of` is no object. One it makes nothing of is left out.
fn each(of: &Value, kept: impl Fn(&str, &Value) -> Option<Value>) -> Value {
    let Some(fields) = of.as_object() else {
        return Value::Null;
    };
    let fields = fields
        .iter()
        .filter_map(|(name, v)| Some((name.clone(), kept(name, v)?)));
    Value::Object(fields.collect::<Map<_, _>>())
}

fn only(of: &Value, names: &[&str]) -> Value {
    each(of, |name, v| names.contains(&name).then(|| v.clone()))
}

fn list(of: &Value, one: impl Fn(&Value) -> Value) -> Value {
    let all = of.as_array();
    all.map_or_else(|| json!([]), |all| all.iter().map(one).collect())
}

/// The Milestones view, or that there is none.
pub(crate) fn milestones(body: Bytes) -> Bytes {
    let said: Option<Value> = serde_json::from_slice(&body).ok();
    let out = match said.as_ref().and_then(|said| said.get("view")) {
        Some(view) => json!({ "view": milestones_view(view) }),
        None => json!({ "error": NO_VIEW }),
    };
    Bytes::from(out.to_string())
}

fn milestones_view(view: &Value) -> Value {
    let issue = |i: &Value| only(i, &["number", "title"]);
    let milestone = |m: &Value| {
        each(m, |name, v| match name {
            "number" | "title" | "version" | "open_issues" | "closed_issues" => Some(v.clone()),
            "epics" => Some(list(v, issue)),
            _ => None,
        })
    };
    each(view, |name, v| match name {
        "repo" | "latest" | "own_releases" | "hand" | "target" => Some(v.clone()),
        "current" | "next" | "backlog" => Some(milestone(v)),
        "later" => Some(list(v, milestone)),
        "epics" | "patch_holds" => Some(list(v, issue)),
        "pending" => Some(pending(v)),
        "buttons" => Some(only(v, &["patch", "minor"])),
        "bump" => Some(only(v, &["number", "open", "mergeable", "mergeable_state"])),
        _ => None,
    })
}

fn pending(p: &Value) -> Value {
    let auto = p.get("auto") == Some(&Value::Bool(true));
    each(p, |name, v| match name {
        "version" | "kind" | "pull" | "pressed_at" | "holds" | "url" | "auto" => Some(v.clone()),
        // There and empty where a person pressed it: the page reads it.
        "pressed_by" => Some(json!(if auto { INDUSTRY } else { "" })),
        _ => None,
    })
}
