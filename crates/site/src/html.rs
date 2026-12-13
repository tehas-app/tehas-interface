//! The one HTML escape: [`escape`] for text built in code, and [`Html`],
//! the askama escaper of every page template. In tehas-industry these are
//! in the `site` crate's `lib.rs`; here they are their own module, so
//! nothing around them needs hyper or axum.

use askama::filters::Escaper as _;

/// `s` as HTML text, safe in an element and in a quoted attribute.
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    // Writing to a String cannot fail.
    let _ = Html.write_escaped_str(&mut out, s);
    out
}

/// The one HTML escape: [`escape`] for text built in code, and the escaper
/// of every page template, which `askama.toml` names in each crate that has
/// templates, so a template and a panel built with `format!` escape alike.
#[derive(Clone, Copy, Debug, Default)]
pub struct Html;

impl askama::filters::Escaper for Html {
    fn write_escaped_str<W: std::fmt::Write>(&self, mut dest: W, s: &str) -> std::fmt::Result {
        let mut rest = s;
        while let Some(at) = rest.find(['&', '<', '>', '"', '\'']) {
            dest.write_str(&rest[..at])?;
            let entity = match rest.as_bytes()[at] {
                b'&' => "&amp;",
                b'<' => "&lt;",
                b'>' => "&gt;",
                b'"' => "&quot;",
                _ => "&#39;",
            };
            dest.write_str(entity)?;
            rest = &rest[at + 1..];
        }
        dest.write_str(rest)
    }
}
