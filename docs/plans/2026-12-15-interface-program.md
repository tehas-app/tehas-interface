# The Interface as its own program, beside the Factory and the Industry

Status: draft
Date: 2026-12-15. Issue #62.

**Goal:** a design for the owner and tehas-pm7 to decide on. The Interface
becomes a core package in the full sense: its own program and service on a
host. It owns everything people meet. tehas-industry keeps its state and
answers the program over an internal API. The work runs beside tehas v2.2.
Nothing here is built yet.

What was read:

- this repository at `v2.3.0-alpha.5` (26fb154);
- tehas-industry at 478a4422, the B6 commit, where industry draws its pages
  through `crates/workshop/src/ui.rs` (read only);
- the RipHub plan for v2.2.0, sections 1 to 8;
- the issues of this repository named below, with their comments.

Industry paths below are at 478a4422.

## 0. The owner's words, and what they change

- "interface should be just for the user facing functionality, everything in
  there is internal" (2026-12-15).
- Asked whether the Interface is a core package: "it should be". Asked
  whether that can run beside v2.2: "can we do that in parallel with v2.2
  work?" (2026-12-15).
- v2.2 is only RipHub: GitHub out of the Factory and the Industry. The
  Interface is 2.3. Its alphas are built on industry's `v22_riphub` and may
  be broken on their branch. It stays alpha at least until 2.2 is in its
  betas (`docs/plans/2026-12-13-implementation.md` lines 3 to 25).

What this changes in today's text:

- These places say the Interface is a library, with "no server of its own"
  and "no new program, unit, port": README lines 8 to 10, AGENTS.md lines 13
  to 16 and 73 to 75, and `docs/plans/2026-12-13-interface.md` lines 30 to
  31. This design replaces that. AGENTS.md is a gate file, so the lead edits
  it once the design is accepted.
- The implementation plan's end state, section 8.1 (lines 543 to 562) and
  stage E6 (line 633), becomes the target of 2.3, not of 2.5 or 3.0.
- tehas-standard std5 A7, "the industry serves the pages", needs new words
  (Q5 of the implementation plan, line 649).

## 1. The boundary

### What the program owns

- **The people's listener.** This is the address that `[workshop] listen`
  names. Caddy sends `industry.`, `chat.`, `<factory>-host.` and
  `<annex>-view.` to it (`crates/service-containers/src/names.rs` lines 191
  to 260).
- **Every page and its route**: the 41 handlers of the core page table
  (`crates/pages/src/routes.rs` from line 128), on the landing, chat and host
  sites.
- **Every file** the pages load (`h_asset` and `h_ticket_asset` in
  `crates/server`).
- **The views**: the poll of the view lists, and each annex's view site
  (`crates/views`).
- **Sign-in and sessions**: the sessions, cookies, hand-off codes and frame
  sessions (`crates/auth`). Also who is at a chat's controls
  (`crates/auth/src/presence.rs`).
- **The door** from a person's browser to a plant (`crates/server`, R2).
- **The seams of its own flags.** Industry hands it their values.

### What stays industry's

- **State**: the store (`chat.db`), the board, the queue, tickets,
  milestones, activity, achievements, the factories' MCP, pi and the
  assistant.
- **Settings and secrets.** Industry reads `industry.toml` and the secrets
  directory. The program reads neither.
- **Every write to the code host**, as the person or as the App.
- **The annex API** (R5), and Obeya's routes until R7 deletes them.
- **The gateway**, `/<pool>/v1/*` (the implementation plan, section 11).
- **The factory dashboard's bridge**, `/host/*`, until 3.0 (line 638).
- **Its public routes that sit on the people's sites**: the senders'
  messages, `/annex/obeya/*`, `/host/*` and `/health` (industry
  `docs/contract.md` lines 205 to 215). The program stands in front of them
  and passes them on unchanged (2.6).

### Options

- **B1. Pages only.** This is today, at B6: industry serves, and the
  Interface is a library. It is not what the owner asked for.
- **B2. Pages and the listener, with state behind an API.** This design.
- **B3. B2 and the gateway's public face.** The gateway has outside callers.
  It runs on the host with the App's key (the RipHub plan, section 12, key
  placement "A"). It is not user facing.

