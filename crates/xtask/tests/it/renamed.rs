//! tehas's repository was renamed, and GitHub redirects the old name only
//! until the name is used again. This fails when the old name comes back as
//! a live name anywhere in the tree: the old name not followed by `-` or a
//! letter, so the names that only start with it (`tehas-industry`,
//! `tehas-obeya`, the new name) pass.
//!
//! Left out, each for a reason:
//! - `vendor/`: tehas's own files, written by `cargo xtask tehas pull` and
//!   never by hand. A fresh pull brings tehas's own text.
//! - `AGENTS.md`: its wording is the owner's.
//! - `docs/plans`, `docs/specs`, `docs/handover` and `docs/drafts`: dated
//!   records of what was true when they were written.
//! - A line that names the new name too: it tells of the rename, as the
//!   contract's "Changed in 2.0" does.
//!
//! This file makes the old name from the new one without its suffix.

use super::texts::texts;

// Industry's `settings::RELEASE_REPO_DEFAULT`, held equal by sync.toml.

/// tehas's own repository: where its signed releases and its source are.
/// The backend's `release_repo` unless it names another; the host's front
/// and xtask's pulls read it too, so the name is written once.
pub const RELEASE_REPO_DEFAULT: &str = "tehas-app/tehas-factory";

/// The old name: the new one without its suffix.
fn old() -> &'static str {
    RELEASE_REPO_DEFAULT
        .strip_suffix("-factory")
        .expect("the new name ends in -factory")
}

fn left_out(path: &str) -> bool {
    path == "AGENTS.md"
        || [
            "vendor/",
            "docs/plans/",
            "docs/specs/",
            "docs/handover/",
            "docs/drafts/",
        ]
        .iter()
        .any(|p| path.starts_with(p))
}

/// Whether `line` names the old repository as a live name, in any case,
/// as GitHub reads it.
fn names_old(line: &str) -> bool {
    let old = old();
    // ASCII lowercasing keeps every byte offset.
    let line = line.to_ascii_lowercase();
    if line.contains(RELEASE_REPO_DEFAULT) {
        return false;
    }
    line.match_indices(old).any(|(at, _)| {
        !line[at + old.len()..]
            .chars()
            .next()
            .is_some_and(|c| c == '-' || c.is_alphabetic())
    })
}

fn hits(path: &str, text: &str) -> Vec<String> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| names_old(line))
        .map(|(i, line)| format!("{path}:{}: {}", i + 1, line.trim()))
        .collect()
}

#[test]
fn the_old_repository_name_is_not_used() {
    let mut found = Vec::new();
    // --others, so a new file is read before its commit.
    for (path, text) in texts(
        &[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ],
        |p| !left_out(p),
    ) {
        found.extend(hits(&path, &text));
    }
    assert!(
        found.is_empty(),
        "the old name of tehas's repository; it is {} now:\n{}",
        RELEASE_REPO_DEFAULT,
        found.join("\n")
    );
}

#[test]
fn only_the_old_name_itself_is_refused() {
    let old = old();
    for live in [
        format!("repo = \"{old}\""),
        format!("{old}#1927"),
        format!("https://github.com/{old}/releases"),
        format!("{old}.git"),
        old.to_owned(),
        old.to_uppercase(),
        format!("https://github.com/{}", old.to_uppercase()),
    ] {
        assert!(names_old(&live), "{live}");
    }
    for other in [
        format!("{old}-industry"),
        format!("{old}-obeya"),
        format!("{old}x"),
        RELEASE_REPO_DEFAULT.to_owned(),
        format!("{old}, now {}", RELEASE_REPO_DEFAULT),
        format!(
            "{}, now {}",
            old.to_uppercase(),
            RELEASE_REPO_DEFAULT.to_uppercase()
        ),
    ] {
        assert!(!names_old(&other), "{other}");
    }
    assert!(left_out("vendor/tehas/host/labels.tsv"));
    assert!(left_out("docs/plans/2026-11-21-coding-standard-v2.md"));
    assert!(!left_out("docs/architecture.md"));
    assert!(!left_out("crates/pages/assets/chat.js"));
}
