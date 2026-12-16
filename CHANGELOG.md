# Changelog

The Interface's changes, one section per release, newest first. The
Interface begins with this release; there is nothing before it.

## Unreleased

- **The internal API has its client: `crates/inside`, with `crates/fake-industry`**
  (N2a, tehas-app/tehas-interface#105): the calls to industry's
  `ui.sock` for endpoints 1 to 8, 30 and 32 — `hello`, the public
  documents, the reads the pages are drawn from, the annexes and the
  byte-for-byte public family — each answering a model of
  `tehas-interface-model`, with the headers of 2.3 (the request id made
  when absent, the two program-owned headers stripped on the public
  family) and the errors of 2.6: problems pass, `signed-out` is its own
  answer, and everything that says industry is not there is quiet, which
  draws the page plain. The fake is an HTTP/1.1 server on a Unix socket
  with recorded answers, the peer check of `ui.sock` on accept, and the
  three ways of std5 R6: answering, silent, oddly. `tehas-interface-model`
  gains `annexes`: names, origins, served, pins (the `Registry`'s and the
  `Vouched`'s asks). Everything here is a building step behind the one
  pair `ui-program` and sits behind `unstable-routes` until it ships
  (docs/plans/2026-12-15-interface-program.md, 2 and 5.1).
- **The program starts: `crates/program`** (N1, tehas-app/tehas-interface#104):
  the `industry-interface` binary. It reads `hello` on `ui.sock` and holds
  the versions to its own — a mismatch is a broken install and exits 78 —
  binds the people's listener `hello` names, answers `/health` with the
  word `ok` while `hello` answers, lets a request's `Host` pick its site
  (a known site answers 501 until its pages land with N3 and N5, an
  unknown one 404), and stops cleanly on a signal. No settings and no
  secrets of its own (docs/plans/2026-12-15-interface-program.md, 4.1).
- **The five building features leave the record, unshipped** (N0,
  tehas-app/tehas-interface#103): `ui-router`, `ui-files`, `ui-views`,
  `ui-signin` and `ui-door` with their specs, and the registries go empty
  with them. Their work comes back as building steps behind the one pair
  `ui-program` (docs/plans/2026-12-15-interface-program.md, 5.1). The flag
  machinery stays: the record is empty, the tests hold, and the next
  feature this repository takes writes a spec again.

## [2.3.0-alpha.5] (2026-12-15)

The release that tehas-industry takes its pages from. No page, script or
style changed since alpha.4.

- **The checks of the pages run here.** Industry checked the pages' files in
  its own gate, and stops when it deletes its copy of them. Those checks are
  in this repository's gate now: every test page is run by a test, the page
  scripts' reading of JSON and drawing of Markdown is held to its place, names
  that industry retired do not come back, and the rest of what its gate asked
  of these files. The property tests run at their larger numbers in every
  run of the gate. What did not come needs a crate or a document of
  industry's, and the count of public modules, which the API freeze at beta.1
  replaces. (#22)
- `alerts::kind_word` of tehas-interface-pages is public: industry names an
  alert in its chat with the words of the banner. (#22)

## [2.3.0-alpha.4] (2026-12-15)

This alpha adds what the Interface needs to serve tehas-industry's pages
itself: a route table, a server, the view lists and the sign-in. Industry
does not use any of it yet, so nothing changes for anyone who runs it.

The new code is unstable. Its four new crates and the page table are behind
the cargo feature `unstable-routes`, off by default, and may change in any
release.

Some words below: an annex is a part that is added to an industry, such as
Obeya, and its plant is the program that runs it.

- **Feature flags.** `.tehas/features.toml` records five features, all still
  being built and off: ui-router, ui-files, ui-views, ui-signin and ui-door.
  Industry settles the values and hands them in with `Shell::handing`. The
  page's top bar then carries them, with the APIs industry serves, and a
  page's script can read them with `flags.pure.js`. With nothing handed in,
  every page is as it was.
- **The route table**, tehas-interface-routes. The core and each annex
  register their routes, and one function makes one ordered table of them.
  No annex can take a path of the core or of another annex. What was left
  out is reported, with the reason.
- **The server**, tehas-interface-server. A router checks who may ask each
  route and calls its handler.
  - Its forwarding door is new. It passes a signed-in person's request to an
    annex's plant, signed and with a short list of headers, and passes back
    only JSON and event streams. The door writes the type and the cache rule
    of each answer itself. An open stream ends with the person's session, the
    route or the plant.
  - It also serves the files the pages load, with the answers industry gives:
    the same types, cache rules, entity tags and gzip. Only names on a fixed
    list are served. Two files are not industry's, the scripts of the feature
    flags.
- **The page table**, `routes` of tehas-interface-pages. It lists industry's
  page routes for the landing site, the chat site and a factory's host site,
  with who may ask each. Its doc names the routes that are left out. A test
  compares it with industry's source and recorded answers.
- **The view lists**, tehas-interface-views, copied from industry: what each
  annex wants shown in the menus and pages, and the site that serves an
  annex's views. The rules and limits are industry's.
- **The sign-in**, tehas-interface-auth, copied from industry: the sessions
  and cookies, the codes that pass a session between the sites, and the
  answers under `/auth`. Who can sign in is as before. It holds no code of
  GitHub's: industry hands in the exchange with the provider.

## [2.3.0-alpha.3] (2026-12-15)

The first alpha built on the 2.2 work. 2.3 alphas are tagged on branch
v2.3 and may be broken while GitHub leaves the cores.

The page models arrive in a crate of their own, tehas-interface-model: the
parts of `industry status --json` the pages draw, and what the landing page
needs beside it. The landing page and its panels (the pools, the disk, the
endpoints, the features, the liveness, the alert banners and the line) are
drawn in tehas-interface-pages from them, with the markup industry draws.

The millwright's activity and the achievements are drawn here too, from
models industry fills from its own state, with the markup industry draws. So
is the address of a ticket the two panels link to, TicketLinks.

The token panel follows: its models, read from the gate's `usage --json` and
`live --json`, and its drawing, with the markup industry draws.

The record now names a commit of tehas-industry's v22_riphub, df6bec32, in
place of the tag v2.1.0-beta.6. No file copied before differs between them.

## [2.3.0-alpha.2] (2026-12-15)

The Interface is on the 2.3 line from this release. v2.2.0 became the
release that takes GitHub out of tehas-factory and tehas-industry, and
the work planned for 2.2, the Interface with it, moved to 2.3.

The first sync of the record: every copied file now follows
tehas-industry v2.1.0-beta.6 (was v2.1.0-beta.2). The pages' tests gain
the four property suites over a vendored fast-check and pure-rand, the
chat models' tests carry the upstream security fixes' coverage, and the
record's 179 files and 4 constants are held to the new tag by
cargo xtask sync check. Two notes: the ticket wizard's arms went with
the files the drop deleted upstream (owner decisions 90 through 93),
and prototype/index.html is kept one line off the tag's bytes — the
stray brace the wizard drop left there is filed as
tehas-app/tehas-industry#2780 and returns to verbatim at the first tag
carrying the fix.

## [2.3.0-alpha.1] (2026-12-14)

Tagged first as v2.2.0-alpha.1 and tagged again as v2.3.0-alpha.1 on the
same commit, where the workspace version still reads 2.2.0-alpha.1. It
has a tag and no GitHub release. The text below is as it was written,
when the line was 2.2.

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
