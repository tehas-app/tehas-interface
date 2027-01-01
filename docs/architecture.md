# Interface (tehas-interface): the architecture

What each crate holds and how the parts join is in the plan,
[docs/plans/2026-12-13-implementation.md](plans/2026-12-13-implementation.md),
sections 4.1 and 12. This page lists where the repository departs from the
standard it follows, std5. Two lists that std6 asks for are drafted here
ahead of the move: the changing facts and their authorities (arc42 section
5, std6 R17) and the fallbacks kept (arc42 section 11, std6 R19).

## Building block view (arc42 section 5): changing facts and their authorities

**A first draft for std6 R17, not yet reviewed.** It was read from the code at
3a62256 (v2.3.2). std6 R17 asks that each fact that changes while the program
runs has one authority: the module that decides each change and owns the fact's
lifetime. Others keep views derived from it and decide no change of it. Only
facts that cross a seam are listed: between a browser and the program, or
between the program and industry over `ui.sock`. A page script named
without a folder is in `crates/pages/assets/`.

Most facts here are industry's. The program plan, section 1
([docs/plans/2026-12-15-interface-program.md](plans/2026-12-15-interface-program.md)),
keeps state, presence, the control lock, settings and every write with industry.
The program holds sessions and little else.

| Fact | Authority | Derived views | Notes and findings |
| --- | --- | --- | --- |
| A person's session on a site: signed in or not, its idle and whole time, its hand-offs to other sites | The program: `Auth` in `crates/auth/src/auth.rs` (the table at line 190, `Auth` at line 289), one per program in `State.seats` (`crates/program/src/serve.rs:94`) through `crates/program/src/sessions.rs`. Lifetime: the program's memory; a restart ends every session. | The page's `data-login` and `data-account` (`page-press.wire.js`); a press or read from another person is refused with 409 (`crates/program/src/named.rs`). | Industry does not decide a session's end. Its `signed-out` answer is input: the program ends the sign-ins by `SignIn::end_login` (`crates/auth/src/sessions.rs:62`). |
| The person's credential at the code host | Industry, calls 25 to 29 (`crates/inside/src/people.rs`). | None: the program holds a login and a random handle (`crates/model/src/people.rs`). | |
| A sign-in under way | The browser that began it: a state and a cookie marked with a key of this run (`crates/auth/src/marks.rs`). | The program keeps only which states were used. | |
| Which factories a person may read | Industry, call 27 per factory and call 5 for the list (`crates/program/src/reader.rs`). The program keeps no answer (`reader.rs:9`). | One answer shared by the streams that ask at one moment (`crates/program/src/looks.rs:116`); a page's `Seen` value, drawn anew when the stream's differs (`crates/program/src/rights.rs`, `page-seen.js`); the chat keeps tabs industry no longer lists while industry says it is still finding out (`chat.js:152`). | For review: `settled` in `reader.rs` (line 124, described from line 106) chooses between two answers of industry's on one fact, 27 and 5, "the newer word" winning. Both come from the authority; whether that is one fact with two answers is for the reviewer. |
| The annexes: names, origins, pins, whether served | Industry, call 30 (`crates/model/src/annexes.rs`, `Read` in `crates/program/src/views.rs`). | A read under way shared by the files asked at one moment (`OneRead`, `views.rs:565`); each annex's last good view list, ended by age (`Kept`, `crates/views/src/web/view_lists.rs:527`). | |
| Tickets, the queue, milestones, activity, alerts, the line, presence and the control lock, what waits | Industry (the program plan, section 1). | The chat page's store, `industry-chat.state.js`, written from the stream's events (`event`, line 302) and from press answers; the ticket page's parts, put in place from the stream and the press answers (`industry-ticket.render.js`). | No press is shown done before industry took it: the queue applies only the order the answer names (`industry-chat-queue.render.js:31`); the ticket page closes a form only on a whole answer (`industry-ticket.render.js:215`); `createOptimistic` holds only busy signs. **Second decider (low):** `industry-chat.state.js:159` sets a factory's `waiting` from a line's kind, beside the list the page reads again (`chat.js:208`). **Second decider (low):** the control holder is written by the stream (`presence`, line 266) and by press answers: `took` (line 278) writes the person's own id, not the holder the answer names (`industry-chat-talk.render.js:186`). |
| Whether a comment sent from a box was posted | Industry, which posts a key once. | The page keeps the text and its key, marked unsure, until the answer (`industry-ticket.render.js:283`, `industry-chat-talk.render.js:163`). | |
| The token use, and which colour each model holds | Industry: call 3, the live stream, and `colours` in its answer (`crates/model/src/usage.rs:204`). | The token panel. | **Second decider:** the program keeps a colour book of its own (`State.book`, `crates/program/src/serve.rs:107`; `keep_colours`, `crates/program/src/web.rs:1398`) and uses it when an answer carries no colours (`web.rs:869`, `913`, `943`). Listed in section 11 too. |
| The outcome of one press id | The program, for this run only: `Presses` (`crates/program/src/web/press/once.rs:40`), kept five minutes after the answer. | The page gives the id (`page-press.wire.js`). | |
| The version and the code host the pages name | Industry's `hello`, read at each start (`crates/program/src/lib.rs:309`). | The pages crate's statics (`crates/pages/src/pages.rs:33`, `51`), set by the program; the first value holds for the process. | A different tag stops the program, so the version cannot change under it. |
| Which features are on | Industry, which reads `[flags]` and hands them in (the C11 departure below). | `flags::Flags` in the pages crate. | |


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
- **The flag values** are a small type, `flags::Flags`. Interface is a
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
table, or none, and expects the values, the warnings or the refusal.
Interface has no code that reads one, so the cases are industry's to pass,
with Interface's registry among those it reads (F1). Until F1 lands
nobody passes them, and no setting turns a feature on.

