//! The line's record on the landing page, as `industry status --line` shows
//! it. Industry keeps the records and computes the table; this draws it.

use std::fmt::Write as _;

use interface_model::LineRows;

use crate::pages::escape;

/// The landing page's panel of the line. Nothing when the status carries no
/// records.
pub fn panel(line: Option<&LineRows>) -> String {
    let Some(line) = line.filter(|l| !l.columns.is_empty()) else {
        return String::new();
    };
    // An apostrophe is plain in an element's text, and the page has always
    // written this one so: "as of each factory's last pass".
    let head = escape(&line.head).replace("&#39;", "'");
    let mut head_row = String::from("<th></th>");
    for name in &line.columns {
        let _ = write!(head_row, "<th>{}</th>", escape(name));
    }
    let mut rows = String::new();
    for (label, cells) in &line.rows {
        let _ = write!(rows, "<tr><th>{}</th>", escape(label));
        for (c, problem) in cells {
            if *problem {
                let _ = write!(
                    rows,
                    "<td><span class=\"problem\">{}</span></td>",
                    escape(c)
                );
            } else {
                let _ = write!(rows, "<td>{}</td>", escape(c));
            }
        }
        rows.push_str("</tr>\n");
    }
    format!(
        "<section class=\"panel\" id=\"line\">\n<div class=\"panel-head\"><h2>Line</h2>\
         <span>{head}</span></div>\n<div class=\"table-wrap\"><table>\n\
         <thead><tr>{head_row}</tr></thead>\n<tbody>\n{rows}</tbody></table></div>\n</section>\n"
    )
}
