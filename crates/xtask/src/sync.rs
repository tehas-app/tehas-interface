//! The sync helper (A9): `cargo xtask sync check|apply <industry-checkout>
//! [<tag>]`, the one route the copied files keep their record of where
//! they came from.
//!
//! `sync.toml` at the repository's root is the record: a `[source]` table
//! naming the industry repository, the tag every copied file was taken at,
//! and that tag's commit, and one `[[file]]` table per copied file with
//! its industry path, its path here, the sha256 of its industry bytes at
//! the recorded tag, and its mode. A `verbatim` file is here byte for byte
//! as the tag holds it. An `edited` file differs by design — the plan
//! splits or trims it — and carries a one-line `reason`; its recorded
//! sha256 is still its industry bytes, so the upstream side stays
//! comparable.
//!
//! `check` reads the industry bytes with `git -C <checkout> show
//! <tag>:<path>` only, never from the checkout's working tree: the shared
//! clone is another session's checkout, and its tree is whatever those
//! sessions left in it. It prints one line per file whose bytes differ
//! from the record — the industry side moved under us (a moved tag, a
//! newer tag), our verbatim copy drifted, an industry file is gone, or a
//! copy here is gone, `edited` ones too — and nothing when all match. A given tag that is not the recorded tag
//! is reported too. `check` exits 1 when it printed anything, so the gate
//! fails on drift.
//!
//! `apply <checkout> <tag>` is B1's step: it copies every `verbatim` file
//! fresh from the new tag, prints `git diff <old>..<new> -- <path>` for
//! each `edited` file for a person to port by hand, and then rewrites
//! `sync.toml` with the new shas, tag and commit. Files are written only
//! when every recorded file exists at the new tag, so a run that fails
//! half way changes nothing.
//!
//! An `edited` file must be here, but its bytes are not checked against
//! anything: the record holds only its industry sha, and what the hand port
//! looks like is between the file and its tests.
//!
//! Values hand-copied out of files that stay in industry are the
//! exception: the `[[const]]` entries hold them to their originals. Each
//! names the industry file, the file here that carries the copy, and the
//! name of the constant; `check` compares the constant's doc comments and
//! definition, byte for byte, industry at the tag against the copy here.
//! A constant missing on either side, or different, is an error line, so
//! drift fails the gate instead of waiting for B1 (decision 200; today the
//! logbook's limit `ticket_parts.rs` carries).

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};

/// The record file, from the repository's root.
pub const SYNC_TOML: &str = "sync.toml";

/// The mode of a file here as the tag holds it, byte for byte.
const VERBATIM: &str = "verbatim";

/// The mode of a file the plan named with a change, carried by a `reason`
/// line naming it.
const EDITED: &str = "edited";

/// One `[[file]]` entry of the record.
struct SyncFile {
    /// The path in tehas-industry.
    industry: String,
    /// The path in this repository.
    here: String,
    /// The sha256 of the industry bytes at the recorded tag.
    sha256: String,
    /// `verbatim` or `edited`.
    mode: String,
    /// The one-line reason an `edited` file names.
    reason: Option<String>,
}

/// One `[[const]]` entry of the record: a constant hand-copied out of a
/// file that stays in industry, held to it by the law.
struct SyncConst {
    /// The path in tehas-industry the constant is read from at the tag.
    industry: String,
    /// The path here that carries the copy.
    here: String,
    /// The name of the constant, as both files spell it.
    name: String,
}

/// The record as read from `sync.toml`.
struct Sync {
    /// The tag every recorded sha was taken at.
    tag: String,
    /// That tag's commit, recorded so the tag cannot move unnoticed.
    commit: String,
    /// The copied files, in the file's order.
    files: Vec<SyncFile>,
    /// The hand-copied constants, in the file's order.
    consts: Vec<SyncConst>,
}

/// The repository's root, as industry's xtask names it.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The sha256 of bytes, lowercase hex, as `sha256sum` prints it.
fn sha_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

/// Runs git in a checkout and returns its stdout bytes, or its stderr
/// trimmed when it failed.
fn git(cwd: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args(args)
        .output()
        .map_err(|e| format!("git {}: {e}", args.join(" ")))?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_owned();
        Err(if err.is_empty() {
            format!("git {} failed", args.join(" "))
        } else {
            err
        })
    }
}

