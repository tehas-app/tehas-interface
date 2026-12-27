//! Industry's alerts as the landing page shows them (tehas-industry#470): a
//! banner per factory. It reads the `alerts` of each factory in
//! `industry status --json`, which the loop decides; nothing here decides
//! one. The chat's lines of an alert that starts or ends stay in industry.

use std::fmt::Write as _;

use interface_model::alerts::{Alert, Kind};
use interface_model::status::View;

use crate::pages::{escape, when};

/// The kind as a person reads it. Industry says it in the chat's lines too.
pub fn kind_word(kind: Kind) -> &'static str {
    match kind {
        Kind::Paused => "Paused",
        Kind::Frozen => "Frozen",
        Kind::HeldByOne => "Held by one ticket",
        other => other.word(),
    }
}

/// Each factory of the status with its alerts, in the status's order.
fn factories(status: &View) -> impl Iterator<Item = (&str, &[Alert])> {
    status
        .pools
        .iter()
        .flat_map(|p| &p.factories)
        .map(|f| (f.name.as_str(), f.alerts.as_slice()))
}

/// A link of an alert, kept only when it is one this page may draw: https.
fn safe_link(link: &str) -> Option<&str> {
    link.starts_with("https://").then_some(link)
}

/// The disk guard's banner: its hold on, with a link to the Disk panel at
/// the foot of the page, which says why, where the status has what that shows.
/// Nothing otherwise, or from a loop that says nothing of the disk. A hold sets every limit to 0, so the allowances below
/// it would read wrong without this.
fn disk(status: &View) -> String {
    let disk = status.disk.as_ref();
    if !status.hold && !disk.is_some_and(|d| d.hold.holding) {
        return String::new();
    }
    let link = disk.map_or("", |_| "<a href=\"#disk\">Disk panel ↓</a>");
    format!(
        "<section class=\"panel alerts\" role=\"alert\"><div class=\"panel-head\">\
         <h2>The disk guard is on</h2>{link}</div>\n\
         <ul><li><b class=\"alert-kind\">Hold</b>: every factory has a limit of 0. \
         Running cycles go on; no new one starts.</li></ul></section>\n"
    )
}

/// The banners of the landing page: the disk guard's (`disk`), then one per
/// factory with alerts, each alert newest first with its kind, since, text
/// and link. Nothing at all when the guard is off and no factory has one.
pub fn banners(status: Option<&View>, now: i64) -> String {
    let Some(status) = status else {
        return String::new();
    };
    let mut out = disk(status);
    for (name, alerts) in factories(status) {
        if alerts.is_empty() {
            continue;
        }
        let mut sorted: Vec<&Alert> = alerts.iter().collect();
        sorted.sort_by_key(|a| std::cmp::Reverse(a.since));
        let _ = write!(
            out,
            "<section class=\"panel alerts\" role=\"alert\"><div class=\"panel-head\">\
             <h2>{} needs a look</h2><span>Industry's alerts</span></div>\n<ul>",
            escape(name)
        );
        for a in sorted {
            let since = format!(" since {}", when(a.since, now));
            let link = safe_link(&a.link).map_or_else(String::new, |l| {
                format!(
                    " <a href=\"{}\" target=\"_blank\" rel=\"noopener\">open ↗</a>",
                    escape(l)
                )
            });
            let _ = write!(
                out,
                "<li><b class=\"alert-kind\">{}</b>{since}: {}{link}</li>",
                escape(kind_word(a.kind)),
                escape(&a.text),
            );
        }
        out.push_str("</ul></section>\n");
    }
    out
}
