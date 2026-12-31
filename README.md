# Interface (tehas-interface)

Interface: the UI layer of the tehas system, one of its four core
packages, beside Factory (tehas-factory), Industry (tehas-industry) and
Infra (tehas-infra).

It holds the pages people use: their models, their rendering, the front-end
files, the A2UI reader and the kit. It also holds a program,
`industry-interface`, that serves them. It asks Industry for all it shows over a
local socket, and has no setting, no secret and no store of its own.
Industry pins Interface by tag; every setting and API stays
Industry's.

The first release is v2.3.0, with the 2.3 set of tehas-factory and
tehas-industry. Industry takes the crates at that tag. The plans were
written when this was the 2.2 line; a note at the top of each says what
changed. See
[the plan](docs/plans/2026-12-13-interface.md) and
[the implementation plan](docs/plans/2026-12-13-implementation.md).

## Building

The workspace is a plain Cargo workspace: `cargo test --workspace
--locked`. The gate of the repository is `scripts/verify.sh` — the
lint for names and addresses, rustfmt, clippy with every warning an
error, the workspace's tests, the property tests at their larger
numbers, the assets' node tests, the xtask checks (the generated assets, the vendored tehas
files, the sync against the recorded industry tag), the architecture
test against its base (`TEHAS_VERIFY_BASE`, else `origin/HEAD`) and the
prototype oracle. CI runs it on every pull request, and the
release workflow before a tag, both with `GATE_STRICT=1`: no step and no
test may be skipped there. Without it a test that finds no browser or
other tool says `SKIPPED` and passes. So does the architecture test of a
tree that names no standard, or one below the standard the script
enforces: the script says `Skipped:` and runs none of the standard's
checks, and the gate prints a skip line for the step. The architecture
step fails when its time limit (`TEHAS_ARCHITECTURE_TIMEOUT`) is not a
whole number of seconds from 1 to 99999 written in ASCII digits (an
empty value fails too; unset is 120), and when the script ends well
without printing its own heading, `## Architecture test`, as a whole
line: an emptied or replaced script runs no test. `scripts/test-browser.sh` fetches the
browser CI uses and prints the path to name in `INDUSTRY_TEST_BROWSER`.
Agents: see [AGENTS.md](AGENTS.md).

Apache-2.0, see `LICENSE` and `NOTICE`.
