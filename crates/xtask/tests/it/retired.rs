//! A name industry retired stays retired in the pages too: `retired.names` at
//! the root is industry's list, and this fails when one comes back in the
//! scripts, the styles, the templates or the code of the pages' crates. Tests
//! are left out, both `tests/` and an inline `#[cfg(test)] mod`, since a test
//! names a retired route to show that it answers 404. The crates that hold no
//! page are left out: a name industry retired in its own tools may be a new
//! one there.
//!
//! A name industry retired because its code moved here is in use here. Those
//! are named one by one in [`MOVED_HERE`] and are not looked for, and one that
//! is used here no more fails until it leaves that list.

use xtask::root;

use super::texts::texts;

/// One line of `retired.names`: what to refuse, and the issue that retired it.
#[derive(Debug, PartialEq)]
pub(crate) struct Retired {
    pub(crate) pattern: Pattern,
    pub(crate) by: String,
}

#[derive(Debug, PartialEq)]
pub(crate) enum Pattern {
    Fixed(String),
    /// Written `\bname\b`: matches only where no word character touches it.
    Word(String),
}

pub(crate) fn parse(text: &str) -> Result<Vec<Retired>, String> {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((pattern, by)) = line.split_once('\t') else {
            return Err(format!("retired.names:{}: no tab before the issue", i + 1));
        };
        if pattern.is_empty() || by.trim().is_empty() {
            return Err(format!("retired.names:{}: a pattern and an issue", i + 1));
        }
        let pattern = match pattern
            .strip_prefix("\\b")
            .and_then(|p| p.strip_suffix("\\b"))
        {
            Some(word) if !word.is_empty() => Pattern::Word(word.to_owned()),
            _ => Pattern::Fixed(pattern.to_owned()),
        };
        out.push(Retired {
            pattern,
            by: by.trim().to_owned(),
        });
    }
    Ok(out)
}

fn word_char(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_alphanumeric() || c == '_')
}

impl Pattern {
    pub(crate) fn text(&self) -> &str {
        match self {
            Pattern::Fixed(s) | Pattern::Word(s) => s,
        }
    }

    pub(crate) fn matches(&self, line: &str) -> bool {
        match self {
            Pattern::Fixed(s) => line.contains(s.as_str()),
            Pattern::Word(w) => line.match_indices(w.as_str()).any(|(at, _)| {
                !word_char(line[..at].chars().next_back())
                    && !word_char(line[at + w.len()..].chars().next())
            }),
        }
    }
}

/// The names industry retired, or is about to, because their code moved here
/// (#22), each in use here.
const MOVED_HERE: [&str; 16] = [
    "pool_panel",
    "factory_row",
    "disk_panel",
    "cut_to_words",
    "annex_state",
    "mark_class",
    "safe_link",
    "log_button",
    "status_box",
    "flight_block",
    "graph_block",
    "hour_block",
    "biggest_rows",
    "font_file",
    "theme_at",
    "RATE_WHOLE",
];

/// The names of `text` to look for here: all but those that moved here.
fn refused(text: &str) -> Vec<Retired> {
    let mut list = parse(text).unwrap();
    list.retain(|r| !MOVED_HERE.contains(&r.pattern.text()));
    list
}

/// Those of `names` that no line of `files` uses, as [`hits`] reads a file.
fn unused<'a>(names: &[&'a str], files: &[(String, String)]) -> Vec<&'a str> {
    names
        .iter()
        .copied()
        .filter(|name| {
            let word = [Retired {
                pattern: Pattern::Word((*name).to_owned()),
                by: String::new(),
            }];
            !files
                .iter()
                .any(|(path, text)| !hits(&word, path, text).is_empty())
        })
        .collect()
}

/// The tracked files the check reads: the `src`, `assets` and build files of
/// the crates that draw the pages.
fn scanned(path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    matches!(
        parts.as_slice(),
        [
            "crates",
            "pages" | "site" | "model",
            "src" | "assets",
            _,
            ..
        ] | [
            "crates",
            "pages" | "site" | "model",
            "Cargo.toml" | "build.rs" | "askama.toml"
        ]
    )
}

/// Whether line `i` opens an inline test module: `#[cfg(test)]` at the start
/// of a line, then `mod name {`. rustfmt closes such a module with a `}` at
/// the start of a line, which is where the scan picks up again.
fn opens_test_module(lines: &[&str], i: usize) -> bool {
    lines[i] == "#[cfg(test)]"
        && lines
            .get(i + 1)
            .is_some_and(|next| next.starts_with("mod ") && next.ends_with('{'))
}

fn hits(list: &[Retired], path: &str, text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let rust = path.ends_with(".rs");
    let mut in_test = false;
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if rust && !in_test && opens_test_module(&lines, i) {
            in_test = true;
        }
        if in_test {
            if *line == "}" {
                in_test = false;
            }
            continue;
        }
        for r in list {
            if r.pattern.matches(line) {
                out.push(format!(
                    "{path}:{}: {} (retired by {})",
                    i + 1,
                    r.pattern.text(),
                    r.by
                ));
            }
        }
    }
    out
}

