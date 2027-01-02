# Interface (tehas-interface): the architecture

What each crate holds and how the parts join is in the plan,
[docs/plans/2026-12-13-implementation.md](plans/2026-12-13-implementation.md),
sections 4.1 and 12. This page lists where the repository departs from the
standard it follows, std5.

## Departures from the standard

### C11, items 2 and 3: the registry and the flags without tehas-flags

tehas-flags has a public repository
([tehas-app/tehas-flags](https://github.com/tehas-app/tehas-flags)) and the
tag v0.1.0, and no package in crates.io, npm or PyPI. Until its packages exist
both items are SHOULD. A part may pin the tag, or use code of its own on three
conditions: it keeps every other item of C11, it passes tehas-flags' shared
cases (`cases/cases.json`) with that code, and it lists the departure here.
This repository uses code of its own:

- **The record** is as C11 has it: `.tehas/features.toml`, written by the
  standard's `feature` jig from one spec per feature in
  `.tehas/jigs/specs/feature/`. It holds one feature, `ui-program`: the
  program people meet, shipped, in place of `tehas-industry:web-server` (C12).
- **The registries**, `crates/pages/src/features.rs` and
  `crates/pages/assets/features.pure.js`, are written from the same specs by
  a jig of this repository, `.tehas/jigs/feature-registry`, not by
  `tehas_flags generate`. They list every feature by its name, and have a typed
  name only for one that is building or experimental, since only that one has a
  flag. `tehas-jig check` holds them to the specs. CI has
  no tehas-jig, so `crates/pages/tests/it/flags.rs` holds both to the record.
- **The flag values** are a small type, `flags::Flags`. No program
  reads a `[flags]` table yet, and none hands a value in: there is no
  unfinished feature, so no page has `data-flags`. The first feature with a
  flag brings the reading, with what C11 refuses (a building feature turned on
  in a release, a value that is not true or false).

- **The rules of the record** (item 7, and C12 item 1) are checked by a cargo
  test, `crates/pages/tests/it/feature_record.rs`, in place of `tehas_flags
  check`. They are the rules of v0.1.0: the keys and the state of an entry,
  what each state needs, the form of `replaces`, that an experimental feature
  replaces nothing and that no two replace the same one, and that a name under
  `[removed]` has its release and no entry. The test fails once an
  unfinished feature's `retire-by` has passed, on any commit that is tested
  after that day.

**The shared cases are not run here.** Each hands over a program's `[flags]`
table, or none, and expects the values, the warnings or the refusal.
No program reads one yet, so nobody passes the cases, and no setting turns a
feature on. The code that brings the reading passes them.

Not done here meanwhile, as no feature needs it yet: the registries do not
list the removed features. The first one that is removed brings that.

It ends when this repository takes tehas-flags, at its tag or as packages. Its
generator then writes the registries, and the jig goes.

### C7: a browser has a page in place of a problem

A browser that asks for a page gets a page in place of
`application/problem+json`, with the same status, in three cases: the program or
its sign-in is busy, a sign-in failed, or a person's right to read is still
being checked.

### Contracts: the calls between industry and the program are internal

The standard calls a private socket internal when it is between two programs of
one repository. `ui.sock` is between two programs of two repositories, industry's
workshop and Interface's program (the program plan,
[section 2](plans/2026-12-15-interface-program.md)). It is internal here all the
same, and has no reference page, no schemas and no row among the external APIs:

- **Two repositories, one release.** One tarball holds both programs, and
  industry builds with Interface at one exact tag. At its start the program
  compares that tag and the number of the calls. On any difference it does not
  start, and exits with 78.
- **So a change needs both sides and nobody else.** It may come in any release.
  From a release's first beta on the calls stand still. The plan's table (2.4) and
  the types of `crates/model` say what they are.

Two things in it are as the rule for one repository has them, and not as the rules
for an external API would:

- **There is no key.** Industry knows the program by the uid of its user, which
  the kernel tells. No other user is answered.
- **A stream ends without an event that says why.** The program does not need it:
  it asks for itself what it must know.

It ends when a program of anybody else is to use these calls.

### R4: two answers that refuse a field they do not know

A reader of another program's answer passes over the fields it does not know.
Two types do not, both in `crates/model/src/people.rs`:

- **`Exchanged`**, industry's answer of who signed in. A further field could be
  the person's token, which the program must not hold. One field, `account`, may
  be missing, so both forms of the answer are read.
- **`ReadsAnswer`**, whether somebody may read a repository. A condition beside
  the word would be lost, and a plain `yes` taken from it.

Industry and the program ship at one tag and refuse to run at two (the program
plan, [section 2.6](plans/2026-12-15-interface-program.md)), so a new field
cannot meet an old reader.

### Repository, section 7: where a patch's tag stands

The standard has a candidate and a final tagged on the default branch, patches
too (std5 `repository.md`, section 7, "Where a tag stands").

Here a patch of an older minor may be tagged on that minor's branch, named
`vX.Y`, once the default branch holds a tag of a later minor, an alpha too. A
fix for the older minor then has no other place to stand. The patch has the last
published final of its minor among its ancestors, and its fixes are on the
default branch too where they apply. The branch is protected as the default
branch is: changes by reviewed pull request, no force push, no deletion. No
patch is released from a branch that is not protected in this way.

The release workflow checks the place from the tags, the published releases and
the history. It cannot check the protection of the branch and of the `v*` tags,
which are rules on the code host, nor that a fix is on the default branch as
well. The person who approves the release does: they read `git log <last
final>..<commit>`, and every commit in it came by a pull request they know.

What ends the departure: an edition of the standard that allows this place.

### Repository, section 7, and our own freeze: the one menu of 2.4.0

The standard lets a release candidate take only fixes and reductions
(`std5/repository.md`, section 7), and a fault that breaks no feature, upgrade,
security or release procedure goes to the first patch. `AGENTS.md`, "What is
frozen", keeps what a person can read and do on each page as it is from the
first beta to the final. The one menu (tehas-app/tehas-interface#270) came behind
v2.4.0-rc.1 all the same, with a second candidate.

Why: the front page, the chat and a ticket's page showed two bars with different
entries, Sign out stood on those three pages alone, and the releases had no way
back. The owner of the project chose to cure it before 2.4.0, so that people
learn one menu and not two within one minor release.

What holds it in bounds: every address stays, and every call in
`api/inside-calls.txt`. Releases and milestones moved into the row of their
factory, and the room is no longer in the menu; it is at its address as before.

What ends the departure: the final v2.4.0. From then on both rules hold again
with no exception, and the next change of the menu waits for a minor release.

### Repository, section 8: build provenance

The standard asks that a release workflow whose output a host trusts makes
provenance of SLSA v1.1 Build Level 2 or better for it: signed, from a hosted
build platform (std5 repository.md, section 8).

No release carries provenance yet. A release of Interface has no packages:
it is its tag and its notes, and what uses it pins the tag's commit. Industry
builds Interface's crates and its program from that commit into its own
packages.

What this leaves uncovered: there is no statement, signed by the build platform,
of which commit, which workflow and which machine a release went through. Who
wants to know that must trust the project or run the checks again.

What ends the departure: industry's release workflow makes this provenance for
every package that a host installs, Interface's program in it, and says how
to check it. The ticket for it is tehas-app/tehas-factory#5950.

### Repository, section 3: the jobs `types` and `jigs`

The standard has every module that a person writes checked by the one pinned
checker of its language in a job named `types` (std5 `coding.md`, R12, and
`repository.md`, section 3). Here the job checks the Python and the shell
scripts. Like `verify` and `jigs`, it runs on a runner of our own, so it leaves
out a pull request from a fork. Clippy, with every warning an error, and `tsc` over the pages' scripts
run on the same pull requests, but in the job `verify`, as steps of
`scripts/verify.sh`. A second run would build the workspace once more and find
the same. This ends when the standard says that such a checker may stand in
another job.

The standard also has the jobs of a pull request run with no network. These two
download their programs on each run: `jigs` the pinned `tehas-jig`, and `types`
pip, mypy with what it needs, and shellcheck. Each is held to its sha256 before
it runs, and none needs a token. `jigs` also fetches the standard's latest stamp,
which has no sum, since this repository follows the line `std5`. It ends for the
programs once the runners bring them, and for the stamp only if this repository
freezes one.
