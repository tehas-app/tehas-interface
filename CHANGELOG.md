# Changelog

The Interface's changes, one section per release, newest first. The
Interface begins with this release; there is nothing before it.

## Unreleased

## [2.2.0-alpha.1] (2026-12-14)

The first release of the Interface, the UI layer leaving
tehas-industry on the 2.2 line. An alpha: no compatibility promise, no
upgrade path, and nothing installs it yet — the Industry pins these
crates by tag from its 2.2 window and serves them from its own web
server, and the first such pin lands after this tag.

Window A landed the mechanical copy from tehas-industry
v2.1.0-beta.2 (the vendored tehas front from tehas-factory
v2.1.0-beta.4), byte for byte where the plan names it verbatim; every
copied file is held to its original by the record in `sync.toml` and
`cargo xtask sync check`. The crates are `tehas-interface-a2ui`,
`tehas-interface-site`, `tehas-interface-pages` and the repository's
xtask; their tests — the node model tests, the islands' ratchet, the
browser pages, the ticket parts — run under `scripts/verify.sh`, which
CI also runs on every pull request. The release workflow re-runs it
strict, where no step may skip, and publishes this section as the
release body.

The repository follows tehas-standard std5 and keeps jigs
(`.tehas/jigs/`). Two named absences: the ticket wizard is not here —
it is dropped, owner decisions 90 through 93, with industry's own drop
in tehas-app/tehas-industry#2745 — and the pages' property suite and
vendored fixtures arrive with the first B-window sync of industry's
newest v2.1 tag.