**Recommendation: B2.** It follows the owner's line. What people meet is the
program's. Every operation, credential and public API stays industry's. The
program has nothing public of its own. Its routes are pages, and the few
public routes on its sites are industry's, passed through.

`/auth/frame` is the one public route the program answers itself (industry
`docs/contract.md` line 212). It keeps its path and behaviour. Its surface
row stays in industry's list, and a test holds that row to the program's
table (N11).

## 2. How the program gets industry's data

### 2.1 What the pages need today

This is read from `web.rs` (8,003 lines) and `ui.rs` (339 lines) at
478a4422. Outside Obeya's routes there are 46 handler endpoints:

- 27 reads: 11 pages, 11 JSON answers, and 5 files or redirects;
- 3 event streams, on 5 routes;
- 8 writes of state;
- 7 sign-in handlers;
- 1 annex view site.

| Pages and routes | What they need of industry | Kind |
| --- | --- | --- |
| Landing, its panels, `/usage.json`, `/live` | `board.status` (`wire::View`), `known`, tabs, activity, achievements, usage, live lines | read, stream |
| A factory's page, its `usage.json` and `live` | the same, for one factory | read, stream |
| Milestones page and JSON; Releases page and JSON | `milestones.setups` and `milestones.read`; for releases, their public part | read |
| Press a milestone | a write as the person, then a wake of the loop | write |
| Ticket pages (landing, chat, host) | `tickets.setups` | read |
| `ticket_json`, `ticket_events` | the issue (cached), the factory's MCP floor, the store's chat and presses, the assistant's state | read, stream |
| `ticket_say`, `ticket_act` | the store, attachments, the assistant, presses as the person, the queue | write |
| Chat page, `factories`, `lines`, `events` | tabs, waits and repositories; the store; the board's changes; presence | read, stream |
| `queue`, `waits` | the store's order, the tab's sync | read |
| `say`, `press_wait`, `move_queue`, `control` | the operator check, the control lock, the store, pi's input, the queue | write |
| Sign-in (`/auth/*`) | the provider's exchange; the person's token, kept for writes | write |
| View sites, view lists | the annex registry, the pins, the vouched copies on disk | read |
| Senders' messages, `/health`, `/host/*`, `/annex/obeya/*` | industry's own | industry's |

`ui.rs` already turns most of this into the Interface's models:

- `status`, by a JSON round trip (line 42);
- usage (line 220) and live lines (line 251);
- line rows (line 62) and known (line 96);
- ticket links (line 113) and activity (line 121);
- achievements (lines 183 to 216).

These models (`crates/model`) are the API's payloads. Most of the shape
work is done.

### 2.2 Transport

- **T1. A Unix socket** in the workshop container, served by
  `industry-workshop`: for example `/run/industry-workshop/inside.sock`.
  Only the program's user may connect. The directory's group and mode admit
  it, and the peer's uid is checked on accept (`SO_PEERCRED`).
- **T2. Loopback TCP.** Any local process can connect to it, so it needs a
  token. That is a new secret, and a new port.

**Recommendation: T1.** It needs no port, no setting and no secret. The
path is fixed, not a setting. The socket carries HTTP/1.1, as hyper serves
it. So the same problem shapes, statuses and event streams work as on the
web.

### 2.3 Shape

- **Public documents as they are.** Where industry already publishes a
  document, the API answers that document: `industry status --json`
  (`"api": 2`), and the gateway's `usage --json` and `live --json`. The
  program reads them with the model crate's types.
- **Model types for the rest.** Every other answer is a type of
  `crates/model`, `Serialize` and `Deserialize`. Industry depends on the
  Interface and fills them, as `ui.rs` does today. There is no schema file:
  both sides compile the same crate at the same tag.
- **Writes** are `POST` with a small JSON body. The answer is the JSON the
  page's script reads today, so the scripts do not change.
- **Streams** are `text/event-stream`, passed event by event. The program
  relays them with the door's stream code (`crates/server/src/stream.rs`).

### 2.4 The endpoints

Every endpoint is under `/v1` on the socket. "Person" means the call acts
for a person (section 3).

