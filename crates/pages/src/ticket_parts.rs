//! The ticket page's parts, rendered here from the page's JSON: its head,
//! its progress line, its activity (the presses and the ticket's history) and
//! the logbook. The server is the only renderer of them (plan `docs/plans/2026-11-09-refactoring.md`, part
//! 4a): the page's skeleton is the template `ticket.html`, the stream sends
//! each part as HTML in an event named after it, a press answers with them,
//! and the page puts each in place with `Swap.part` (assets/swap.js).
//! [`Sent`] keeps what a stream sent, so a change re-sends only the parts it
//! changed.
//!
//! Every value from GitHub, the factory or a person goes through the site
//! crate's one escape; the Markdown of the logbook is the one renderer's
//! (`interface_site::markdown`), which escapes its text itself. A link goes out only to
//! an address of the web, and a link to a ticket of the same factory is the
//! relative `N`, as in the Markdown, so one part serves every site the page
//! is at. Times are left for the page to say against its own clock and
//! time zone: an element marked `data-when` (a moment), `data-took` (a
//! length) or `tk-live` (counting from a moment) holds no text here.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use interface_site::escape;
use interface_site::markdown::{self, Refs};
use serde_json::Value;

use crate::pages::adapter_label as label;

/// The parts the server renders, in the order a stream sends them. The
/// activity's is named `chat`: the name is the stream's event and the answer's
/// field, which others read.
pub const PARTS: [&str; 4] = ["head", "progress", "chat", "logbook"];

// How much the logbook's box takes: the server that posts it stays in
// industry (`web.rs`) and checks the same limit again there.
/// The most text one "Add to logbook" posts, in characters: under
/// GitHub's limit for a comment, and under `BODY_MAX` as JSON.
pub const LOG_MAX: usize = 60_000;

// Industry refuses a longer one again.
/// The longest reply to the planner, in characters.
pub const REPLY_MAX: usize = 4000;

/// The kinds of row the ticket's chat with the assistant kept, gone in 2.3
/// (tehas-app/tehas-industry#3129). Old ones stay in the store, and none is
/// drawn.
const GONE: [&str; 5] = ["say", "assistant", "file", "propose", "edit"];

/// The stages of the progress line, by place: their colour's key.
const STAGE_KEYS: [&str; 6] = ["idea", "line", "plan", "prod", "review", "ship"];
const MARKS: [&str; 6] = ["todo", "done", "now", "stop", "wait", "end"];
const TONES: [&str; 8] = [
    "idea", "line", "plan", "prod", "review", "ship", "stop", "idle",
];

/// The id of the status box, which its Hide button controls.
const STATUS_ID: &str = "tk-status";

/// Each part of `v`, the page's JSON, as HTML, in the order of [`PARTS`].
pub fn parts(v: &Value) -> [(&'static str, String); 4] {
    [
        ("head", head(v)),
        ("progress", progress(v)),
        ("chat", chat(v)),
        ("logbook", logbook(v)),
    ]
}

/// Each part of `v` by name, as a JSON object: what a press answers with
/// next to the page's JSON, so the page draws the answer as the server
/// rendered it.
pub fn parts_json(v: &Value) -> Value {
    Value::Object(
        parts(v)
            .into_iter()
            .map(|(name, html)| (name.to_owned(), Value::String(html)))
            .collect(),
    )
}

/// What a first view, built from what the workshop held, marks on its
/// parts: the page never puts one in place of a part a full view drew.
fn partial(v: &Value) -> &'static str {
    if v["partial"] == true {
        " data-partial"
    } else {
        ""
    }
}

/// Whether `url` is the page of an issue or a pull request, or of a comment
/// on one, on the adapter's web host ([`crate::pages::set_adapter`]): the
/// only links out of the head and the logbook.
pub fn item_url(url: &str) -> bool {
    item_url_on(url, crate::pages::adapter_host())
}

