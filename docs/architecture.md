# The architecture of the Interface

What each crate holds and how the parts join is in the plan,
[docs/plans/2026-12-13-implementation.md](plans/2026-12-13-implementation.md),
sections 4.1 and 12. This page lists where the repository departs from the
standard it follows, std5.

## Departures from the standard

### C11, items 2 and 3: the registry and the flags without tehas-flags

tehas-flags has no published package and no repository CI can fetch. Until
its packages exist both items are SHOULD, and a part may use code of its
own. Here:

- **The record** is as C11 has it: `.tehas/features.toml`, written by the
  standard's `feature` jig from one spec per feature in
  `.tehas/jigs/specs/feature/`.
- **The registries**, `crates/pages/src/features.rs` and
  `crates/pages/assets/features.pure.js`, are written from the same specs by
  a jig of this repository, `.tehas/jigs/feature-registry`, not by
  `tehas_flags generate`. `tehas-jig check` holds them to the specs. CI has
  no tehas-jig, so `crates/pages/tests/it/flags.rs` holds both to the record.
- **The flag values** are a small type, `flags::Flags`. The Interface is a
  library and reads no settings: industry reads `[flags]`, refuses what C11
  refuses (a building feature turned on in a release, a value that is not
  true or false), and hands in which features are on.

Not checked here meanwhile: that no building feature is past its
`retire-by`, which `tehas_flags check` fails on once the day has passed. The
record's dates are all 2027-03-15. Nor do the registries mark a retiring or
retired feature deprecated, or list the removed ones; there are none yet.

It ends when tehas-flags is published and its record takes the key
`replaces` (C12), which it refuses at 8fdc040: its generator then writes the
registries, and the jig goes.