#[test]
fn no_retired_name_comes_back() {
    let root = root();
    let list = refused(&std::fs::read_to_string(root.join("retired.names")).unwrap());
    assert!(list.len() > 1000, "too few names: {}", list.len());
    let mut found = Vec::new();
    let mut kinds = std::collections::BTreeSet::new();
    for (path, text) in texts(&["ls-files", "-z"], scanned) {
        kinds.extend(path.rsplit_once('.').map(|(_, kind)| kind.to_owned()));
        found.extend(hits(&list, &path, &text));
    }
    for kind in ["js", "css", "html", "rs"] {
        assert!(kinds.contains(kind), "no {kind} file is read: {kinds:?}");
    }
    assert!(
        found.is_empty(),
        "retired names came back:\n{}",
        found.join("\n")
    );
}

#[test]
fn a_word_matches_only_on_its_own() {
    let w = |s: &str| Pattern::Word(s.to_owned());
    assert!(w("host_cookie").matches("auth::host_cookie(x)"));
    assert!(w("host_cookie").matches("host_cookie"));
    assert!(!w("host_cookie").matches("auth::host_site_cookie(x)"));
    assert!(!w("host_cookie").matches("clear_host_cookie()"));
    assert!(!w("HOST_PATH").matches("HOST_COOKIE"));
    assert!(!w("HOST_PATH").matches("HOST_PATHS"));
    assert!(w("HOST_PATH").matches("a HOST_PATHS and HOST_PATH"));
    let f = Pattern::Fixed("/host/cli/approve".to_owned());
    assert!(f.matches("\"/host/cli/approve?code=1\""));
    assert!(!f.matches("\"/host/cli/sign-in\""));
}

#[test]
fn the_list_skips_comments_and_names_its_issue() {
    let list = parse("# a comment\n\n\\bold_name\\b\t#1\n/old/route\t#2\n").unwrap();
    assert_eq!(
        list,
        [
            Retired {
                pattern: Pattern::Word("old_name".into()),
                by: "#1".into(),
            },
            Retired {
                pattern: Pattern::Fixed("/old/route".into()),
                by: "#2".into(),
            },
        ]
    );
    assert!(parse("old_name\n").unwrap_err().contains("no tab"));
    assert!(parse("old_name\t \n").is_err());
}

#[test]
fn a_name_that_moved_here_is_used_here() {
    let gone = unused(&MOVED_HERE, &texts(&["ls-files", "-z"], scanned));
    assert!(
        gone.is_empty(),
        "used here no more, so take it out of MOVED_HERE: {gone:?}"
    );
}

#[test]
fn only_the_names_that_moved_here_are_passed_over() {
    // The issue that retired a name says nothing of whether it is used here.
    let list = refused(
        "\\bold_name\\b\ttehas-app/tehas-interface#22\n\\bpool_panel\\b\ttehas-app/tehas-interface#22\n",
    );
    let names: Vec<&str> = list.iter().map(|r| r.pattern.text()).collect();
    assert_eq!(names, ["old_name"]);
    let files = [("crates/a/src/lib.rs".to_owned(), "fn a() {}\n".to_owned())];
    assert_eq!(unused(&["a", "b"], &files), ["b"]);
}

#[test]
fn the_pages_files_are_scanned() {
    assert!(scanned("crates/pages/assets/ticket.js"));
    assert!(scanned("crates/pages/assets/ticket.css"));
    assert!(scanned("crates/pages/assets/ticket.html"));
    assert!(scanned("crates/pages/src/pages.rs"));
    assert!(scanned("crates/pages/Cargo.toml"));
    assert!(scanned("crates/pages/askama.toml"));
    assert!(scanned("crates/site/src/markdown.rs"));
    assert!(scanned("crates/model/src/alerts.rs"));
}

#[test]
fn tests_docs_and_the_list_are_not_scanned() {
    assert!(!scanned("crates/pages/tests/it/pages.rs"));
    assert!(!scanned("crates/xtask/src/sync.rs"));
    assert!(!scanned("docs/architecture.md"));
    assert!(!scanned("vendor/tehas/MANIFEST"));
    assert!(!scanned("retired.names"));
    assert!(!scanned("Cargo.lock"));
}

#[test]
fn an_inline_test_module_is_skipped_and_the_code_after_it_is_not() {
    let list = parse("/old/route\t#1\n").unwrap();
    let text = "\
fn a() { get(\"/old/route\") }

#[cfg(test)]
mod tests {
    #[test]
    fn the_old_route_answers_404() {
        assert_eq!(get(\"/old/route\"), 404);
    }
}

fn b() { get(\"/old/route\") }
";
    assert_eq!(
        hits(&list, "crates/a/src/lib.rs", text),
        [
            "crates/a/src/lib.rs:1: /old/route (retired by #1)",
            "crates/a/src/lib.rs:11: /old/route (retired by #1)",
        ]
    );
    // Only Rust has test modules: a script with the same lines is scanned whole.
    assert_eq!(hits(&list, "scripts/x.sh", text).len(), 3);
}

#[test]
fn a_hit_names_its_file_line_and_issue() {
    let list = parse("\\bold_name\\b\t#1\n").unwrap();
    assert_eq!(
        hits(
            &list,
            "crates/a/src/lib.rs",
            "fn x() {}\nold_name();\nnew_old_name();\n"
        ),
        ["crates/a/src/lib.rs:2: old_name (retired by #1)"]
    );
}
