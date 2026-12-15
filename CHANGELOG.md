# Changelog

The Interface's changes, one section per release, newest first. The
Interface begins with this release; there is nothing before it.

## Unreleased

## [2.3.0-alpha.4] (2026-12-15)

The parts of industry's web server that the Interface takes over are all
here now: the route table, the forwarding door, the files, the view lists and
the sign-in. Each is off and nothing uses it yet. Industry's own pages are
unchanged.

The Interface keeps a feature record, `.tehas/features.toml`: ui-router,
ui-files, ui-views, ui-signin and ui-door, all still being built and so all
off. tehas-interface-pages names them in `features`, and takes the flag
values industry settles in `flags::HandIn`, through `Shell::handing`. The
shell then carries them, and the APIs industry serves, as `data-flags` and
`data-apis`, which the pages' scripts read with `flags.pure.js`. With nothing
handed in every page is as it was.

A crate of its own, tehas-interface-routes, holds the route registrations:
what the core and each part register, the door document a plant serves at
`GET /door`, and the function that makes one ordered route table of them,
with what it dropped and why. No part can take or shadow a path of the core
or of another part. It is unstable: every item is behind the cargo feature
`unstable-routes`, off by default, and nothing uses it yet.

Another, tehas-interface-server, answers for a site over that table: an axum
router that checks who may ask each route and calls the handler bound to it,
and the forwarding door, which passes a signed-in person's request under
`/annex/<name>/` to that annex's plant, signed and with a short list of
headers, and its JSON or its event stream back, with another short list. The
door writes the type and the cache rule of each answer itself, and an open
stream ends with its person's session, its route or its plant, whether or not
the browser reads. An answer passes only with a status that data needs, and
one that has no body is sent with none, whatever the plant sends. Industry
hands in who is signed in, where the plants are, the clock and the limits. It
is unstable in the same way, and nothing uses it yet.

The server crate also serves the files the pages load, with the answers
industry gives: the same paths, types, cache rules, entity tags and gzip. On
the chat and landing sites two files more are served, which industry does not
have: features.pure.js and flags.pure.js, the scripts of the feature flags.
Only the names on the fixed list are served, and nothing is read from disk.
This is for ui-files, which is still being built and off.

The core's page routes are a table, `routes` of tehas-interface-pages: for
the landing site, the chat site and a factory's host site, each route
industry answers there, with who may ask it and the name of its handler. A
test holds it to industry's server source and its recorded answers: a route
that comes, goes or is renamed there shows at the next sync, and so does an
edit of the gate or of a handler whose checks the table names, but for those
of a press on a ticket and what is checked in other files. It is behind
`unstable-routes` too, and nothing uses it yet.

A third, tehas-interface-views, holds the view lists and the annex views,
copied from industry: the poll that asks each registered annex for its list
and keeps it, the reading of a list, the views of an annex's embedded plugins
that a page may frame, and the view site that serves their files. The rules,
limits and answers are industry's. Industry hands in, over two traits, the
registered annexes and the copies it vouched for. It is unstable in the same
way, and nothing uses it yet.

A crate of its own, tehas-interface-auth, has people's sign-in, as industry
has it: the sessions and their cookies, the one-use codes between the sites,
the sign-in inside Obeya's frame, the answers under `/auth` and the gate's
for who is not signed in. Who gets in is as before. It knows no provider:
industry hands in the address that signs a person in and the trade of the
code for the person, and whether a person may read a factory's repository.
The server crate's router and door take the same sessions from it. It is for
ui-signin, which is still being built and off, and unstable as the two crates
above.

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
