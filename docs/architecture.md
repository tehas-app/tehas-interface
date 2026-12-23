# The architecture of the Interface

What each crate holds and how the parts join is in the plan,
[docs/plans/2026-12-13-implementation.md](plans/2026-12-13-implementation.md),
sections 4.1 and 12. This page lists where the repository departs from the
standard it follows, std5.

## Departures from the standard

### C11, items 2 and 3: the registry and the flags without tehas-flags

tehas-flags has no published package and no repository CI can fetch. Until
its packages exist both items are SHOULD, and item 3 lets a part use code of
its own on three conditions: it keeps every other item of C11, it passes
tehas-flags' shared cases (`cases/cases.json`) with that code, and it lists
the departure here. Here:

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

- **The rules of an entry** (item 7) are checked by a cargo test,
  `crates/pages/tests/it/feature_record.rs`, in place of `tehas_flags
  check`: the same rules, and the form of `replaces` (C12). It fails once a
  building feature's `retire-by` has passed, on any commit that is tested
  after that day. N0 removed the five building features and their specs
  (tehas-app/tehas-interface#103), so the record is empty: the machinery
  stands ready for the next feature this repository takes, and an empty
  record holds the tests.

**The shared cases are not run here.** Each hands over a program's `[flags]`
table, or none, and expects the values, the warnings or the refusal. The
Interface has no code that reads one, so the cases are industry's to pass,
with the Interface's registry among those it reads (F1). Until F1 lands
nobody passes them, and no setting turns a feature on.

Not done here meanwhile, as no feature needs it yet: the registries do not
mark a retiring or retired feature deprecated, nor list the removed ones
(item 8), and no test holds `[ratchet]` and `[removed]` (items 8 and 9). The
first feature that retires, is removed or ships without a seam brings them.

It ends when tehas-flags is published and its record takes the key
`replaces` (C12): the released 8fdc040 refuses it, the pending `replaces`
branch takes it. Its generator then writes the registries, and the jig
goes.

### R4: two answers that refuse a field they do not know

A reader of another program's answer passes over the fields it does not know.
Two types do not, both in `crates/model/src/people.rs`:

- **`Exchanged`**, industry's answer of who signed in. A further field could be
  the person's token, which the program must not hold.
- **`ReadsAnswer`**, whether somebody may read a repository. A condition beside
  the word would be lost, and a plain `yes` taken from it.

Industry and the program ship at one tag and refuse to run at two (the program
plan, [section 2.6](plans/2026-12-15-interface-program.md)), so a new field
cannot meet an old reader.
