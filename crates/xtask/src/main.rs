//! The placeholder `xtask`, until A3 copies the real one from
//! tehas-industry at v2.1.0-beta.2 (`crates/xtask/src/web.rs` for `web`,
//! the pull functions of `crates/xtask/src/lib.rs` for `tehas front` and
//! `tehas kit`, `crates/xtask/src/types.rs` for `types`) and A9 adds
//! `sync`. The stub exists so the workspace has its member and so
//! `cargo xtask <cmd>` says which ticket brings each step: a gate step
//! this stub answers for is a no-op that says so on the line. A3 and A9
//! replace this file.

use std::process::exit;

/// The commands the gate names, and the ticket that makes each one real.
const PENDING: &[(&str, &str)] = &[
    (
        "web",
        "A3 brings it (web and web check, from industry's crates/xtask/src/web.rs)",
    ),
    (
        "tehas",
        "A3 brings it (tehas front and kit pulls with the manifest check, from industry's crates/xtask/src/lib.rs)",
    ),
    (
        "types",
        "A3 brings it (from industry's crates/xtask/src/types.rs)",
    ),
    ("sync", "A9 brings it (the sync helper and sync.toml)"),
];

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(cmd) = args.next() else {
        eprintln!("xtask: no command. Pending steps:");
        for (name, note) in PENDING {
            eprintln!("  {name} — {note}");
        }
        exit(2);
    };
    match PENDING.iter().find(|(name, _)| *name == cmd) {
        Some((_, note)) => {
            println!("xtask {cmd}: the A1 stub answers, nothing checked; {note}");
            exit(0);
        }
        None => {
            eprintln!("xtask: unknown command {cmd}");
            exit(2);
        }
    }
}