/// Whether `url` is the page of an issue or a pull request on `host`, or
/// of a comment on one, by the rule of the ports' reader of an item's page
/// (tehas's `item_link`, which industry hands its shipped entry's host):
/// `https://<host>/<owner>/<name>/issues/<n>` or `.../pull/<n>`, an anchor
/// after the number when it is not empty and holds only ASCII letters,
/// digits, `_` and `-`, a number of digits with no leading zero from 1 to
/// `u64::MAX`, and an owner and a name of ASCII letters, digits, `-`, `_`
/// and `.`, neither `.` nor `..`. Nothing around it, no trailing `/`, no
/// query, no port and no other case of the host. A `host` that is not a
/// lower case host name (dot separated labels of 1 to 63 lower case ASCII
/// letters, digits and inner `-`) reads nothing.
pub fn item_url_on(url: &str, host: &str) -> bool {
    let host_ok = host.split('.').all(|label| {
        (1..=63).contains(&label.len())
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    });
    if !host_ok {
        return false;
    }
    let Some(rest) = url
        .strip_prefix("https://")
        .and_then(|r| r.strip_prefix(host))
        .and_then(|r| r.strip_prefix('/'))
    else {
        return false;
    };
    let path = match rest.split_once('#') {
        Some((path, anchor))
            if !anchor.is_empty()
                && anchor
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')) =>
        {
            path
        }
        Some(_) => return false,
        None => rest,
    };
    let name = |s: &str| {
        !s.is_empty()
            && s != "."
            && s != ".."
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    };
    let number = |s: &str| {
        !s.starts_with('0')
            && s.bytes().all(|b| b.is_ascii_digit())
            && s.parse::<std::num::NonZeroU64>().is_ok()
    };
    let p: Vec<&str> = path.split('/').collect();
    p.len() == 4 && name(p[0]) && name(p[1]) && matches!(p[2], "issues" | "pull") && number(p[3])
}