/// The commit a tag names in a checkout, refusing a checkout that is not
/// a git repository or a tag it does not hold.
fn tag_commit(checkout: &Path, tag: &str) -> Result<String, String> {
    let bytes = git(checkout, &["rev-parse", &format!("{tag}^{{commit}}")])?;
    let commit = String::from_utf8_lossy(&bytes).trim().to_owned();
    if commit.len() == 40 && commit.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(commit)
    } else {
        Err(format!(
            "{tag} does not name a commit in {}",
            checkout.display()
        ))
    }
}

/// The bytes of one file at one tag, read from git only. `Ok(None)` is a
/// file the tag does not hold; `Err` is a checkout-level failure.
fn at_tag(checkout: &Path, tag: &str, path: &str) -> Result<Option<Vec<u8>>, String> {
    let spec = format!("{tag}:{path}");
    match git(checkout, &["show", &spec]) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(err) => {
            // git names the file for a tree that lacks it ("does not
            // exist in", "does not have any file", "exists on disk, but
            // not in"); anything else is the checkout's own fault and
            // stops the run.
            if err.contains("does not exist in")
                || err.contains("does not have any file")
                || err.contains("exists on disk")
            {
                Ok(None)
            } else {
                Err(format!("{spec}: {err}"))
            }
        }
    }
}

/// The string value of a key of a table, as a missing or wrongly typed
/// value — the record is hand-written, so both happen — is an error line.
fn get_str(table: &toml_edit::Table, key: &str, what: &str, errors: &mut Vec<String>) -> String {
    match table.get(key).and_then(toml_edit::Item::as_str) {
        Some(v) => v.to_owned(),
        None => {
            errors.push(format!("{what}: no {key} string"));
            String::new()
        }
    }
}