| # | Endpoint | Person | Answers | New? |
| --- | --- | --- | --- | --- |
| 1 | `GET /v1/hello` | | versions, origins, factories, flags and APIs, limits | new |
| 2 | `GET /v1/status` | | `industry status --json` | public |
| 3 | `GET /v1/usage` | | the gateway's `usage --json` | public |
| 4 | `GET /v1/live` (stream; `?factory=`) | | `live --json` lines | public |
| 5 | `GET /v1/known` | | `model::Known` and the ticket setups | new |
| 6 | `GET /v1/activity` | | `model::activity::Kept` | new |
| 7 | `GET /v1/achievements` | | `model::achievements::Kept` | new |
| 8 | `GET /v1/line` | | `model::LineRows` | new |
| 9 | `GET /v1/factories` | yes | the chat's tabs, waits and repositories | new |
| 10 | `GET /v1/f/{f}/milestones` | yes | the milestones JSON | new |
| 11 | `GET /v1/f/{f}/releases` | | the public part of the releases | new |
| 12 | `GET /v1/f/{f}/ticket/{n}` | yes | the ticket view | new |
| 13 | `GET /v1/f/{f}/ticket/{n}/events` (stream) | yes | its changes | new |
| 14 | `GET /v1/f/{f}/lines?since=` | yes | the chat's lines | new |
| 15 | `GET /v1/f/{f}/events` (stream) | yes | lines, queue, activity, waits | new |
| 16 | `GET /v1/f/{f}/queue` | | the order of work | new shape |
| 17 | `GET /v1/f/{f}/waits` | yes | the waits | new |
| 18 | `POST /v1/f/{f}/milestones` | yes | a press | new |
| 19 | `POST /v1/f/{f}/ticket/{n}/say` | yes | a line said | new |
| 20 | `POST /v1/f/{f}/ticket/{n}/act` | yes | a press on a ticket | new |
| 21 | `POST /v1/f/{f}/say` | yes | the operator's word | new |
| 22 | `POST /v1/f/{f}/waits` | yes | a wait pressed | new |
| 23 | `POST /v1/f/{f}/queue` | yes | a move | new |
| 24 | `POST /v1/f/{f}/control` | yes | control taken | new |
| 25 | `POST /v1/people/link` | | the provider's sign-in address | new |
| 26 | `POST /v1/people/exchange` | | the person, for a code | new |
| 27 | `GET /v1/people/reads/{f}` | yes | whether this person may read the repository | new |
| 28 | `DELETE /v1/people` | yes | the person signed out | new |
| 29 | `GET /v1/annexes` | | names, origins, served, pins, door keys | new |
| 30 | `POST /v1/annexes/{name}/admit` | | an annex's key and grant, checked | new |
| 31 | `ANY /v1/public/...` | | industry's public routes, passed (2.6) | public |

**There are 31 endpoints.** 4 answer what is public already: endpoints 2, 3
and 4, and the family at 31. The other 27 are new:

- 13 reads, 3 of them streams;
- 7 writes;
- 4 for people;
- 2 for annexes;
- 1 to start.

Obeya's 28 routes are not here. They stay industry's and go to the annex
API (R5).

The door keys in endpoint 29 are the keys derived for the door (HKDF of the
annex key, label `door`; `crates/server/src/lib.rs` lines 34 to 39). The
annex keys themselves do not leave industry.

Not verified: whether presence (`tab.presence`) should move into the
program, or the control lock stay industry's. This design keeps the lock in
industry (endpoint 24), because `say` and `press_wait` check it there.

### 2.5 Errors, versions, who may call