/// Whether `href` is an address of the web, for a link in the status box.
fn web_url(href: &str) -> bool {
    let rest = href
        .strip_prefix("https://")
        .or_else(|| href.strip_prefix("http://"));
    rest.is_some_and(|r| {
        !r.is_empty()
            && !r
                .chars()
                .any(|c| c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>'))
    })
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or("")
}

/// A moment, said by the page as a time of day or a date.
fn when(tag: &str, at: &Value, attrs: &str) -> String {
    match at.as_i64() {
        Some(at) => format!("<{tag}{attrs} data-when=\"{at}\"></{tag}>"),
        None => format!("<{tag}{attrs}></{tag}>"),
    }
}

/// The page's head: the number and title, the state, and the way out to
/// GitHub, in a new tab.
pub fn head(v: &Value) -> String {
    let n = v["issue"].as_u64().unwrap_or(0);
    let url = text(v, "url");
    let linked = item_url(url);
    let number = if linked {
        format!("<a href=\"{}\" rel=\"noreferrer\">#{n}</a>", escape(url))
    } else {
        format!("#{n}")
    };
    let mut out = format!(
        "<div class=\"tk-head\" data-part=\"head\"{}><h1>{number} {}</h1>",
        partial(v),
        escape(text(v, "title"))
    );
    if v["state"].is_object() {
        let _ = write!(
            out,
            "<span class=\"tk-state\" data-tone=\"{}\">{}</span>",
            escape(text(&v["state"], "tone")),
            escape(text(&v["state"], "says"))
        );
    }
    if linked {
        let _ = write!(
            out,
            "<a class=\"tk-github\" href=\"{}\" target=\"_blank\" rel=\"noopener noreferrer\">Open on {} ↗</a>",
            escape(url),
            escape(label())
        );
    }
    out.push_str("</div>");
    out
}

const PROGRESS_LABEL: &str = "Where the ticket is in the factory";

/// The progress line (spec 2026-11-05-ticket-state.md, "The progress
/// line"): each stage a dot with its name and one fact, and the box under
/// the current stage. A first view does not know it yet and holds its
/// place, busy, so nothing moves when it comes; a full view without one
/// leaves an empty, hidden place for a later one.
pub fn progress(v: &Value) -> String {
    let p = &v["progress"];
    let stages = p["stages"]
        .as_array()
        .filter(|s| s.len() == STAGE_KEYS.len());
    let (Some(stages), true) = (stages, p["detail"].is_object()) else {
        return if v["partial"] == true {
            format!(
                "<section class=\"tk-progress tk-pending\" data-part=\"progress\" data-partial aria-label=\"{PROGRESS_LABEL}\" aria-busy=\"true\"></section>"
            )
        } else {
            "<div data-part=\"progress\" hidden></div>".to_owned()
        };
    };
    let detail = &p["detail"];
    let at = detail["at"].as_u64();
    let mut out = format!(
        "<section class=\"tk-progress\" data-part=\"progress\" aria-label=\"{PROGRESS_LABEL}\"><div class=\"tk-top\"><ol class=\"tk-st\">"
    );
    for (i, s) in stages.iter().enumerate() {
        let mark = s["mark"]
            .as_str()
            .filter(|m| MARKS.contains(m))
            .unwrap_or("todo");
        let glyph = match mark {
            "done" => "✓",
            "stop" => "!",
            _ => "",
        };
        let current = if at == Some(i as u64) {
            " aria-current=\"step\""
        } else {
            ""
        };
        let fact = fact(&s["fact"]);
        let _ = write!(
            out,
            "<li class=\"tk-sn tk-m-{mark} tk-c-{}\"{current}><span class=\"tk-dot\" aria-hidden=\"true\">{glyph}</span><b>{}</b><small>{}</small></li>",
            STAGE_KEYS[i],
            escape(text(s, "name")),
            if fact.is_empty() { "&nbsp;" } else { &fact }
        );
    }
    let _ = write!(
        out,
        "</ol><button type=\"button\" class=\"tk-hide\" aria-controls=\"{STATUS_ID}\" aria-expanded=\"false\">Show status</button></div>{}</section>",
        status_box(detail)
    );
    out
}

/// The short fact under a stage: its text, how long ago, or a time.
fn fact(f: &Value) -> String {
    let mut out = escape(text(f, "text"));
    if let Some(ago) = f["ago"].as_i64() {
        if !out.is_empty() {
            out.push_str(", ");
        }
        let _ = write!(
            out,
            "<span class=\"tk-live\" data-kind=\"ago\" data-at=\"{ago}\"></span>"
        );
    }
    if f["at"].is_i64() {
        out.push_str(&when("span", &f["at"], ""));
    }
    out
}

/// The box under the current stage, in its colour.
fn status_box(d: &Value) -> String {
    let tone = d["tone"]
        .as_str()
        .filter(|t| TONES.contains(t))
        .unwrap_or("idle");
    let free = if d["at"].is_u64() { "" } else { " tk-free" };
    let ask = d["ask"] == true;
    let mut out = format!("<div class=\"tk-detail tk-c-{tone}{free}\" id=\"{STATUS_ID}\" hidden>");
    for row in d["rows"].as_array().into_iter().flatten() {
        let class = if ask { "tk-ask" } else { "tk-dl" };
        let _ = write!(out, "<div class=\"{class}\">");
        for p in row.as_array().into_iter().flatten() {
            out.push_str(&part(p, ask));
        }
        out.push_str("</div>");
    }
    let t = &d["ticks"];
    if let (Some(at), Some(total)) = (t["at"].as_u64(), t["total"].as_u64())
        && total > 0
        && (1..=total).contains(&at)
    {
        out.push_str("<div class=\"tk-ticks\" aria-hidden=\"true\">");
        for i in 1..=total {
            out.push_str(segment(i, at, false));
        }
        let _ = write!(
            out,
            "</div><div class=\"tk-usl\">step {at} of {total}</div>"
        );
    }
    out.push_str("</div>");
    out
}

/// One segment of a row of rounds or steps: done, now, stopped, or to come.
fn segment(i: u64, at: u64, stopped: bool) -> &'static str {
    if i < at {
        "<i class=\"d\"></i>"
    } else if i == at && stopped {
        "<i class=\"x\"></i>"
    } else if i == at {
        "<i class=\"n\"></i>"
    } else {
        "<i></i>"
    }
}

