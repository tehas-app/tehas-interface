//! `cargo xtask tehas check` holds the vendored folder to its manifest and
//! pulls the tag the folder names again to show the manifest itself is the
//! release's. `cargo xtask tehas front <tag>` pins the front of that tehas
//! release, checked with the vendored release key, in
//! `vendor/tehas-front.pin`. `cargo xtask tehas kit <tehas checkout>
//! [<commit>]` takes the front-end kit from the committed files of a local
//! tehas checkout, at its HEAD or at the commit named, until a tag ships
//! it; the check fails while it does.
//! `cargo xtask web` writes the `assets.rs` of the pages, naming each
//! script and style by a hash of its bytes; `cargo xtask web check` fails
//! when one is not the one it would write. Both then check the scripts'
//! types with the pinned `tsc`, when it is there. `cargo xtask types` runs
//! that type check alone.
//!
//! This is tehas-industry's `crates/xtask/src/main.rs` at v2.1.0-beta.2
//! with what the Interface does not have yet left out: the vendored
//! folder's `pull` and its commit form, `surface`, `api-versions`,
//! `config-check`, `hop`, `quick` and the oracle's fixture stay in
//! industry (the plan's sections 3.1 and 3.2). `cargo xtask sync` is A9's:
//! unknown commands name the ticket that brings each pending step.
//!
//! A step whose files are not in the repository yet — `crates/pages/assets`,
//! which A5 moves in — prints a line with `XTASK-SKIP` and exits 0.
//! `scripts/verify.sh` counts that line as a skip and the release gate,
//! which allows no skip, fails on it, so a skip cannot hide there.

use std::process::{ExitCode, exit};

mod sync;

use xtask::{
    MANIFEST, Pin, VENDOR, check_folder, differences, kit_pin_refused, pin_refused, pull,
    pull_front, pull_kit, read_folder, root, with_kit, without_kit, write,
};

const USAGE: &str = "usage: cargo xtask tehas check
       cargo xtask tehas front <tag>
       cargo xtask tehas kit <tehas checkout> [<commit>]
       cargo xtask web [check]
       cargo xtask types";

/// The commands the gate names that this xtask does not yet run, and the
/// ticket that brings each one real.
const PENDING: &[(&str, &str)] = &[];

fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    // The sync helper (A9) is real already; it answers before the table.
    if raw.first().map(String::as_str) == Some("sync") {
        exit(sync::run(&raw[1..]));
    }
    let args: Vec<&str> = raw.iter().map(String::as_str).collect();
    let done = match args.as_slice() {
        ["tehas", "check"] => check(),
        ["tehas", "front", tag] => front_to_vendor(tag),
        ["tehas", "kit", checkout] => kit_to_vendor(checkout, None),
        ["tehas", "kit", checkout, commit] => kit_to_vendor(checkout, Some(commit)),
        ["web"] => web(false),
        ["web", "check"] => web(true),
        ["types"] => types(),
        _ => {
            eprintln!("{USAGE}");
            for (name, note) in PENDING {
                eprintln!("  {name} — {note}");
            }
            return ExitCode::from(2);
        }
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// The key to trust: the file `--key` names, or the vendored one.
fn trusted_key(key: Option<&str>) -> Result<String, String> {
    let path = match key {
        Some(k) => k.into(),
        None => root().join(VENDOR).join(xtask::KEY),
    };
    std::fs::read_to_string(&path).map_err(|e| {
        format!(
            "no trusted release key at {}: {e}; pass one with --key",
            path.display()
        )
    })
}

fn front_to_vendor(tag: &str) -> Result<(), String> {
    let pin = pull_front(tag, &trusted_key(None)?)?;
    let to = root().join(xtask::FRONT_PIN);
    std::fs::write(&to, pin).map_err(|e| format!("{}: {e}", to.display()))?;
    println!("{}: the front of tehas {tag}", xtask::FRONT_PIN);
    Ok(())
}

fn kit_to_vendor(checkout: &str, at: Option<&str>) -> Result<(), String> {
    let dir = root().join(VENDOR);
    let have =
        check_folder(&dir).map_err(|e| format!("{VENDOR} does not match {MANIFEST}:\n{e}"))?;
    let (commit, kit) = pull_kit(std::path::Path::new(checkout), at)?;
    let (manifest, files) = with_kit(&have, &read_folder(&dir)?, &kit, &commit)?;
    write(&dir, &manifest, &files)?;
    println!(
        "{VENDOR}: the kit, {} files, from tehas commit {commit}; pull a tag that ships it to repin",
        kit.len()
    );
    Ok(())
}

/// The check of the vendored folder: its files hold to its manifest, and
/// the tag the manifest names still gives exactly those files.
fn check() -> Result<(), String> {
    let dir = root().join(VENDOR);
    let mut have =
        check_folder(&dir).map_err(|e| format!("{VENDOR} does not match {MANIFEST}:\n{e}"))?;
    let Pin::Tag { tag, release, .. } = have.pin.clone() else {
        return Err(pin_refused(&have, false).unwrap_or_default());
    };
    let (want, mut files) = pull(&tag, &trusted_key(None)?)?;
    let refused = kit_pin_refused(&have);
    if refused.is_some() {
        have.files = without_kit(&have.files);
        files = without_kit(&files);
    }
    // The Interface vendors fewer files than industry does: what the
    // pages wear, while the factory's scripts, its ports crate and the
    // served API's records stay in industry (the plan's section 1). A
    // pulled file the manifest does not name is therefore not a
    // difference; every file the manifest does name must still be the
    // release's, byte for byte.
    files.retain(|path, _| have.files.contains_key(path));
    let mut diff = differences(&have, &files);
    diff.extend(refused);
    if want.commit != have.commit {
        diff.push(format!("{tag} is now commit {}", want.commit));
    }
    if !matches!(&want.pin, Pin::Tag { release: r, .. } if *r == release) {
        diff.push(format!("the {tag} tarball has changed"));
    }
    if diff.is_empty() {
        println!("{VENDOR} matches tehas {tag}");
        Ok(())
    } else {
        Err(format!(
            "{VENDOR} does not match tehas {tag}:\n{}",
            diff.join("\n")
        ))
    }
}

/// The step's target folders that are not in the repository yet. A step
/// that asks for one says [`XTASK-SKIP`] on its line and exits 0: the gate
/// counts the line as a skip, and the release gate, which allows none,
/// fails on it.
const XTASK_SKIP: &str = "XTASK-SKIP";

/// Prints the skip line and answers true when a target's source folder is
/// not in the repository yet — `crates/pages/assets`, which A5 moves in.
fn skipped(step: &str) -> bool {
    let root = root();
    let mut missing = Vec::new();
    for target in &xtask::web::TARGETS {
        for source in target.sources {
            if !root.join(source.dir).is_dir() && !missing.contains(&source.dir) {
                missing.push(source.dir);
            }
        }
    }
    if missing.is_empty() {
        return false;
    }
    println!(
        "{XTASK_SKIP} {step}: {} not in the repository yet",
        missing.join(", ")
    );
    true
}

/// Writes each crate's `assets.rs`, or with `check` only compares them.
fn web(check: bool) -> Result<(), String> {
    if skipped("web") {
        return Ok(());
    }
    let root = root();
    let mut stale = Vec::new();
    for target in &xtask::web::TARGETS {
        let want = xtask::web::text(&root, target)?;
        let path = root.join(target.generated);
        let have = std::fs::read_to_string(&path).unwrap_or_default();
        if have == want {
            println!("{} is current", target.generated);
        } else if check {
            stale.push(target.generated);
        } else {
            std::fs::write(&path, want).map_err(|e| format!("{}: {e}", path.display()))?;
            println!("wrote {}", target.generated);
        }
    }
    if !stale.is_empty() {
        return Err(format!("{} stale: run cargo xtask web", stale.join(", ")));
    }
    types_run()
}

/// `cargo xtask types`: the scripts' type check alone, as `web` runs it.
fn types() -> Result<(), String> {
    if skipped("types") {
        return Ok(());
    }
    types_run()
}

/// Checks the pages' scripts with the pinned `tsc`, when it is there.
fn types_run() -> Result<(), String> {
    use xtask::types::{TSC_VAR, TSC_VERSION, check_targets, find_tsc};
    let root = root();
    match find_tsc()? {
        Some(tsc) => {
            check_targets(&tsc, &root, &xtask::web::TARGETS)?;
            println!("the scripts pass the type check (tsc {TSC_VERSION})");
        }
        None => println!(
            "type check skipped: no tsc {TSC_VERSION}; name one in {TSC_VAR} or put it on PATH"
        ),
    }
    Ok(())
}
