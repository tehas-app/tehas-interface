# AGENTS.md

This repository follows tehas-standard std5 (`.tehas/tehas.toml`):
https://github.com/tehas-app/tehas-standard/tree/std5/std5
One pull request of its own moves it to std5 at the first std5 stamp
(the programme manager's ruling of 2026-12-13).

Rules for agents working in this repository.

## What this is

Interface (tehas-interface): the pages for people, drawn from the views the other parts
declare. It is a library, a set of files and a program. tehas-industry
takes its crates pinned by tag and serves the pages and files from its own
axum server. The program, `industry-interface` (`crates/program`), serves
them itself. It asks Industry for all it shows, over a local socket.

The work is the move of the UI layer out of tehas-industry: the plan is
`docs/plans/2026-12-13-implementation.md` (the tasks, the cut file by
file, the risks) and `docs/plans/2026-12-13-interface.md` (the programme).
The rules for moving a feature are in the private documentation
repository tehas-docs, `wiki/decisions/moving-features.md`. Tickets
are the GitHub issues of this repository, labelled by window and by
repository.

## Hard rules

1. **Mechanical copy.** The move copies tehas-industry's code as it is,
   byte for byte where the plan says verbatim. No redesign, no rewrite,
   no page moves from server-drawn to client-drawn in the A tasks. Every
   copied file is recorded in `sync.toml` with its industry path, its
   sha256 at the sync tag and its mode (`verbatim`, or `edited` with a
   one-line reason) — the sync helper of A9 checks them.
2. **Copy from a recorded commit, read only.** The copy source is a
   tehas-industry release tag, or during the 2.3 alphas a commit of its
   `v22_riphub` branch (the full sha, never the branch name), named in
   `sync.toml`. Read the tehas-industry and tehas
   clones (tehas-app/tehas-industry, tehas-app/tehas) only with `git show <tag>:<path>` and
   `git grep` at that tag or commit. Never check out, switch or commit in those
   clones: other sessions work there.
3. **No Interface crate depends on an industry crate.** Industry depends
   on Interface. Render functions are pure: inputs to `String` or
   bytes, no hyper or axum type, no `App`, no store, no clock. Models are
   `Serialize` and `Deserialize`. No industry name is compiled in: the
   version is handed in (`set_version`), the asset URL prefix is one
   constant.
4. **The 2.x contract stays whole.** Interface renders pages only;
   every public name stays Industry's. Nothing in this repository
   changes a public route, setting, command or secret of industry.
5. **Flags and pairs.** Everything new that can differ in behaviour is
   behind a feature flag, and a replacing piece names the industry piece
   it replaces; shipping the new one purges the old in the same release
   set (plan section 12). No release ever offers a person both sides.
6. **The gate.** `scripts/verify.sh` must pass before a change is
   proposed, and CI must be green on the pull request. It runs the
   standard's check, `python3 -I scripts/architecture.py --base <base>`,
   beside format, lints and tests. A reviewer also holds the change
   against the standard's rules R1 to R16: the script counts known
   patterns only. Two jobs beside
   it: run `tehas-jig check`, and the last two steps of the workflow
   `types.yml`, at the versions the workflows pin. One pull request
   per ticket; the ticket's "Done when" is its acceptance.
7. **Nothing merges on its own.** Open a pull request and stop. Merges
   are the lead's; tags need the programme manager's go. Gate files (`AGENTS.md`,
   `.github/workflows/*`, `.pi/`, `api/public-names.txt`,
   `api/inside-calls.txt`) are the lead's, approved
   by the owner. Lean takes back any edit of a protected file
   (`.pi/work.json` `lean.protectedPaths`); if the issue asks for one,
   change nothing there and say in the reply that a person makes it.
8. **No secrets in the repository**, no tokens in command lines or logs.

## Front end

Before you change a page or a view, and again in review, read the
[Modern Web Guidance](https://github.com/GoogleChrome/modern-web-guidance) 1.x
guides for the features you touch. Use existing code first, then what the
browser has natively. It is coding rule R16 of tehas-standard, which has the details.
Run its tool at an exact version, with `DISABLE_TELEMETRY=1`.

## The changelog

A change people notice gets an entry, but not in `CHANGELOG.md`, where two
open pull requests conflict. Add `changelog.d/<issue>.md`, or with no issue
the branch's name with each `/` a `-` (`fix/typo`: `changelog.d/fix-typo.md`).
Write it as the entry will read, usually one list item. The release's version
pull request runs `python3 -I scripts/collect_changelog.py`, which moves the
entries under `## Unreleased` and removes their files, and then names that
section for the version. A tag with an entry left in `changelog.d/` publishes
nothing.

## Releasing Interface

A release is a tag `vX.Y.Z` or a pre-release `vX.Y.Z-alpha.N`,
`-beta.N` or `-rc.N` on a commit of main. An alpha or a beta may be on a commit
of its minor's branch, `vX.Y`, and so may the rc and the final of a patch, once
main holds a tag of a later minor, an alpha too, and the patch holds the last
published final of its own. Keep the branch until the release is out: without it
the tag is refused. An alpha on `v2.3` may be broken, and then has a tag and no
release. An admin of the repository pushes the tag, which runs
`.github/workflows/release.yml`, which has two jobs. Each looks first where the
tag stands, who pushed it, and that it works on the tagged commit. `gate` runs the gate
strict (`GATE_STRICT=1 scripts/verify.sh`, where any step or test that is
skipped is a failure; `verify.yml` runs it so too), runs the property tests at
their larger numbers at an rc or final, and checks that no entry is left in
`changelog.d/`. `publish` runs once the gate passed, on a machine of its own:
it checks the tag against the workspace version, asks GitHub for the tag's
commit again, and publishes a GitHub
release, marked prerelease for alphas, betas and rcs, with the tag's
`CHANGELOG.md` section as its body. A final is the latest release unless a higher
one is published. There are no binaries in it.

**Before you approve a release run**, look yourself; green jobs do not show this:
the run is of the workflow `release`; its commit is the one meant to be tagged;
in your own clone, after a fetch, that commit is on `origin/main`, or on
`origin/vX.Y` for an alpha, a beta or a patch of an older minor;
`.github/workflows/release.yml` of that commit is the one you know; you read
`git log <last final>..<commit>`, and every commit in it came by a pull request
you know; the attempt is 1, or you know why not.

Before you approve a patch from `vX.Y`: the branch and the `v*` tags are
protected, and you read `git log <last final>..<commit>`; every commit in it
came by a pull request you know.

A `publish` that stopped is run again by itself, not the tag: it reads the
same commit. Look at the tag's page first. When the release stands there it is
done, though the job is red; GitHub refuses a second one for the tag. A release
that is published is never replaced; what is wrong in it is cured in the next
version.

## What is frozen

From the first beta of a minor release until its final, two things stay as they
are:

- **The calls between industry and the Interface's program.** Each call, what it
  carries and what it answers has a line in `api/inside-calls.txt`. No line goes
  or changes. What may be added stands at the head of the file: a call, and a
  field where the reader passes over one it does not know. A new kind of a field,
  or a new status of a call that is there, is a change. A test holds the file to
  the client and to our copy of industry's book of answers
  (`crates/inside/tests/it/frozen.rs`). When it is red, it names the lines. For
  one that is gone, take the change back. For one that is new and may be added, run
  `cargo test -p tehas-interface-inside --test it -- --ignored write_them`, and a
  person reads what that changes in the file: a line less is a break, whatever is
  green.
- **The pages:** their addresses, and what a person can read and do on each. The
  addresses are held by `crates/pages/tests/it/routes.rs`, and the drawn pages by
  `pages_frozen.rs` beside it.

The Rust items of these crates are not frozen. Their one user is
tehas-app/tehas-industry, which pins an exact tag.