/// A number of tokens: 950, 12.4 k, 1.8 M.
fn tokens(n: u64) -> String {
    let short = |x: f64, unit: &str| {
        let s = format!("{x:.1}");
        format!("{} {unit}", s.strip_suffix(".0").unwrap_or(&s))
    };
    if n >= 1_000_000 {
        short(n as f64 / 1e6, "M")
    } else if n >= 1_000 {
        short(n as f64 / 1e3, "k")
    } else {
        n.to_string()
    }
}

/// One part of a row of the box. A kind this does not know is left out.
fn part(p: &Value, ask: bool) -> String {
    let pre = escape(text(p, "pre"));
    let q = |inner: String| format!("<span class=\"tk-q\">{inner}</span>");
    match text(p, "kind") {
        "what" if ask => format!("<b>{}</b>", escape(text(p, "text"))),
        "what" => format!("<span class=\"tk-what\">{}</span>", escape(text(p, "text"))),
        "text" => q(escape(text(p, "text"))),
        "value" => q(format!(
            "{pre}<b>{}</b>{}",
            escape(text(p, "value")),
            escape(text(p, "post"))
        )),
        "link" => {
            let href = text(p, "href");
            let label = escape(text(p, "text"));
            let a = if web_url(href) {
                format!(
                    "<a href=\"{}\" rel=\"noreferrer\">{label}</a>",
                    escape(href)
                )
            } else {
                format!("<span>{label}</span>")
            };
            q(format!("{pre}{a}{}", escape(text(p, "post"))))
        }
        "issues" => {
            let links: Vec<String> = p["issues"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_u64)
                .map(|n| format!("<a href=\"{n}\">#{n}</a>"))
                .collect();
            let more = match p["more"].as_u64() {
                Some(m) if m > 0 => format!(" and {m} more"),
                _ => String::new(),
            };
            q(format!("{pre}{}{more}", links.join(", ")))
        }
        "since" => match p["at"].as_i64() {
            Some(at) => q(format!(
                "{pre}<b class=\"tk-live\" data-kind=\"since\" data-at=\"{at}\"></b>"
            )),
            None => String::new(),
        },
        "took" => match p["seconds"].as_i64() {
            Some(s) => q(format!("{pre}<b data-took=\"{s}\"></b>")),
            None => String::new(),
        },
        "tokens" => match p["count"].as_u64() {
            Some(n) => q(format!("tokens <b>{}</b>", tokens(n))),
            None => String::new(),
        },
        "round" => {
            let Some(at) = p["at"].as_u64() else {
                return String::new();
            };
            let limit = p["limit"].as_u64();
            let of = limit.map(|l| format!(" of {l}")).unwrap_or_default();
            let mut out = format!("round <b>{at}{of}</b>");
            // One segment per round, only when the limit is known.
            if let Some(limit) = limit {
                out.push_str("<span class=\"tk-rounds\" aria-hidden=\"true\">");
                for i in 1..=limit {
                    out.push_str(segment(i, at, p["stopped"] == true));
                }
                out.push_str("</span>");
            }
            q(out)
        }
        _ => String::new(),
    }
}

// ---- the activity ----
//
// The person's own presses, everyone else's and the ticket's history, with
// the question that waits and the quick actions: the form for Hold is here,
// hidden, and the page shows it when the person opens it (ticket.js). A
// button says what it does in data attributes the page reads: `data-press`
// the press as JSON, `data-open` the form it opens, `data-close` closes it.