/// Parses `sync.toml`. Every problem with the record — a key missing, a
/// mode neither known nor a missing `reason` — is an error line, so one
/// run names them all.
fn load(text: &str) -> Result<Sync, Vec<String>> {
    let mut errors = Vec::new();
    let doc = match text.parse::<toml_edit::DocumentMut>() {
        Ok(doc) => doc,
        Err(e) => {
            errors.push(format!("{SYNC_TOML}: {e}"));
            return Err(errors);
        }
    };
    let source = doc.get("source").and_then(toml_edit::Item::as_table);
    let (tag, commit) = match source {
        Some(t) => (
            get_str(t, "tag", "[source]", &mut errors),
            get_str(t, "commit", "[source]", &mut errors),
        ),
        None => {
            errors.push(format!("{SYNC_TOML}: no [source] table"));
            (String::new(), String::new())
        }
    };
    let mut files = Vec::new();
    let entries = doc
        .get("file")
        .and_then(toml_edit::Item::as_array_of_tables);
    match entries {
        Some(entries) => {
            for (n, entry) in entries.iter().enumerate() {
                let what = format!("file #{}", n + 1);
                let industry = get_str(entry, "industry", &what, &mut errors);
                let here = get_str(entry, "here", &what, &mut errors);
                let sha256 = get_str(entry, "sha256", &what, &mut errors);
                let mode = get_str(entry, "mode", &what, &mut errors);
                let reason = entry
                    .get("reason")
                    .and_then(toml_edit::Item::as_str)
                    .map(str::to_owned);
                if mode != VERBATIM && mode != EDITED {
                    errors.push(format!(
                        "{what}: mode {mode:?} is neither {VERBATIM} nor {EDITED}"
                    ));
                }
                if mode == EDITED && reason.is_none() {
                    errors.push(format!(
                        "{here} ({industry}): mode {EDITED} needs a reason line"
                    ));
                }
                if sha256.len() != 64 || !sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
                    errors.push(format!("{here} ({industry}): {sha256:?} is not a sha256"));
                }
                files.push(SyncFile {
                    industry,
                    here,
                    sha256,
                    mode,
                    reason,
                });
            }
        }
        None => errors.push(format!("{SYNC_TOML}: no [[file]] entries")),
    }
    if files.is_empty() && errors.is_empty() {
        errors.push(format!("{SYNC_TOML}: no [[file]] entries"));
    }
    let mut consts = Vec::new();
    if let Some(entries) = doc
        .get("const")
        .and_then(toml_edit::Item::as_array_of_tables)
    {
        for (n, entry) in entries.iter().enumerate() {
            let what = format!("const #{}", n + 1);
            let industry = get_str(entry, "industry", &what, &mut errors);
            let here = get_str(entry, "here", &what, &mut errors);
            let name = get_str(entry, "name", &what, &mut errors);
            consts.push(SyncConst {
                industry,
                here,
                name,
            });
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    Ok(Sync {
        tag,
        commit,
        files,
        consts,
    })
}

/// True of a character that cannot continue an identifier: the name of
/// a constant ends at the first of these.
fn non_ident(c: char) -> bool {
    !c.is_alphanumeric() && c != '_'
}

/// The block of one constant: its doc comment and attribute lines and
/// the definition itself, from the first such line above `pub const
/// <name>` to the line that ends it. `None` is a file without that
/// name — a suffixed rename is not this constant — or one whose
/// definition never ends. Both sides of the law are compared on this
/// block, so a dropped doc comment is a drift too.
fn const_block(bytes: &[u8], name: &str) -> Option<Vec<u8>> {
    let text = std::str::from_utf8(bytes).ok()?;
    let lines: Vec<&str> = text.lines().collect();
    let def = lines.iter().position(|l| {
        // The name ends where an identifier cannot continue: a copy
        // renamed with a suffix is not this constant.
        l.strip_prefix("pub const ").is_some_and(|rest| {
            rest.strip_prefix(name)
                .is_some_and(|after| after.starts_with(non_ident))
        })
    })?;
    let mut start = def;
    while start > 0
        && (lines[start - 1].trim_start().starts_with("///")
            || lines[start - 1].trim_start().starts_with("#["))
    {
        start -= 1;
    }
    let mut end = def;
    while !lines[end].trim_end().ends_with(';') {
        if end + 1 == lines.len() {
            return None;
        }
        end += 1;
    }
    let mut block = lines[start..=end].join("\n");
    block.push('\n');
    Some(block.into_bytes())
}

/// What `check` found, one line per drifted file plus the tag lines. An
/// empty `Vec` means everything matches.
fn check_lines(sync: &Sync, given: Option<&str>, checkout: &Path, root: &Path) -> Vec<String> {
    let mut lines = Vec::new();
    let tag = given.unwrap_or(&sync.tag);
    if tag != sync.tag {
        lines.push(format!("tag: {tag} is not the recorded tag {}", sync.tag));
    }
    match tag_commit(checkout, tag) {
        Ok(commit) => {
            // The recorded tag naming another commit than the record
            // holds means the tag moved under us: every sha in the
            // record is then suspect, so say so once instead of one
            // line per file.
            if tag == sync.tag && commit != sync.commit {
                lines.push(format!(
                    "tag: {} now names {commit}, recorded {}",
                    sync.tag, sync.commit
                ));
                return lines;
            }
        }
        Err(e) => {
            lines.push(format!("tag: {e}"));
            return lines;
        }
    }
    for file in &sync.files {
        match at_tag(checkout, tag, &file.industry) {
            Ok(Some(bytes)) => {
                let found = sha_hex(&bytes);
                if found != file.sha256 {
                    lines.push(format!(
                        "{}: {tag}:{} is {found}, recorded {}",
                        file.here, file.industry, file.sha256
                    ));
                }
                // An edited copy is held to its tests, not to its bytes, but
                // it must be there: a row of a file that is gone is stale.
                match fs::read(root.join(&file.here)) {
                    Ok(here) if file.mode == VERBATIM => {
                        let found = sha_hex(&here);
                        if found != file.sha256 {
                            lines.push(format!(
                                "{}: this copy is {found}, recorded {}",
                                file.here, file.sha256
                            ));
                        }
                    }
                    Ok(_) => {}
                    Err(_) => lines.push(format!(
                        "{} ({}): this copy is missing",
                        file.here, file.industry
                    )),
                }
            }
            Ok(None) => lines.push(format!(
                "{}: {} holds no {} at {tag}",
                file.here,
                checkout.display(),
                file.industry
            )),
            Err(e) => lines.push(format!("{}: {e}", file.here)),
        }
    }
    // The law of decision 200: a hand-copied constant is its industry
    // block — docs and definition — byte for byte, or the gate stops.
    for c in &sync.consts {
        let industry = match at_tag(checkout, tag, &c.industry) {
            Ok(Some(bytes)) => const_block(&bytes, &c.name),
            Ok(None) => {
                lines.push(format!(
                    "{}: const {}: {} holds no {} at {tag}",
                    c.here,
                    c.name,
                    checkout.display(),
                    c.industry
                ));
                continue;
            }
            Err(e) => {
                lines.push(format!("{}: const {}: {e}", c.here, c.name));
                continue;
            }
        };
        let here = fs::read(root.join(&c.here))
            .ok()
            .and_then(|bytes| const_block(&bytes, &c.name));
        match (industry, here) {
            (Some(want), Some(have)) if want == have => {}
            (Some(_), None) => lines.push(format!(
                "{}: const {}: no pub const {} in the copy, only {} at {tag}",
                c.here, c.name, c.name, c.industry
            )),
            (None, Some(_)) => lines.push(format!(
                "{}: const {}: {} holds no pub const {} at {tag}",
                c.here, c.name, c.industry, c.name
            )),
            (None, None) => lines.push(format!(
                "{}: const {}: neither the copy nor {} at {tag} spells it",
                c.here, c.name, c.industry
            )),
            (Some(want), Some(have)) => lines.push(format!(
                "{}: const {} differs from {} at {tag}: the copy hashes {}, the original {}",
                c.here,
                c.name,
                c.industry,
                sha_hex(&have),
                sha_hex(&want)
            )),
        }
    }
    lines
}

/// Rewrites the record after an apply: the new tag and commit in
/// `[source]`, and the sha of every file at the new tag, in place, so
/// comments and hand-appended tables of the record survive the rewrite.
fn rewrite_record(text: &str, tag: &str, commit: &str, shas: &[String]) -> String {
    let mut doc = text
        .parse::<toml_edit::DocumentMut>()
        .expect("the record parsed once already");
    doc["source"]["tag"] = toml_edit::value(tag);
    doc["source"]["commit"] = toml_edit::value(commit);
    if let Some(entries) = doc["file"].as_array_of_tables_mut() {
        for (entry, sha) in entries.iter_mut().zip(shas) {
            entry["sha256"] = toml_edit::value(sha.as_str());
        }
    }
    doc.to_string()
}

/// Writes bytes to a path, making the parent folder as needed.
fn write_here(root: &Path, here: &str, bytes: &[u8]) -> Result<(), String> {
    let path = root.join(here);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let mut file = fs::File::create(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    file.write_all(bytes)
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// The steps of `cargo xtask sync`, run by the xtask main. The command is
/// the first argument. Returns the exit code: 0 all matched (check) or
/// the apply landed, 1 drift or a refused run, 2 a usage error.
pub fn run(args: &[String]) -> i32 {
    let Some(cmd) = args.first().map(String::as_str) else {
        eprintln!("usage: cargo xtask sync check <industry-checkout> [tag]");
        eprintln!("       cargo xtask sync apply <industry-checkout> <tag>");
        return 2;
    };
    let checkout = match args.get(1) {
        Some(c) => PathBuf::from(c),
        None => {
            eprintln!("sync {cmd}: <industry-checkout> names the tehas-industry clone");
            return 2;
        }
    };
    let root = root();
    let record_path = root.join(SYNC_TOML);
    let text = match fs::read_to_string(&record_path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("sync: {}: {e}", record_path.display());
            return 1;
        }
    };
    let sync = match load(&text) {
        Ok(sync) => sync,
        Err(errors) => {
            for line in errors {
                eprintln!("sync: {line}");
            }
            return 1;
        }
    };
    match cmd {
        "check" => {
            let given = args.get(2).map(String::as_str);
            let lines = check_lines(&sync, given, &checkout, &root);
            for line in &lines {
                println!("{line}");
            }
            i32::from(!lines.is_empty())
        }
        "apply" => {
            let Some(tag) = args.get(2).map(String::as_str) else {
                eprintln!("sync apply: <tag> names the industry tag to take");
                return 2;
            };
            match apply(&text, &sync, tag, &checkout, &root) {
                Ok(lines) => {
                    for line in &lines {
                        println!("{line}");
                    }
                    0
                }
                Err(lines) => {
                    for line in &lines {
                        eprintln!("sync apply: {line}");
                    }
                    1
                }
            }
        }
        other => {
            eprintln!("sync: unknown step {other:?}; use check or apply");
            2
        }
    }
}

/// The apply: reads every file at the new tag first and refuses the whole
/// run when one is missing, then writes the `verbatim` copies, prints the
/// upstream diff of each `edited` file, and rewrites the record. Returns
/// the lines to print, or the reasons the run refused to change anything.
fn apply(
    text: &str,
    sync: &Sync,
    tag: &str,
    checkout: &Path,
    root: &Path,
) -> Result<Vec<String>, Vec<String>> {
    let commit = tag_commit(checkout, tag).map_err(|e| vec![e])?;
    // Read everything at the new tag before writing anything, so a
    // missing file cannot leave the copy half moved.
    let mut bytes = Vec::with_capacity(sync.files.len());
    let mut errors = Vec::new();
    for file in &sync.files {
        match at_tag(checkout, tag, &file.industry) {
            Ok(Some(b)) => bytes.push(b),
            Ok(None) => errors.push(format!(
                "{} holds no {} at {tag}",
                checkout.display(),
                file.industry
            )),
            Err(e) => errors.push(e),
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let mut lines = Vec::new();
    let mut shas = Vec::with_capacity(bytes.len());
    for (file, content) in sync.files.iter().zip(&bytes) {
        let sha = sha_hex(content);
        if file.mode == VERBATIM {
            write_here(root, &file.here, content).map_err(|e| vec![format!("apply: {e}")])?;
            lines.push(format!("copied {tag}:{} -> {}", file.industry, file.here));
        } else {
            lines.push(format!(
                "{}: edited ({}), port the diff by hand: git -C {} diff {}..{tag} -- {}",
                file.here,
                file.reason.clone().unwrap_or_default(),
                checkout.display(),
                sync.tag,
                file.industry
            ));
            let diff = git(
                checkout,
                &[
                    "diff",
                    &format!("{}..{tag}", sync.tag),
                    "--",
                    &file.industry,
                ],
            )
            .unwrap_or_else(|e| format!("git diff: {e}").into_bytes());
            let diff = String::from_utf8_lossy(&diff).trim_end().to_owned();
            if diff.is_empty() {
                lines.push("  (no upstream change since the recorded tag)".to_owned());
            } else {
                lines.push(diff);
            }
        }
        shas.push(sha);
    }
    let rewritten = rewrite_record(text, tag, &commit, &shas);
    fs::write(root.join(SYNC_TOML), rewritten).map_err(|e| vec![format!("{}: {e}", SYNC_TOML)])?;
    lines.push(format!(
        "record: {SYNC_TOML} now names {tag} ({commit}) with the shas at it"
    ));
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// A scratch folder under the system's temp, unique per test run.
    fn scratch(name: &str) -> PathBuf {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "tehas-interface-xtask-sync-{}-{name}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch folder");
        dir
    }

    /// Runs git in a scratch checkout, committing with an identity that
    /// does not read the machine's git config.
    fn scratch_git(cwd: &Path, args: &[&str]) {
        let out = Command::new("git")
            .arg("-C")
            .arg(cwd)
            .args(args)
            .env("GIT_AUTHOR_NAME", "sync test")
            .env("GIT_AUTHOR_EMAIL", "sync@example.invalid")
            .env("GIT_COMMITTER_NAME", "sync test")
            .env("GIT_COMMITTER_EMAIL", "sync@example.invalid")
            .output()
            .expect("git runs");
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// The record the tests write, naming the scratch checkout's real v1
    /// tag and commit, with the two files at their v1 shas.
    fn record(checkout: &Path, sha_a: &str, sha_b: &str) -> String {
        let commit = tag_commit(checkout, "v1").expect("the scratch checkout holds v1");
        format!(
            "[source]\n\
             repository = \"tehas-app/tehas-industry\"\n\
             tag = \"v1\"\n\
             commit = \"{commit}\"\n\n\
             [[file]]\n\
             industry = \"a.txt\"\n\
             here = \"a.txt\"\n\
             sha256 = \"{sha_a}\"\n\
             mode = \"verbatim\"\n\n\
             [[file]]\n\
             industry = \"b.txt\"\n\
             here = \"b.txt\"\n\
             sha256 = \"{sha_b}\"\n\
             mode = \"edited\"\n\
             reason = \"the plan trims one line\"\n"
        )
    }

    #[test]
    fn check_reports_a_changed_verbatim_and_a_changed_edited_file() {
        let checkout = scratch("checkout");
        let here = scratch("here");
        scratch_git(&checkout, &["init", "-q", "-b", "main"]);
        fs::write(checkout.join("a.txt"), "one\n").unwrap();
        fs::write(checkout.join("b.txt"), "two\n").unwrap();
        scratch_git(&checkout, &["add", "-A"]);
        scratch_git(&checkout, &["commit", "-q", "-m", "v1"]);
        scratch_git(&checkout, &["tag", "v1"]);

        // Here: the verbatim copy as the tag holds it, the edited copy as
        // the hand port left it.
        fs::write(here.join("a.txt"), "one\n").unwrap();
        fs::write(here.join("b.txt"), "two, ported\n").unwrap();
        let text = record(&checkout, &sha_hex(b"one\n"), &sha_hex(b"two\n"));
        let sync = load(&text).expect("the record loads");

        // At the recorded tag everything matches: nothing is reported,
        // neither the verbatim nor the edited file.
        assert_eq!(
            check_lines(&sync, None, &checkout, &here),
            Vec::<String>::new()
        );

        // Industry moves: both files change, and a newer tag names them.
        fs::write(checkout.join("a.txt"), "one, upstream\n").unwrap();
        fs::write(checkout.join("b.txt"), "two, upstream\n").unwrap();
        scratch_git(&checkout, &["add", "-A"]);
        scratch_git(&checkout, &["commit", "-q", "-m", "v2"]);
        scratch_git(&checkout, &["tag", "v2"]);

        let lines = check_lines(&sync, Some("v2"), &checkout, &here);
        // The changed tag itself, the changed verbatim file and the
        // changed edited file: one line each, and the verbatim copy here
        // still matches its record, so nothing else.
        assert_eq!(lines.len(), 3, "{lines:?}");
        assert!(
            lines[0].contains("tag") && lines[0].contains("v2"),
            "{}",
            lines[0]
        );
        assert!(
            lines
                .iter()
                .any(|l| l.contains("a.txt") && l.contains("recorded")),
            "{lines:?}"
        );
        assert!(
            lines
                .iter()
                .any(|l| l.contains("b.txt") && l.contains("recorded")),
            "{lines:?}"
        );

        // And the verbatim copy drifting here is its own line.
        fs::write(here.join("a.txt"), "one, wrecked\n").unwrap();
        let lines = check_lines(&sync, None, &checkout, &here);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].contains("this copy"), "{}", lines[0]);

        let _ = fs::remove_dir_all(&checkout);
        let _ = fs::remove_dir_all(&here);
    }

    #[test]
    fn check_reports_a_missing_copy_of_either_mode() {
        let checkout = scratch("checkout");
        let here = scratch("here");
        scratch_git(&checkout, &["init", "-q", "-b", "main"]);
        fs::write(checkout.join("a.txt"), "one\n").unwrap();
        fs::write(checkout.join("b.txt"), "two\n").unwrap();
        scratch_git(&checkout, &["add", "-A"]);
        scratch_git(&checkout, &["commit", "-q", "-m", "v1"]);
        scratch_git(&checkout, &["tag", "v1"]);
        let sync = load(&record(&checkout, &sha_hex(b"one\n"), &sha_hex(b"two\n"))).unwrap();

        // The edited file is gone, the verbatim one is here.
        fs::write(here.join("a.txt"), "one\n").unwrap();
        assert_eq!(
            check_lines(&sync, None, &checkout, &here),
            ["b.txt (b.txt): this copy is missing"]
        );
        // And the other way round.
        fs::write(here.join("b.txt"), "two, ported\n").unwrap();
        fs::remove_file(here.join("a.txt")).unwrap();
        assert_eq!(
            check_lines(&sync, None, &checkout, &here),
            ["a.txt (a.txt): this copy is missing"]
        );

        let _ = fs::remove_dir_all(&checkout);
        let _ = fs::remove_dir_all(&here);
    }

    #[test]
    fn check_reports_a_missing_industry_file() {
        let checkout = scratch("checkout");
        let here = scratch("here");
        scratch_git(&checkout, &["init", "-q", "-b", "main"]);
        fs::write(checkout.join("a.txt"), "one\n").unwrap();
        fs::write(checkout.join("b.txt"), "two\n").unwrap();
        scratch_git(&checkout, &["add", "-A"]);
        scratch_git(&checkout, &["commit", "-q", "-m", "v1"]);
        scratch_git(&checkout, &["tag", "v1"]);
        fs::write(here.join("a.txt"), "one\n").unwrap();
        fs::write(here.join("b.txt"), "two, ported\n").unwrap();
        let sync = load(&record(&checkout, &sha_hex(b"one\n"), &sha_hex(b"two\n"))).unwrap();

        // v2 drops the verbatim file from the tree.
        fs::remove_file(checkout.join("a.txt")).unwrap();
        scratch_git(&checkout, &["add", "-A"]);
        scratch_git(&checkout, &["commit", "-q", "-m", "v2"]);
        scratch_git(&checkout, &["tag", "v2"]);
        let lines = check_lines(&sync, Some("v2"), &checkout, &here);
        assert!(
            lines
                .iter()
                .any(|l| l.contains("a.txt") && l.contains("holds no")),
            "{lines:?}"
        );

        let _ = fs::remove_dir_all(&checkout);
        let _ = fs::remove_dir_all(&here);
    }

    #[test]
    fn apply_copies_verbatim_prints_the_edited_diff_and_rewrites_the_record() {
        let checkout = scratch("checkout");
        let here = scratch("here");
        scratch_git(&checkout, &["init", "-q", "-b", "main"]);
        fs::write(checkout.join("a.txt"), "one\n").unwrap();
        fs::write(checkout.join("b.txt"), "two\n").unwrap();
        scratch_git(&checkout, &["add", "-A"]);
        scratch_git(&checkout, &["commit", "-q", "-m", "v1"]);
        scratch_git(&checkout, &["tag", "v1"]);
        fs::write(here.join("a.txt"), "one\n").unwrap();
        fs::write(here.join("b.txt"), "two, ported\n").unwrap();
        fs::write(
            here.join(SYNC_TOML),
            record(&checkout, &sha_hex(b"one\n"), &sha_hex(b"two\n")),
        )
        .unwrap();
        let text = fs::read_to_string(here.join(SYNC_TOML)).unwrap();
        let sync = load(&text).unwrap();

        fs::write(checkout.join("a.txt"), "one, upstream\n").unwrap();
        fs::write(checkout.join("b.txt"), "two, upstream\n").unwrap();
        scratch_git(&checkout, &["add", "-A"]);
        scratch_git(&checkout, &["commit", "-q", "-m", "v2"]);
        scratch_git(&checkout, &["tag", "v2"]);

        let lines = apply(&text, &sync, "v2", &checkout, &here).expect("apply lands");
        // The verbatim copy came fresh from the tag; the edited copy kept
        // the hand port and printed its upstream diff.
        assert_eq!(
            fs::read_to_string(here.join("a.txt")).unwrap(),
            "one, upstream\n"
        );
        assert_eq!(
            fs::read_to_string(here.join("b.txt")).unwrap(),
            "two, ported\n"
        );
        let joined = lines.join("\n");
        assert!(joined.contains("two, upstream"), "{joined}");

        // The record names the new tag and the shas at it.
        let after = fs::read_to_string(here.join(SYNC_TOML)).unwrap();
        let sync2 = load(&after).unwrap();
        assert_eq!(sync2.tag, "v2");
        assert_eq!(sync2.commit, tag_commit(&checkout, "v2").unwrap());
        assert_eq!(sync2.files[0].sha256, sha_hex(b"one, upstream\n"));
        assert_eq!(sync2.files[1].sha256, sha_hex(b"two, upstream\n"));
        // And the record at the new tag matches, so check is silent.
        assert_eq!(
            check_lines(&sync2, None, &checkout, &here),
            Vec::<String>::new()
        );

        let _ = fs::remove_dir_all(&checkout);
        let _ = fs::remove_dir_all(&here);
    }

    #[test]
    fn apply_refuses_a_tag_with_a_missing_file_without_writing() {
        let checkout = scratch("checkout");
        let here = scratch("here");
        scratch_git(&checkout, &["init", "-q", "-b", "main"]);
        fs::write(checkout.join("a.txt"), "one\n").unwrap();
        fs::write(checkout.join("b.txt"), "two\n").unwrap();
        scratch_git(&checkout, &["add", "-A"]);
        scratch_git(&checkout, &["commit", "-q", "-m", "v1"]);
        scratch_git(&checkout, &["tag", "v1"]);
        fs::write(here.join("a.txt"), "one\n").unwrap();
        fs::write(
            here.join(SYNC_TOML),
            record(&checkout, &sha_hex(b"one\n"), &sha_hex(b"two\n")),
        )
        .unwrap();
        let text = fs::read_to_string(here.join(SYNC_TOML)).unwrap();
        let sync = load(&text).unwrap();

        fs::remove_file(checkout.join("a.txt")).unwrap();
        scratch_git(&checkout, &["add", "-A"]);
        scratch_git(&checkout, &["commit", "-q", "-m", "v2"]);
        scratch_git(&checkout, &["tag", "v2"]);

        let errors = apply(&text, &sync, "v2", &checkout, &here).expect_err("missing file");
        assert!(errors.iter().any(|e| e.contains("holds no")), "{errors:?}");
        // Nothing changed: not the copy, not the record.
        assert_eq!(fs::read_to_string(here.join("a.txt")).unwrap(), "one\n");
        assert_eq!(fs::read_to_string(here.join(SYNC_TOML)).unwrap(), text);

        let _ = fs::remove_dir_all(&checkout);
        let _ = fs::remove_dir_all(&here);
    }

    #[test]
    fn check_holds_a_hand_copied_const_to_its_industry_original() {
        let checkout = scratch("checkout");
        let here = scratch("here");
        scratch_git(&checkout, &["init", "-q", "-b", "main"]);
        let attach = "/// The largest file, as sent.\npub const FILE_MAX: u64 = 1 << 20;\n";
        fs::write(checkout.join("attach.rs"), attach).unwrap();
        scratch_git(&checkout, &["add", "-A"]);
        scratch_git(&checkout, &["commit", "-q", "-m", "v1"]);
        scratch_git(&checkout, &["tag", "v1"]);
        let commit = tag_commit(&checkout, "v1").expect("v1");
        let text = format!(
            "[source]\n\
             repository = \"tehas-app/tehas-industry\"\n\
             tag = \"v1\"\n\
             commit = \"{commit}\"\n\n\
             [[file]]\n\
             industry = \"attach.rs\"\n\
             here = \"parts.rs\"\n\
             sha256 = \"{}\"\n\
             mode = \"edited\"\n\
             reason = \"the constants join the file's own parts\"\n\n\
             [[const]]\n\
             industry = \"attach.rs\"\n\
             here = \"parts.rs\"\n\
             name = \"FILE_MAX\"\n",
            sha_hex(attach.as_bytes())
        );
        let sync = load(&text).expect("the record loads");

        // The copy carries the block — docs and definition — byte for
        // byte among its own lines: nothing is reported.
        fs::write(
            here.join("parts.rs"),
            format!("use serde_json::Value;\n\n{attach}"),
        )
        .unwrap();
        assert_eq!(
            check_lines(&sync, None, &checkout, &here),
            Vec::<String>::new()
        );

        // A copy that dropped the doc comment is drift: the law names
        // the constant and both hashes.
        fs::write(
            here.join("parts.rs"),
            "pub const FILE_MAX: u64 = 1 << 20;\n",
        )
        .unwrap();
        let lines = check_lines(&sync, None, &checkout, &here);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(
            lines[0].contains("FILE_MAX") && lines[0].contains("differs"),
            "{}",
            lines[0]
        );

        // A copy that lost the constant altogether says so, as does one
        // that never had it.
        fs::write(here.join("parts.rs"), "use serde_json::Value;\n").unwrap();
        let lines = check_lines(&sync, None, &checkout, &here);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].contains("no pub const"), "{}", lines[0]);

        // A copy renamed with a suffix is no match either: a name ends
        // where an identifier cannot continue.
        fs::write(
            here.join("parts.rs"),
            "pub const FILE_MAX_X: u64 = 1 << 20;\n",
        )
        .unwrap();
        let lines = check_lines(&sync, None, &checkout, &here);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].contains("no pub const"), "{}", lines[0]);

        let _ = fs::remove_dir_all(&checkout);
        let _ = fs::remove_dir_all(&here);
    }

    #[test]
    fn load_names_a_const_entry_that_lost_its_name() {
        let checkout = scratch("checkout");
        scratch_git(&checkout, &["init", "-q", "-b", "main"]);
        fs::write(checkout.join("a.txt"), "one\n").unwrap();
        fs::write(checkout.join("b.txt"), "two\n").unwrap();
        scratch_git(&checkout, &["add", "-A"]);
        scratch_git(&checkout, &["commit", "-q", "-m", "v1"]);
        scratch_git(&checkout, &["tag", "v1"]);
        let mut text = record(&checkout, &sha_hex(b"one\n"), &sha_hex(b"two\n"));
        text.push_str("\n[[const]]\nindustry = \"attach.rs\"\nhere = \"parts.rs\"\n");
        let errors = match load(&text) {
            Ok(_) => panic!("the record loaded although the name is missing"),
            Err(errors) => errors,
        };
        assert!(
            errors
                .iter()
                .any(|e| e.contains("const #1") && e.contains("name")),
            "{errors:?}"
        );

        let _ = fs::remove_dir_all(&checkout);
    }
}