Not done here meanwhile, as no feature needs it yet: the registries do not
mark a retiring or retired feature deprecated, nor list the removed ones
(item 8), and no test holds `[ratchet]` and `[removed]` (items 8 and 9). The
first feature that retires, is removed or ships without a seam brings them.

It ends when tehas-flags is published and its record takes the key
`replaces` (C12): the released 8fdc040 refuses it, the pending `replaces`
branch takes it. Its generator then writes the registries, and the jig
goes.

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

## Risks and technical debt (arc42 section 11): fallbacks kept

**A first draft for std6 R19, not yet reviewed.** It was read from the code at
3a62256 (v2.3.2). std6 R19 asks that a condition the code's own invariants rule
out is not handled as a case: no fallback, no invented default, no older path
kept for it. A fallback kept for a known defect names the defect and its issue.

Each row is a **candidate**: a person decides whether it is a fallback R19
means, an expected failure that stays, or code that goes. Expected failures
are left out: storage a browser blocks, a link that does not decode, a read
that times out, an industry that does not answer. A page script named
without a folder is in `crates/pages/assets/`. The invariant most rows lean
on is that industry and the program ship at one tag and refuse to run at two
(the program plan, section 2.6; "Contracts" above), so an industry that sends
less than its own release's answer cannot meet this program.

| Candidate | What it hides | Issue |
| --- | --- | --- |
| The program's own colour book: `State.book` (`crates/program/src/serve.rs:107`), used when an answer of call 3 carries no colours (`crates/program/src/web.rs:869`, `913`, `943`); `sent_colours` reads a `colours` that does not parse as none, with no word (`crates/model/src/usage.rs:230`). The comment says it is "for an industry that sends none" (`web.rs:1383`). | An industry answer without colours, which the one tag rules out, or one whose colours do not read. Either is drawn with colours the program chose. It is also a second decider under R17 (section 5). | No issue yet. |
| An answer of calls 3 and 6 without its age header is drawn with the unknown age (`crates/inside/src/client.rs:634`; `crates/program/src/web.rs:914`, `950`). `crates/model/src/reading.rs:14` reads such an industry "as one that says no more than it did before". | An industry older than tehas-app/tehas-interface#151. That issue had the program read answers without the new fields "as before" until industry filled them. | #151 brought it (closed). No issue yet for its removal. |
| The landing origin as an empty string when `State.landing` is none (`crates/program/src/web/front.rs:86`). `sites::check` refuses a `hello` with no landing site (`crates/program/src/sites.rs:149`), so none cannot happen after a start. | A missing landing origin: links from the chat and host sites would be relative and point at the wrong site. | No issue yet. |
| The address of the site a press came to as an empty string (`crates/program/src/web/press.rs:129`), where the site was picked from the same origins. | An origin that is missing for a site a request was matched to. The press id would then be held to a path without its site. | No issue yet. |
| The pages crate's version as `""` and the adapter as "the adapter" while nobody named them (`crates/pages/src/pages.rs:43`, `55`, `69`). The program names both before it binds its listener (`crates/program/src/lib.rs:309` to `317`). | A page drawn before the program read `hello`. Unverified whether another user of the pages crate still draws pages without naming them. | No issue yet. |
| A start with no sessions: `State.seats` may be none (`crates/program/src/serve.rs:94`), the listener of N1, where page paths answer 501. `run_from` (`crates/program/src/lib.rs:177`) starts it. The binary starts `run_with` (`crates/program/src/start.rs:71`); only tests call `run_from` (`crates/program/tests/it/startup.rs`, `lib.rs:474`). | An older start path kept beside the current one. Unverified whether anything outside this repository calls `run_from`. | No issue yet. |
| The chat page's defaults on the program's answers: a 200 press answer that is not JSON read as `{}` (`industry-chat.wire.js:74`); a waits answer that is not a list read as empty (`industry-chat.wire.js:123`); a stream event's activity and waits of the wrong shape read as empty (`industry-chat.state.js:263`, `291`); a 423 with no holder named as "someone else" (`industry-chat.state.js:275`); an epic without `parts` and a queue without `held` read as empty (`industry-chat-queue.model.js:64`, `175`, `223`, `256`). | Answers that break the shape industry sends. Unverified: whether industry's answers always carry these fields, which decides whether each is an invented default or a case the contract allows. | No issue yet. |