/// A button's `disabled` and `title` from whether it may be pressed and why
/// not.
fn barred(enabled: bool, why: &Value) -> String {
    let mut out = String::new();
    if !enabled {
        out.push_str(" disabled");
    }
    if let Some(why) = why.as_str().filter(|w| !w.is_empty()) {
        let _ = write!(out, " title=\"{}\"", escape(why));
    }
    out
}

/// Plain text of the activity, escaped, its `#N` links to tickets.
fn linked(text: &str) -> String {
    markdown::text(text, Refs::Tickets)
}

/// The ticket's activity: its banners, its rows and the quick actions. Its
/// part, its field and its class keep the name `chat` ([`PARTS`]).
pub fn chat(v: &Value) -> String {
    let n = v["issue"].as_u64().unwrap_or(0);
    let mut out = format!(
        "<section class=\"tk-pane tk-chat\" data-part=\"chat\"{} aria-label=\"Activity\"><div class=\"tk-ph\"><h2>Activity on #{n}</h2><span>presses and history</span></div>",
        partial(v)
    );
    if let Some(lock) = v["lock"].as_str() {
        let _ = write!(
            out,
            "<div class=\"tk-banner lock\" role=\"status\"><b>Being worked on. </b>{}</div>",
            escape(lock)
        );
    }
    if let Some(waits) = v["waits"]["text"].as_str() {
        let _ = write!(
            out,
            "<div class=\"tk-banner waits\" role=\"status\"><b>Waits. </b>{}</div>",
            linked(&format!("{waits} The logbook stays open."))
        );
    }
    out.push_str(&thread(v));
    out.push_str(&compose(v, n));
    out.push_str("</section>");
    out
}

fn actions(v: &Value) -> &[Value] {
    v["actions"].as_array().map(Vec::as_slice).unwrap_or(&[])
}

fn thread(v: &Value) -> String {
    let rows: Vec<&Value> = v["chat"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|row| !GONE.contains(&text(row, "kind")))
        .collect();
    let mut out = String::from("<div class=\"tk-thread\" aria-live=\"polite\">");
    if rows.is_empty() && !v["question"].is_object() {
        out.push_str("<p class=\"tk-empty\">No presses and no history yet.</p>");
    }
    for row in rows {
        out.push_str(&match text(row, "kind") {
            "line" => {
                let logged = if row["logged"].is_string() {
                    " · in the logbook"
                } else {
                    ""
                };
                format!(
                    "<div class=\"tk-ev\">{}{logged} · {}</div>",
                    linked(text(row, "text")),
                    when("span", &row["at"], "")
                )
            }
            _ => bubble(row),
        });
    }
    // A question's or a stop's answers as buttons, each pressing the answer
    // press of its choice's word as the person signed in, all greyed out
    // with the view's reason when it gives one.
    for (block, asks) in [
        ("question", "A question waits for an answer."),
        ("stop", "The factory stopped and asks what to do."),
    ] {
        let q = &v[block];
        if !q.is_object() {
            continue;
        }
        let why = &q["why"];
        let barred_by = why.as_str().is_some();
        let _ = write!(
            out,
            "<div class=\"tk-question\"><p>{asks}</p><div class=\"tk-choices\">"
        );
        for a in q["answers"].as_array().into_iter().flatten() {
            let mut press =
                serde_json::json!({"issue": v["issue"], "choice": a["choice"], "by": v["you"]});
            // The question the person was shown, so that the answer goes to no
            // other one.
            if let Some(id) = q["id"].as_u64() {
                press["question"] = id.into();
            }
            let _ = write!(
                out,
                "<button class=\"tk-choice\" type=\"button\" data-press=\"{}\"{}>{}</button>",
                escape(&press.to_string()),
                if barred_by { " disabled" } else { "" },
                escape(text(a, "label"))
            );
        }
        let _ = write!(
            out,
            "</div><div class=\"tk-note\">{}</div></div>",
            escape(
                why.as_str()
                    .unwrap_or("Pressing sends the answer to the factory as you.")
            )
        );
    }
    out.push_str("</div>");
    out
}

