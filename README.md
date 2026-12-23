# tehas-interface

The Interface: the UI layer of the tehas system, one of its four core
packages, beside the Factory (tehas-factory), the Industry
(tehas-industry) and tehas-infra.

It holds the pages people use: their models, their rendering, the front-end
files, the A2UI reader and the kit. It also holds a program,
`industry-interface`, that serves them; some of them still wait
(tehas-app/tehas-interface#108). It asks the Industry for all it shows over a
local socket, and has no setting, no secret and no store of its own. The
Industry pins the Interface by tag; every setting and API stays the
Industry's.

The first target is v2.3.0, released with the 2.3 set of tehas-factory
and tehas-industry, through alphas, betas and release candidates to the
final. The work runs in two windows: the mechanical copy (window A, this
repository alone) and the 2.3 window, where the Industry takes the
pinned crates and deletes its own copy. The plans were written when this
was the 2.2 line; a note at the top of each says what changed. See
[the plan](docs/plans/2026-12-13-interface.md) and
[the implementation plan](docs/plans/2026-12-13-implementation.md).

## Building

The workspace is a plain Cargo workspace: `cargo test --workspace
--locked`. The gate of the repository is `scripts/verify.sh` — the
lint for names and addresses, rustfmt, clippy with every warning an
error, the workspace's tests, the property tests at their larger
numbers, the assets' node tests, the xtask checks (the generated assets, the vendored tehas
front, the sync against the recorded industry tag), the architecture
test and the prototype oracle. CI runs it on every pull request; the
release workflow runs it strict before a tag, where no step may be
skipped. Agents: see [AGENTS.md](AGENTS.md).

Apache-2.0, see `LICENSE` and `NOTICE`.