- **Errors** are RFC 9457 problems, the one shape industry uses (#2093). The
  program maps them:
  - 401 ends the person's session;
  - 403, 404, 409, 423 (the control lock) and 429 pass to the page;
  - 503, or no socket, draws the page plain with a line that industry is not
    answering. It never blocks the sign-in (UI layer rule 4, fail to plain).
- **Versions.** Both sides come from one industry tarball and one pinned
  Interface tag (section 4.4), so they never differ on a host. `hello` says
  industry's version, the Interface tag it pinned, and the API's version. On
  a mismatch the program stops with 78, which only a broken install gives.
  The API is internal: it may change in any release, with both sides.
- **Who may call.** The socket's directory admits the program's group, and
  the peer's uid must be the program's user. Calls for a person are also held
  by section 3. Industry keeps its own checks: the operator, the control
  lock, the sender's key, the reader's right. The program's audience checks
  come first and do not replace them.

### 2.6 Industry's public routes on the people's sites

The program owns the listener, so it stands in front of these routes. It
passes each to endpoint 31 byte for byte, with `Host`, method, path, body and
the headers the route needs:

- the senders' messages;
- `/host/*`, on the factory site;
- `/annex/obeya/*`, until R7;
- `/health`. The program answers `ok` itself, and only while the socket
  answers.

This is not an address kept for its own sake (the implementation plan,
section 8.1). These routes are public, and they keep their addresses. Each
leaves the pass-through with its route: `/annex/obeya/*` at R7, `/host/*` at
3.0.

Two other ways were looked at. Caddy could send these routes to industry
directly, but that needs a second port, a Caddy change and a new setting.
Industry could keep a TCP listener of its own, which adds a port. Both add
to the host. **Recommendation: the pass-through.**

## 3. Sessions and sign-in

### 3.1 Where sessions live

Sessions live in the program's memory, as they do in industry today. The
cookie holds a random id. Nothing is signed, and there is no cookie key
(`crates/auth/src/lib.rs` lines 27 to 29; industry
`crates/workshop-auth/src/auth.rs` lines 4 to 6). A restart signs everyone
out, as today. Keeping sessions across a restart would need a key, and is
not part of this design.

### 3.2 How industry knows the person

- **P1. A person handle.**
  - At sign-in industry makes the person (endpoint 26). It answers with the
    login and a random handle.
  - The program keeps the handle in the session. It sends
    `x-industry-person: <handle>` on every call that acts for the person.
  - Industry keeps the person's provider token under the handle, as
    `People::hold` does today. The token never reaches the program.
  - Signing out deletes the handle (endpoint 28).
- **P2. A signed header**, as the door signs: an HMAC over the method, path,
  time and login. It needs a shared key, so a new secret or a generated
  file.
- **P3. The program states the login**, and industry trusts it on the
  socket's peer check alone.

**Recommendation: P1.** It needs no key. The token stays with the process
that writes as the person. A program that went wrong could act only for
people signed in now, not for any login it names. The peer check (2.5) stays
under it.

### 3.3 The exchange with the provider

The program implements the `Exchange` and `Readers` traits
(`crates/auth/src/seams.rs` lines 17 and 54) over endpoints 25 to 27.
Industry does the exchange behind them:

- today, with the App's client secret in the workshop's secrets;
- in 2.2, through the gateway's exchange (RipHub units I-P15a and I-P15b;
  DS1, the credential port). By the owner's key placement "A", the App's key
  stays in the gateway.

Either way the program holds no App credential. Industry keeps the login
check by the provider's rule and the words of a failed sign-in (the comment
on #60).

### 3.4 Frame sessions for annexes

`/auth/frame` makes a one-use code for Obeya's page, in the program
(`crates/auth`). Obeya trades the code at `POST /annex/obeya/take`, with its
key.

- The program answers `take` and `signout` itself. It asks industry to check
  the annex's key and grant (endpoint 30), then calls `SignIn::take_frame`.
- The frame session lives in the program.
- Every other `/annex/obeya/*` call carries `x-industry-session`. The
  program resolves it to the person's handle, and passes the call to
  industry with the handle.

So industry never sees a session id or a cookie. After R7 the same holds for
the annex API's `people`.

### 3.5 Readers and admins