/// Where a row went in the logbook, linked when GitHub gave its address.
fn filed(logged: &str, who: &str) -> String {
    let says = format!("In the logbook as {}", escape(who));
    if item_url(logged) {
        format!(
            "<span class=\"tk-filed\"><a href=\"{}\" rel=\"noreferrer\">{says}</a></span>",
            escape(logged)
        )
    } else {
        format!("<span class=\"tk-filed\">{says}</span>")
    }
}

/// A person's press, or a row of a kind this does not know, by its text.
fn bubble(row: &Value) -> String {
    let mut meta = when("span", &row["at"], "");
    if let Some(logged) = row["logged"].as_str() {
        meta.push_str(&filed(logged, text(row, "who")));
    }
    format!(
        "<div class=\"tk-msg me\"><div class=\"tk-who\">{}</div><p>{}</p><div class=\"tk-meta\">{meta}</div></div>",
        escape(text(row, "who")),
        linked(text(row, "text"))
    )
}

/// The place to act: the quick actions, the forms they open and what the
/// page says about them.
fn compose(v: &Value, n: u64) -> String {
    let actions = actions(v);
    let mut out = String::from("<div class=\"tk-compose\">");
    if !actions.is_empty() {
        let _ = write!(
            out,
            "<div class=\"tk-quick\" role=\"toolbar\" aria-label=\"Actions on #{n}\">"
        );
        for a in actions {
            let kind = text(a, "kind");
            let does = if matches!(kind, "hold" | "reply") {
                format!(" data-open=\"{kind}\"")
            } else {
                let press = serde_json::json!({ "kind": kind });
                format!(" data-press=\"{}\"", escape(&press.to_string()))
            };
            let _ = write!(
                out,
                "<button type=\"button\" data-kind=\"{}\"{does}{}>{}</button>",
                escape(kind),
                barred(a["enabled"] == true, &a["why"]),
                escape(text(a, "text"))
            );
        }
        out.push_str("</div>");
    }
    if actions.iter().any(|a| a["kind"] == "hold") {
        out.push_str("<form class=\"tk-reason\" data-form=\"hold\" hidden><input type=\"text\" autocomplete=\"off\" maxlength=\"300\" placeholder=\"Why is it held?\" aria-label=\"Why is it held?\"><button type=\"submit\">Hold</button><button type=\"button\" class=\"quiet\" data-close>Not now</button></form>");
    }
    if let Some(a) = actions.iter().find(|a| a["kind"] == "reply") {
        let id = v["question"]["id"].as_u64();
        let question = id.map(|id| id.to_string()).unwrap_or_default();
        let shut = match a["enabled"] == true {
            true => String::new(),
            false => format!("{} data-shut", barred(false, &a["why"])),
        };
        let _ = write!(
            out,
            "<form data-form=\"reply\" data-question=\"{question}\" hidden><div class=\"tk-banner waits\" role=\"alert\" data-moved hidden><span></span><div class=\"tk-quick\"><button type=\"button\" data-renew>My words are for this question</button></div></div><div class=\"tk-reason tk-row\"><textarea rows=\"3\" autocomplete=\"off\" placeholder=\"What do you reply to the planner?\" aria-label=\"What do you reply to the planner?\" data-max=\"{REPLY_MAX}\"></textarea><button type=\"submit\"{shut}>Send reply</button><button type=\"button\" class=\"quiet\" data-close>Not now</button></div></form>"
        );
    }
    out.push_str("<div class=\"tk-said\" role=\"alert\" hidden></div></div>");
    out
}

