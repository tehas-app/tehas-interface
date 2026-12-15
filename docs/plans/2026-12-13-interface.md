# The Interface: plan to v2.3.0

**Moved from 2.2 to 2.3 (the owner, 2026-12-14).** v2.2.0 is now the
release that takes GitHub out of tehas-factory and tehas-industry. Read
2.2 below as 2.3; the note at the top of
`docs/plans/2026-12-13-implementation.md` has the details.

Status: draft, 2026-12-13. Decided by the owner on 2026-12-13: the UI
layer leaves tehas-industry for this repository, a core package of its
own, named tehas-interface, "the Interface". The programme manager placed
it at the start of 2.2, with std5 (roadmap item `r22-interface`).

## What the Interface is

The pages for people, drawn from the views the other parts declare. It
reads the Factory's and the Industry's APIs as any outside client would.

It is a library and a set of files, not a program:

- Rust crates: the page models and their rendering, and the A2UI reader
  (from tehas-industry `crates/a2ui`).
- Front-end files: HTML, CSS, the JS models and renderers of each page.
- The kit (from tehas `host/fun/kit/`), if the 2.2 planning session moves
  it here.

tehas-industry takes the crates pinned by tag and serves the pages and
files from its own axum server. How it takes them is for the 2.2
window: industry vendors `tehas-ports` as a path crate (`cargo xtask
tehas pull`) and its `deny.toml` refuses git sources (the implementation
plan, Q2 and Q3). No new program,
unit, port, setting or secret on a host.

## What moves here, and what stays

Read at tehas-industry v2.1.0-beta.2.

| Moves to the Interface | Lines |
| --- | --- |
| `crates/workshop/assets/` (pages, CSS, JS models and renderers, their tests) | about 6.9k |
| `crates/workshop/src/pages.rs`, `fragment.rs`, `assets.rs`, the achievements, activity and liveness panels | about 2.6k |
| `crates/site`: `markdown`, `theme` | about 0.9k |
| `crates/a2ui` | about 4.2k |

Stays in tehas-industry: the axum server and its routing (`web.rs`), the
annex door and Obeya's routes, the annexes' UI plugins (`annex_view.rs`),
gathering the parts' view lists (`view_lists.rs`), sign-in
(`workshop-auth`), the host bridge, the ticket port, and every public
route, setting and command.

## The 2.x contract stays whole

The Industry's 2.x contract is add-only. Pages, their markup, scripts and
CSS class names are internal by that contract, so they may move. The rule
for the move: the Interface renders pages only, and every public name
stays the Industry's.

- The Industry keeps answering `GET /auth/frame`, `/host/*`,
  `/annex/obeya/*` and `POST /api/<factory>/messages` at its own address.
- `view-list 2.0` and `a2ui 2.0` keep their names and shapes; the
  Industry keeps their schema and version files in its `api/` through 2.x.
- `industry workshop create` and the `[workshop]` settings keep their
  meaning. New settings only with defaults.
- The upgrade from 2.1 needs nothing new on a host.
- If the kit moves here, tehas-factory pins it from this repository and
  keeps serving `/_kit/_v/<version>/` to plugin views.

What would break the contract waits for 3.0: renaming the `[workshop]`
keys, serving sign-in or `/host/*` from another address, a new required
setting, secret or unit, a changed shape of `view-list` or `a2ui`.

## The work, in order

1. **The page models.** Today `pages.rs`, `console.rs` and the
   achievements and activity panels read `workshop_sync`, the Industry's
   internal state. Define plain page models the Industry fills (from
   `wire` and the status view) and the Interface renders, so no internal
   type crosses. Most of the effort is here, and it lands in
   tehas-industry first.
2. **This repository's build**: the Cargo workspace, CI, the release
   packaging and the tag the Industry pins. `AGENTS.md`, CI and `.pi/` are
   gate files: the owner approves them in the lead's session.
3. **The move**: the crates and files above, then tehas-industry (and
   tehas-factory for the kit) point at the pinned tag.
4. **The tests come along**: the front-end property tests and the
   prototype oracle run here.

## Releases

The version line follows the set: the first release is v2.2.0, with
tehas-factory 2.2 and tehas-industry 2.2. The path is the usual one:
alphas, then betas (the API frozen from beta.1), release candidates, the
final. The Interface's own public surface starts empty and only adds
within 2.x.

## Licence

Apache-2.0, as tehas-industry (the owner, 2026-12-13), with the same
holders in `NOTICE`. Public since 2026-12-13, so tehas-industry, which is
public, can take its crates (the implementation plan, Q1).

## The standard

The Interface follows whatever tehas-standard line the 2.2 core follows
(the owner, 2026-12-13). That is std5: the 2.2 work of tehas-factory and
tehas-industry follows it from its first stamp, made when 2.2 work starts
(roadmap item `r22-std5`, tehas-app/tehas-standard#128). The repository's
`.tehas/tehas.toml` names it once that stamp exists, the same way the
other core repositories do.

## Open, for the 2.2 planning session

- The kit moving here from tehas-factory.
- tehas-standard rule A7 ("the industry serves the pages") reworded.