`reads` is asked every 5 s for each open stream (the comments on #45). So
industry keeps each answer for up to five minutes per person and factory, as
today. Nobody is an admin (`seams.rs` line 59; #60). The `admins` audience
waits for a list of admins.

## 4. The host

### 4.1 Where it runs

- **H1. In the workshop container, as its own unit and user.** The
  container already holds the people's listener and the annex view copies
  (`crates/service-containers/src/workshop.rs` line 75). Caddy goes on
  sending the same names to the same address.
- **H2. In a container of its own.** It is better isolated. But it needs a
  new container, a new address and new Caddy targets, and the socket would
  cross containers.
- **H3. On the host.** It is nearer the gateway and further from the state,
  and Caddy changes.

**Recommendation: H1.**

### 4.2 Under H1

- **Program:** `industry-interface`. It is pushed into the container with
  the workshop's programs (`PROGRAMS`, workshop.rs line 152).
- **User:** `interface`, a system user with no shell. It is not
  `millwright`, who runs pi. It is in a group that may open the socket's
  directory.
- **Unit:** `industry-interface.service` in `deploy/workshop/`, with
  `After=` and `Requires=` on the workshop, and `Restart=always`. `workshop
  create` writes it as it writes the other units (workshop.rs lines 840 to
  879).
- **Listener:** the program binds `[workshop] listen`, which `hello` hands
  it. `industry-workshop` binds the socket instead. The port is the same, so
  Caddy and `names.rs` do not change.
- **Files it reads:** none of the settings and no secret. The socket path is
  compiled in. The annex view copies under `/var/lib/industry-annex-views`
  are root's and read only. The program reads them as the `Vouched` trait
  asks (`crates/views/src/seams.rs` lines 32 to 55). Not verified: that a
  user other than `millwright` can read the copies today.
- **What moves off the people's port:** the millwright's and pi's calls to
  `/api/<f>/queue` on the loopback (`INDUSTRY_WORKSHOP_LISTEN`; industry
  `crates/workshop/src/config.rs` line 95). They are our own callers, so they
  move to the socket in the same release, with no alias.
- **Logs:** stderr to the journal, beside the workshop's: `incus exec
  workshop -- journalctl -u industry-interface`.
- **Health:** systemd restarts the program. `/health` says `ok` only while
  both processes answer. `workshop create` checks that the unit is active,
  as it checks the workshop's.

This meets the E6 condition (the implementation plan, line 633): no new
setting and no new secret. It does add a unit and a user, which industry
makes itself (decision 2 in section 7).

### 4.3 Upgrades

`industry upgrade` installs the programs, then runs `workshop create`
(industry `crates/industry-host/src/upgrade.rs` lines 945 to 1024).
`workshop create` writes the units and restarts what changed.

- **From 2.1 or 2.2 to 2.3.** The release carries `industry-interface`, as a
  `host` line in `crates/industry/src/release-programs`. `workshop create`
  pushes it and writes its unit. It restarts the workshop on the socket,
  then starts the program on the port. There are a few seconds with no
  pages. People sign in again, as after any restart today.
- **When the workshop step fails.** Today a failed workshop step does not
  roll the host back. It reports, and asks for `workshop create` again. That
  stays.
- **Going back to an older tag** with `industry upgrade --force` runs the
  older `workshop create`, which does not know the new unit. So:
  - 2.3's `create` gains a list of units it removes when they are not
    wanted;
  - 2.3 removes its own unit when `ui-program` is off.
  - Not solved: going back below 2.3. The older `create` leaves the unit
    running on the port. It needs a note in the release text, or a patch
    release of 2.2 that knows the unit.
- **The hop.** B8's `cargo xtask hop 2.1` gains the program's start on a
  2.1 state directory (N12).

### 4.4 Releases

- **R1. Inside industry's tarball.**
  - The Interface holds the program's code, its unit template and its tests.
  - Industry's workspace builds the binary from the pinned tag, as it builds
    every program.
  - Industry's release workflow signs the tarball with industry's minisign
    key.
  - So there is one trust root and one download, and the versions cannot
    drift apart. RipHub does the same for the plugin (DS8: "the plugin ships
    inside the core's signed tarball").
- **R2. A release of its own**, from this repository. It needs binaries, a
  signing key and an upload. `industry upgrade` would fetch two artefacts and
  keep their versions in step.

**Recommendation: R1 for 2.x.** It needs no new key, no new secret and no
new step of the owner's. The owner's part stays industry's release, as it
is. The Interface keeps its source tags and its GitHub releases with no
binaries (AGENTS.md line 73). R2 can come at 3.0, if the Interface is to run
without an industry.

Under R2 these steps would be the owner's alone: make the signing key pair,
set its secret and the upload's credentials on this repository, and approve
the release environment. Under R1 nothing new is the owner's.

## 5. What is skipped from today's plan

### 5.1 Why skip

Today's plan builds each piece twice:

- R4, U1b, U2b and U3b mount the Interface's crates inside industry's server,
  and purge industry's pieces one by one. R8 mounts the door there.
- U4 then moves all of it out again, into a program.

So each piece would be bound to `App` twice: first as in-process traits,
then over the internal API. Going straight to the program writes each binding
once, against the API.

### 5.2 How, with the rule of one

- **Built piece by piece in alphas.** Each piece is behind its flag:
  `ui-router` (the pages), `ui-files`, `ui-views`, `ui-signin`, `ui-door`,
  and `ui-program` (the program owns the listener). All are `building`: off,
  and refused in a release build. So no released industry offers anything
  twice.
- **Off means today.** `industry workshop create` writes the program's unit
  only when `ui-program` is on. With it off, industry serves as it does at
  B6.
- **They ship together.** The release that ships `ui-program` ships the
  other five on with it. In the same set it purges industry's side
  (the implementation plan, section 12.2): `web-server`, `web-router`,
  `web-files`, `web-views`, `web-signin`, the `workshop-auth` crate, and the
  page half of `web.rs` and of `ui.rs`. A program that served some pages
  while industry served others would put both sides in one release, or need
  a forwarding shim. Neither is allowed.
- **So the flags order the work.** They let each piece be tested on and off.
  They do not ship apart. If one piece is not ready, `ui-program` waits for
  the next minor, and that release stays at B6.
- **`ui-program` is the Interface's feature**, since it starts with `ui-`.
  It is recorded with `replaces = "tehas-industry:web-server"`. It is not in
  the record yet: F2 recorded five (`.tehas/features.toml`).

### 5.3 The new tasks

Sizes are as in the implementation plan: S is under 300 lines written, M is
300 to 1,000, L is over 1,000. The tasks are in the table below.

N1 to N8 are the Interface's. N9 to N12 are industry's. N13 is tehas-e2e's.

The estimate is about 7,500 lines written, about 2,500 of them in N3, mostly
ported. About 12,000 lines are deleted from industry at N11. These are
estimates from sections 1.3 and 12.6 of the implementation plan, not
measured.

## Tasks

| Task | What | Done when |
| --- | --- | --- |
| N1 | Interface, M. `crates/program`, the binary. It starts on the socket, reads `hello`, binds the listener, picks the site by `Host`, and stops cleanly. It reads no settings and no secrets. Depends on nothing | it starts against a fake industry and answers `/health`; it exits 78 on a version mismatch |
| N2 | Interface, L. `crates/inside`: the API's client and its types (2.4). `crates/fake-industry`: a socket server with recorded answers, for tests. After N1 | each endpoint round-trips its model; the fake serves every endpoint |
| N3 | Interface, L, `ui-router`. The 41 page handlers in the program over N2, ported from `web.rs`, with the checks each `Handler` names (the comment on #42). After N2 | the route snapshots and `pages-frozen.json`, copied by the sync, pass against the program over the fake |
| N4 | Interface, S, `ui-files`. U1a's handlers mounted in the program. After N1 | the asset cases of the route snapshots pass |
| N5 | Interface, M, `ui-views`. `Registry` over endpoint 29; `Vouched` over the folder on disk (the comment on #57). After N2 | U2a's tests pass through the program |
| N6 | Interface, M, `ui-signin`. `Exchange` and `Readers` over endpoints 25 to 28; handles in the sessions; frame sessions and `take` (3.4). After N2 | U3a's tests pass through the program; a fake provider signs a person in and out |
| N7 | Interface, M, `ui-door`. `Plants` over endpoint 29; the door documents polled; R8's notes kept (the comments on #45). After N2 | R2's tests with a fake plant pass through the program, behind a TLS proxy and over HTTP/2 |
| N8 | Interface, S. The pass-through of industry's public routes (2.6). After N1 | the senders', `/host/*` and `/annex/obeya/*` cases of the route snapshots pass through the program to the fake |
| N9 | industry, L, `ui-program`. The socket and its endpoints in `industry-workshop`, over `App`, with the peer check and the person handles. The millwright and pi move to the socket. After B6, F1, N2, and RipHub's industry beta.1 | the Interface's client tests run against the real server; the fake's recordings match it |
| N10 | industry, M, `ui-program`. The host: `industry-interface` in `release-programs` and in the pack; pushed by `workshop create`; its user, unit and socket directory; the unit removed when the flag is off. After N9 | `workshop create` on a test container starts both; the pack's test holds the program list |
| N11 | industry, L. The purge: ship `ui-program` and the five other features on; delete `web-server`, `web-router`, `web-files`, `web-views`, `web-signin`, `workshop-auth`, and the page half of `web.rs` and `ui.rs`; hold the public rows of the program's routes to the surface list. After N3 to N10, and F4 | `cargo xtask pairs check`; `cargo xtask surface check` with no departure; the route snapshots unchanged |
| N12 | industry, M. The hop and the host check: `cargo xtask hop 2.1`, and a hop from 2.2, start the program on the old state. After N10 | the hop passes both; the units and cookie names are as section 6 of the implementation plan asks |
| N13 | tehas-e2e, S. The host run: install 2.1 or 2.2, upgrade to the 2.3 rc, sign in, open each page, the door, a press. After N11 | green at the rc attempt |

### 5.4 The existing tickets

| Ticket | Becomes |
| --- | --- |
| #42 R4 | closed, replaced by N3; its comment moves to N3 |
| #54 U1b | closed, replaced by N4 and N11 |
| #57 U2b | closed, replaced by N5 and N11; its comment moves to N5 |
| #60 U3b | closed, replaced by N6 and N11; its comment moves to N6 |
| #45 R8 | changed: the door is mounted in the program (N7). `api/door.schema.json`, `door = "1.0"` and the entries in status stay industry's |
| #62 U4 | changed: it becomes N9 and N10. Epic #61 holds N1 to N13 |
| #30 F1, #33 F4, #34 F5 | stay. F1 hands the flags to the program through `hello`. F5 adds the `ui-program` pair |
| #31 F2 | done; one more feature, `ui-program` (5.2) |
| #47 to #49 (R5 to R7), #51 (R9) | stay. The annex API is industry's; the program passes `/annex/obeya/*` until R7 |
| #53, #56, #59 (U1a, U2a, U3a); #44 (R2); #40, #41 (R1, R3) | done. Their crates are what N3 to N7 mount |
| #22 to #28 (B6 to B12) | stay. B6 is the base N9 starts from |

## 6. Parallel with v2.2

### 6.1 Interface only: can start now

N1 to N8: the program, its API client, the fake industry, every piece behind
its flag, the tests and the unit template. They touch no industry file. They
run on branch `v2.3`, which may be broken.

Two cautions:

- The API is shaped from what the pages need (2.1), which RipHub does not
  change. It is not shaped from `App`, which RipHub does change.
- The sign-in endpoints (25 to 28) follow the `Exchange` trait, which
  already names no provider.

### 6.2 Touches industry: waits

| Task | Industry files | RipHub work it would meet |
| --- | --- | --- |
| N9 | `crates/workshop/src/web.rs`, `main.rs`, `ticket_acts.rs`, `web/ticket_port.rs` | I-P14 (the pages onto the seam), I-P15a and I-P15b (sign-in by the gateway's exchange), I-P16, I-N3a (the label on the pages), DS1, DS9 |
| N10 | `crates/service-containers/src/workshop.rs`, `deploy/workshop/*.service`, `release-programs`, `scripts/pack-release.sh` | I-PIUSER and I-AHW (new users and units in the same container, DS2), I-P19a and I-P19b, DS10 (the release files' names), I-PKGR |
| N11 | the same, and `crates/workshop-auth` | I-P15a and I-P15b, which rewrite sign-in around `workshop-auth` |
| N12 | `crates/xtask/src/hop.rs`, `crates/industry-host/src/upgrade.rs` | I-UPG and DS8 (the order of the upgrade), I-P22 (the settings' new names) |

**The order that avoids them:**

1. N9 to N12 start from `v22_riphub` once RipHub's industry beta.1 is cut.
   Then its tree is whole and its interface frozen (the RipHub plan,
   section 8, stage discipline). They land on industry's `v2.3`.
2. After 2.2.0 the 2.3 line rebases onto it (the RipHub plan, section 5,
   item 5). N11 lands then.

Before beta.1, RipHub's tracks 9 and 10 rewrite `workshop.rs`, `web.rs` and
`main.rs` every day.

### 6.3 The cost, honestly

- **Doing it now.** N1 to N8 are about 5,000 lines, built against a fake.
  - Risk: 2.2 changes how a person's credential is lent (DS1) and what the
    workshop's sessions carry (I-P15b). The fake's people endpoints would
    follow. The risk is bounded: four endpoints behind one trait.
  - Cost: builders and review desks are shared with RipHub's crunch, which
    has no slack before beta.1 (the RipHub plan, section 8).
- **Doing it after 2.2.0.** Nothing is built twice. But the program starts
  from nothing while the rest of 2.3 waits for it. 2.2.0 is planned for
  2027-01-03 at the earliest, plus the freeze (the RipHub plan, section 11).
- **Recommendation:**
  - start N1, N2, N4 and N8 now;
  - start N3, N5, N6 and N7 once RipHub's I-P15b design is settled;
  - start industry's N9 to N12 after RipHub's beta.1.

  The Interface stays alpha through all of it.

## 7. Risks and decisions

### Risks

1. Two processes where there was one: more memory, one more thing to fail.
   If the socket fails, the pages are drawn plain, never blank.
2. A restart of either process signs everyone out. That is as today, but
   with two causes now.
3. Streams cross two hops: industry to program, program to browser. The
   door's stream limits and its 15 s comment apply to both.
4. Going back below 2.3 leaves the unit running (4.3).
5. One process or the other binds the port. There is a race at the switch
   if the old workshop is not stopped first.
6. It is not verified that a second user can read the annex copies.
7. The fake can drift from industry's real answers. N9's check of the
   recorded answers holds them together.
8. tehas-flags has no package (`docs/architecture.md` lines 12 to 14).
   Without F1, no flag can be turned on in industry.

### Decisions for the owner and tehas-pm7

1. Accept the boundary B2: pages, files, views, sign-in, sessions, the door
   and the listener in the program; state and every operation in industry.
2. Q13: make it 2.3, a 2.x minor, because industry makes the unit and user
   itself and the admin does nothing. Or 3.0, since
   `docs/plans/2026-12-13-interface.md` lines 67 to 69 list "a new required
   unit" as 3.0. Recommended: 2.3.
3. The internal API on a Unix socket, with a peer check (T1).
4. Person handles (P1): no signed header, no cookie key.
5. The program runs in the workshop container, as the user `interface` (H1).
6. The program ships inside industry's signed tarball (R1): no new key.
7. The program passes industry's public routes on the people's sites through
   to industry (2.6).
8. Skip R4, U1b, U2b and U3b. Close #42, #54, #57 and #60. Change #45 and
   #62. Open N1 to N13.
9. All six `ui-` features ship together, in one release. Add `ui-program`
   to the record.
10. Start N1, N2, N4 and N8 now, on `v2.3`. Industry's tasks wait for
    RipHub's beta.1.
11. Drop the promise that the Interface's code interface freezes at beta.1
    and only grows after (B10, AGENTS.md line 74). Its only user is industry,
    at an exact tag. Recommended: drop it. B10 keeps only the API's version
    check.
12. tehas-flags: make `tehas-app/tehas-flags`, make it public, and tag
    `v0.1.0`, so that F1 can take it. Asked twice, not answered. The owner's.
13. The lead rewords AGENTS.md, the README and the interface plan to "a
    program", and std5 A7 is reworded, once decision 1 is made.

### Not verified

- Who besides `millwright` can read the annex view copies.
- Whether presence and the control lock are better placed in the program.
- How 2.2 lends a person's credential for writes (DS1). The handle design
  must be checked against it once DS1 is public.
- The line counts in 5.3. They are estimates.