/// The logbook: the issue and its comments on GitHub, and the box that adds
/// one. It says how many entries it has, for the switch that shows it on a
/// phone.
pub fn logbook(v: &Value) -> String {
    let entries = v["logbook"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let mut out = format!(
        "<section class=\"tk-pane tk-logbook\" data-part=\"logbook\"{} data-count=\"{}\" aria-label=\"Logbook\"><div class=\"tk-ph\"><h2>Logbook</h2><span>the record on {}</span></div><ul class=\"tk-book\">",
        partial(v),
        entries.len(),
        escape(label())
    );
    for e in entries {
        let kind = text(e, "kind");
        let what = match kind {
            "opened" => " opened the issue".to_owned(),
            "" => String::new(),
            k => format!(" <span class=\"tk-kind\">{}</span>", escape(k)),
        };
        let url = text(e, "url");
        let at = if item_url(url) {
            when(
                "a",
                &e["at"],
                &format!(" href=\"{}\" rel=\"noreferrer\"", escape(url)),
            )
        } else {
            when("span", &e["at"], "")
        };
        let _ = write!(
            out,
            "<li><div class=\"tk-line1\"><span><b>{}</b>{what}</span>{at}</div>",
            escape(text(e, "who"))
        );
        if let Some(html) = e["html"].as_str() {
            // The one Markdown renderer's, which escaped every run of text.
            let _ = write!(out, "<div class=\"md tk-md\">{html}</div>");
        }
        // A long entry is cut on the server; say so, and where the rest is.
        let more = e["more"].as_u64().unwrap_or(0);
        if more > 0 {
            let rest = format!("{more} more characters on {}", escape(label()));
            if item_url(url) {
                let _ = write!(
                    out,
                    "<div class=\"tk-more\"><a href=\"{}\" target=\"_blank\" rel=\"noopener noreferrer\">{rest} ↗</a></div>",
                    escape(url)
                );
            } else {
                let _ = write!(out, "<div class=\"tk-more\">{rest}</div>");
            }
        }
        out.push_str("</li>");
    }
    out.push_str("</ul>");
    out.push_str(&add(v));
    out.push_str("</section>");
    out
}

/// The box that adds to the logbook: what the person writes there is a
/// comment on the ticket, posted as them. While the work runs its button is
/// shut (`data-shut`) and says why, and the text may still be written.
fn add(v: &Value) -> String {
    let n = v["issue"].as_u64().unwrap_or(0);
    let lock = v["lock"].as_str();
    let shut = match lock {
        Some(why) => format!(" disabled data-shut title=\"{}\"", escape(why)),
        None => String::new(),
    };
    let hint = match lock {
        Some(_) => "Locked while the work runs: the logbook opens again when it stops.".to_owned(),
        None => format!("It posts a comment to #{n} on {} as you.", label()),
    };
    format!(
        "<div class=\"tk-compose tk-add\"><div class=\"tk-row\"><textarea rows=\"2\" autocomplete=\"off\" placeholder=\"Write a comment\" aria-label=\"Comment for the logbook\" data-max=\"{LOG_MAX}\"></textarea><button type=\"button\" data-add{shut}>Add to logbook</button></div><div class=\"tk-said\" role=\"alert\" hidden></div><div class=\"tk-hint\">{}</div></div>",
        escape(&hint)
    )
}

/// What one stream sent last: each part's HTML, so the next view sends
/// only the parts it changed.
#[derive(Debug, Default)]
pub struct Sent {
    last: BTreeMap<&'static str, String>,
}

impl Sent {
    /// The events that bring the page from what was sent to `v`: each part
    /// whose HTML changed, as a JSON string named after it. Nothing when
    /// nothing changed.
    pub fn changed(&mut self, v: &Value) -> Vec<(&'static str, Value)> {
        let mut out = Vec::new();
        for (name, html) in parts(v) {
            if self.last.get(name) != Some(&html) {
                self.last.insert(name, html.clone());
                out.push((name, Value::String(html)));
            }
        }
        out
    }
}
