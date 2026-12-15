# The Interface: implementation plan to v2.3.0

**Moved from 2.2 to 2.3 (the owner, 2026-12-14).** v2.2.0 is now the
release that takes GitHub out of tehas-factory and tehas-industry. The
work planned for 2.2, this plan with it, is 2.3. The text below is as it
was written, so read it this way:

- The Interface's 2.2 versions, the 2.2 set and the 2.2 window are 2.3.
  `v2.2.0-alpha.1` is tagged `v2.3.0-alpha.1`, on the same commit, and
  B2 tags `v2.3.0-alpha.2`.
- `api/surface-2.2.txt` (B10) is `api/surface-2.3.txt`.
- The cloning goes on while 2.2 is built (the owner, 2026-12-15). The
  2.3 alphas are built on the 2.2 work: branch `v22_riphub` of
  tehas-factory and tehas-industry. B3 to B9, the industry side of
  window B, start from that branch.
- The work lands on branch `v2.3` of this repository. That branch may be
  completely broken while the GitHub parts move in the 2.2 build.
- The Interface stays in alpha at least until 2.2 is in its betas, and
  maybe until its late betas or release candidates. B10's freeze and
  beta.1 wait for that.
- The next syncs of the copied files (B1's step, done again) read
  tehas-industry's `v22_riphub`. The record then names a commit of it,
  not the branch, which moves. At `v2.3.0-alpha.2` the record names
  `v2.1.0-beta.6`; no copied file or constant differed between that tag
  and `v22_riphub` at df6bec32 on 2026-12-15.

Status: draft, 2026-12-13, for review. Goes deeper than
`docs/plans/2026-12-13-interface.md` and follows it. Where this page
corrects a fact of that page, it says so (section 9).

**The rule of one (the owner, 2026-12-13).** In any release, a
user-facing feature exists exactly once: industry's version or the
Interface's, never both reachable by people. Not both on by default, and
not the new one as an opt-in beside the old. So shipping the Interface's
side and purging industry's side land in the same release set, as one
paired step (section 12.2). The mechanical copy is held to it too: from
the 2.2 window on, the copy serves people only in the release that
deletes industry's copy (B6), and before that the alpha copy is
development only, never reachable in a released industry. Only
backend-only functions may coexist for a while, never as two things for
a person (section 12.5). The release-set check enforces the rule (12.3).

The plan is a mechanical clone. The same templates, assets, JavaScript,
CSS and Rust move with the same behaviour. No redesign, no rewrite, and no
page moves from server-drawn to client-drawn. A separate design step is
kept only where mechanics cannot work, and those steps can be cut.

## 0. What was read, and the two windows

Read only, at these refs:

| Repository | Ref | Commit |
| --- | --- | --- |
| tehas-industry | `v2.1.0-beta.2` | f2830bd62 |
| tehas-industry | `origin/v2.1`, the 2.1 line (beta.2 and two commits: #2743, #2747) | 80109b40c |
| tehas-industry | `origin/main`, which is behind the 2.1 line (it holds 2.0.x and an older merge of v2.1) | 81f7de9c8 |
| tehas-factory | `v2.1.0-beta.4` | 307c68b34 |
| tehas-factory | `origin/main` | 116f1dbd0 |
| tehas-standard | std5 text on `main` (#128, merged as the std5 draft) | `std5/architecture.md`, `std5/coding.md` |

Line counts below are at tehas-industry `origin/v2.1`. Paths without a
repository are tehas-industry paths.

The work runs in two windows (the owner, 2026-12-13: "we keep it alpha
until we start the v2.2 core batch work"):

- **Window A, Interface only, can run now.** The clone, its build and its
  tests, in tehas-interface alone. Tags `v2.2.0-alpha.1`, and
  `v2.2.0-alpha.2` only for spill-over. tehas-industry is not touched: 2.1
  ships its UI inside industry unchanged, with no repin.
- **Window B, the 2.2 window.** Opens when the 2.2 core batch work starts.
  Its task 1 is "Sync assets from v2.1.x" (B1). Every other 2.2 task comes
  after it: the industry repin, the deletion of industry's copy, then the
  Interface's betas, release candidates and final with the 2.2 set. The
  betas, release candidates and final carry no move work: only polish and
  std5 conformance.

## 1. The cut, file by file

Four outcomes: **moves** (alpha.1), **stays** (industry keeps it through
2.x), **split** (named functions move), **alpha.2** (moves only with a
page model, section 2; it stays in industry if alpha.2 is cut).

Nothing is deleted from industry in window A. "Moves" means copied into
the Interface in window A and deleted from industry in window B (B6).

### 1.1 `crates/a2ui` (all moves, 8,874 lines)

| File | Lines | Outcome |
| --- | --- | --- |
| `Cargo.toml` | 15 | moves, package renamed `tehas-interface-a2ui`, `[lib] name = "a2ui"` |
| `src/json.rs`, `lib.rs`, `message.rs`, `pointer.rs`, `reader.rs`, `render.rs` | 160, 31, 554, 240, 908, 862 | move verbatim |
| `tests/it/*.rs` (apply, conformance, envelope, main, render) | 1,221 | move verbatim |
| `tests/cases/*` (LICENSE, README and 13 JSON cases) | 4,883 | move verbatim |

No industry program links `a2ui`. Its one dependent is `crates/xtask`
(`Cargo.toml` line 51, the `a2ui 2.0` record tests in
`crates/xtask/tests/it/a2ui.rs`, 1,061 lines). Those tests stay in
industry: they hold industry's `api/chat-catalog.schema.json` and
`api/versions/a2ui/2.0.txt`, which stay industry's.

### 1.2 `crates/site` (split)

| File | Lines | Outcome |
| --- | --- | --- |
| `src/lib.rs` | 198 | split: `escape` and `Html` (the askama escaper, lines 166 to 198) move to `tehas-interface-site` `src/html.rs`; the reply helpers, `problem*`, `kind_of`, `segments`, `param`, `bearer*` stay (`crates/xtask/src/api_versions.rs` reads this file by path) |
| `src/markdown.rs` | 581 | moves |
| `src/theme.rs` | 308 | moves (its `include_bytes!` read `../../../vendor/tehas/host/fun/`; the Interface keeps that layout, section 4) |
| `src/modules.rs` | 50 | stays (a hyper reply helper for serving scripts; moves at end-state stage E1) |
| `src/gzip.rs` | 100 | stays (serving) |
| `tests/it/markdown.rs` | 234 | moves |
| `tests/it/kit.rs` | 215 | stays (it tests the reply helpers, not the kit) |
| `tests/it/gzip.rs`, `modules.rs`, `main.rs` | 136 | stay |

At the repin (B6) industry's `site` re-exports what moved
(`pub use interface_site::{escape, Html, markdown, theme};`), so `wizard`,
`workshop-sync`, `gateway`, `provision` and `industry` compile unchanged.

### 1.3 `crates/workshop/src`

| File | Lines | Outcome | Why |
| --- | --- | --- | --- |
| `pages.rs` | 811 | split, about 490 move, 320 stay | see below |
| `ticket_parts.rs` | 895 | moves | reads only `serde_json::Value` (the ticket API's answer) and `site` |
| `assets.rs` | 562 | moves, regenerated by the Interface's `cargo xtask web` | generated file |
| `usage.rs` | 1,151 | split: `full`, `compact`, `plural`, `ago` (lines 192 to 247) move to `tehas-interface-site` `src/numbers.rs`; the rest is alpha.2 (P3) | `pages::when` and the panels use `ago` |
| `liveness_panel.rs` | 100 | alpha.2 (P1) | reads `wire::View` |
| `alerts.rs` | 144 | split: `banners`, `kind_word`, `factories`, `safe_link`, `disk` (lines 16 to 98) alpha.2 (P1); `said`, `keys` stay (they diff alerts for host messages) | |
| `record.rs` | 168 | split: `panel` (lines 98 to 150) alpha.2 (P1); `Setup`, `dir`, `text`, `write`, `keep`, `columns` stay | the panel calls `queue::line::rows` and `stale` |
| `activity_panel.rs` | 125 | alpha.2 (P2) | reads `workshop_sync::Act`, `ActivityKept` |
| `achievements_panel.rs` | 514 | alpha.2 (P2) | reads `workshop_sync::{Card, Cards, Head, Mark, AchievementsKept, Factory}` |
| `console.rs` | 396 | stays | the factory console log client over MCP; it draws no page (section 9) |
| `fragment.rs` | 326 | stays | the host bridge's merge of Obeya's fragment; `cargo xtask surface` reads it by path (`crates/xtask/src/surface/mod.rs`, `FRAGMENT`) (section 9) |
| `view_list.rs` | 450 | stays | the view list reader; end-state stage E3 |
| `web.rs` | 8,525 | stays | the axum server, routes, sign-in wiring; 11 lines of inline markup stay with it |
| `web/annex_view.rs`, `ask.rs`, `debug_output.rs`, `fragments.rs`, `obeya.rs`, `ticket_port.rs`, `view_lists.rs` | 1,702, 410, 364, 223, 2,313, 216, 2,844 | stay | routes and data |
| `attach.rs`, `config.rs`, `issues_kept.rs`, `main.rs`, `report.rs`, `wizard_api.rs` | 796, 192, 133, 1,261, 199, 1,209 | stay | not pages |
| `lib.rs` | 61 | stays, edited at B6 (re-exports from the Interface) | |
| `build.rs` | 17 | stays (`INDUSTRY_VERSION`); `main.rs` and the router's constructor hand it to the Interface (see `VERSION` below) | |
| `askama.toml` | 8 | moves (escaper `interface_site::Html`); industry's copy goes at B6 if no template is left in `workshop`, else it stays naming `site::Html` | |
| `Cargo.toml` | 71 | stays, edited at B6 | |
| `.claude/mind.mv2.lock`, `src/.claude/…`, `assets/.claude/…` | 0 | not copied: tracked editor lock files | |

**`pages.rs`, which functions go where.**

- Move (about 490 lines): `render`; `MenuEntry`, `PluginFrame`, `Shell` and
  `Shell::bar` (lines 30 to 88); `Chat` and `chat`; `TicketHome`, `ticket`,
  `Ticket`, `ticket_at`, `ticket_frame` (106 to 177); `Signin`, `signin`,
  `Room`, `room` (179 to 210); `asset`, `hashed`, `ticket_asset` (211 to
  276); `escape` (re-export); `when` (285 to 306); `issue_link`,
  `cut_to_words` (331 to 375); `factory`, `FactoryPage`, `Milestones`,
  `milestones`, `releases` (508 to 577); `tabs` (633 to 665); `LandingPage`
  (802 to 811) with a new public `landing_page(title, tabs, chat, login,
  body, shell)` that renders it, since industry's `landing` can no longer
  build the private struct.
- Stay until P1 (about 320 lines): `TicketLinks` (308 to 330, it calls
  `settings::is_name` and `web::shell_ticket_path`), `allowance`, `stuck`,
  `factory_row`, `pool_panel` (376 to 507), `endpoints` (578 to 614,
  `settings::view::Endpoint`), `features` (615 to 632), `disk_panel` (666
  to 716), `Landing`, `ObeyaLinks`, `landing` (717 to 801).
- Industry's remaining `pages.rs` does `pub use interface_pages::pages::*;`
  so every `crate::pages::X` in `web.rs` and the panels resolves unchanged.

**`VERSION`.** `pages.rs` line 23 is `env!("INDUSTRY_VERSION")`, from
`build.rs`, and `assets/shell-foot.html` writes
`crate::pages::VERSION`. A dependency cannot read its dependent's version.
The Interface gets `pages::set_version(&'static str)` over a `OnceLock`,
`pages::version()` for the template, and the one-line template edit.
Industry calls `set_version(env!("INDUSTRY_VERSION"))` in the router's
constructor, which every test rig goes through. The route snapshots pin
each page's HTML length (`tests/fixtures/route-snapshots.json`), so a
missed call fails a test.

### 1.4 `crates/workshop/assets` (all move verbatim, 6,971 lines)

`chat.css` 462, `chat.html` 23, `chat.js` 250, `chat.test.html` 1,203,
`factory.html` 22, `industry-ask.render.js` 59, `industry-chat-bar.js` 10,
`industry-chat-bar.model.js` 18, `industry-chat-bar.render.js` 29,
`industry-chat-queue.js` 9, `industry-chat-queue.model.js` 338,
`industry-chat-queue.render.js` 193, `industry-chat-talk.js` 9,
`industry-chat-talk.model.js` 250, `industry-chat-talk.render.js` 326,
`industry-chat.state.js` 226, `industry-chat.wire.js` 115,
`industry-ticket.model.js` 94, `industry-ticket.render.js` 694,
`industry-ticket.state.js` 23, `industry-ticket.wire.js` 76, `kit.js` 77,
`landing.html` 29, `landing.js` 293, `landing.wire.js` 23,
`milestones.html` 34, `milestones.js` 269, `room.html` 21,
`shell-bar.html` 29, `shell-foot.html` 2 (the one edit, `VERSION`),
`signin.html` 25, `swap.js` 32, `theme-industry.css` 53, `ticket.css` 219,
`ticket.html` 34, `ticket.js` 37, `ticket.parts.test.js` 178,
`ticket.test.html` 1,187.

The templates name `crate::assets::*` and `crate::pages::*`, so the
Interface keeps the module names `assets` and `pages` and the templates
compile as they are.

### 1.5 `crates/workshop/tests`

| File | Lines | Outcome |
| --- | --- | --- |
| `*.test.mjs`, `ask_page.js`, `kit_page.js`, `fast_check.mjs` (12 files) | 1,425 | move |
| `vendor/` (fast-check, pure-rand, `VERSIONS`) | 12,716 | moves verbatim |
| `it/islands.rs` (node and the island contract, the property tests at their larger numbers) | 839 | moves |
| `it/ticket_parts.rs` | 1,071 | moves |
| `it/kit.rs`, `it/prototype_kit.rs`, `it/browser.rs` | 68, 34, 25 | move |
| `it/pages.rs` | 2,152 | split: the tests that call moved `pages::` functions directly move (about 900 lines, estimated); the 8 that go through the router stay |
| `it/achievements_panel.rs`, `activity.rs`, `liveness.rs` | 1,624, 312, 191 | alpha.2 (P2, P2, P1) |
| `it/alerts.rs`, `record.rs`, `usage.rs` | 178, 193, 1,135 | the panel tests are alpha.2 (P1, P1, P3); the rest stays |
| `fixtures/achievements-panel.json`, `liveness-beat.json`, `status.json`, `usage.json` | 107, 1, 59, 195 | copied with their alpha.2 task |
| `it/route_snapshots.rs`, `ticket_page.rs`, `web.rs`, `serve.rs`, `obeya_routes.rs`, `host_bridge.rs` and the other 25 modules | | stay: they run the router |

### 1.6 `crates/wizard` (the wizard's front end, task A10, can be cut)

The brief did not list it, but it is the same pattern: `assets/` (2,181
lines: `industry-wizard*.js`, `wizard.css`, `wizard.html`, `wizard.js`,
`wizard.test.html`), the generated `src/assets.rs` (306), the `Wizard`
template struct in `src/web.rs` (from line 288) and
`tests/wizard_models.test.mjs`, `wizard_props.test.mjs` (531). The rest of
the crate (store, turns, checkout, tools) stays. If A10 is cut, industry
keeps `cargo xtask web` and `vendor/tehas/host/fun/` for the wizard
through 2.x.

### 1.7 Other industry files the move touches (window B only)

`crates/xtask/src/web.rs` (the workshop target goes), `prototype/oracle/built-page.js`
(`ASSETS` points into the Interface), `.tehas/architecture.toml` (lines
928 to 946 list `crates/workshop/assets/*` files), `scripts/verify.sh`
(the property-test step names `islands::`), `deny.toml` (`allow-git = []`),
`.github/workflows/vendored.yml` (only if A10 also moves and
`vendor/tehas/host/fun/` leaves industry).

## 2. The page-model seam

The rule for 2.2, from the owner: the smallest change that breaks the
dependency. The askama template structs are already plain data ("A page
as its template writes it. The fields are text and numbers",
`pages.rs` line 25), so they are the page models. The functions that fill
them from `workshop_sync` or `wire` stay in industry. Every page keeps how
it renders today.

**How the Interface handles `wire`.** It never depends on `wire` or any
industry crate. `wire` depends on `decision`, `factory-api`, `queue` and
`tehas-ports` (`crates/wire/Cargo.toml`), and its types are industry's
public records. Two cases:

- A page that draws a JSON document industry publishes
  (`industry status --json`, `api/status.schema.json`, `"api": 2`; the
  gateway's `usage --json`) gets its own `Deserialize` types in the
  Interface, copied field for field from `wire` for the fields the page
  draws, with no `deny_unknown_fields`. Industry fills them with a serde
  round trip of the same value. That is a read of the public document, so
  it meets the UI layer rule "only APIs" (`docs/specs/2026-12-01-ui-layer.md`
  section 4, rule 6). A test in the Interface reads a copy of
  `api/status.sample.json`, refreshed by the sync (A9, B1).
- A page that draws internal state (`workshop_sync`) gets a plain struct
  in the Interface, `Serialize` and `Deserialize` so it can cross a
  process boundary at the end state, and industry converts with `From`.

No shared types crate in 2.2.

| Page or panel | Reads today | Page model | Filled by industry in | Renders | When |
| --- | --- | --- | --- | --- | --- |
| Chat | `login`, `Shell` | `Chat { login, shell }` (as is) | `web.rs` | server, askama shell; the islands draw over `/api/*` as today | alpha.1 |
| Ticket | factory, issue, login, shell; its parts from the ticket API's JSON | `Ticket` (as is); `ticket_parts::parts(&Value)` | `web.rs`, `web/ticket_port.rs` | server skeleton and server-drawn parts streamed, as today | alpha.1 |
| Sign-in, Room | href or nothing, shell | `Signin`, `Room` (as is) | `web.rs` | server | alpha.1 |
| Milestones, Releases | name, tickets base, shell | `Milestones` (as is) | `web.rs` | server shell, client draws `milestones.json`, `releases.json` | alpha.1 |
| A factory's page | name, two panels drawn as text | `FactoryPage { name, milestones, usage, achievements, shell }` (as is; the panels stay `safe` strings) | `web.rs` | server | alpha.1 |
| Landing | `Option<&wire::View>`, `&workshop_sync::Known`, chat list, `Landing` | alpha.1: `LandingPage { title, tabs, chat, login, body, shell }`, `body` drawn by industry's `landing`; P1: `model::Landing { status: Option<model::status::View>, known: model::Known { factories, repos, endpoints: Vec<model::Endpoint> }, chat, now, domain, login, obeya: Option<model::ObeyaLinks>, usage, activity, achievements, shell }` | `pages.rs` (industry part) | server | body in alpha.2 |
| Liveness panel | `wire::View`: `liveness`, `annexes` (`name`, `reachable`, `fault`, `release`, `factories`, `view_list_at`) | `model::status::View { at, pools, disk, features, liveness, annexes, lines, factories[].alerts }`, read from the status JSON | `web.rs` | server | P1 |
| Alert banners, disk panel, pools | `wire::View` `disk.hold`, `pools[].factories[]` (`name`, `tag`, `installed`, `problem`, `priority`, `running`, allowance fields), `alerts` | same `model::status::View` | `web.rs` | server | P1 |
| Line panel | `wire::View.lines`, then `queue::line::rows` and `stale` | `model::LineRows { head, columns: Vec<String>, rows: Vec<(String, Vec<(String, bool)>)> }`, computed by industry (the logic is `queue`'s) | `record.rs` | server | P1 |
| Activity panel | `workshop_sync::{Act, ActivityKept}`, `TicketLinks` | `model::activity::{Act { seq, at, factory, issue, verb, detail }, Kept { acts, failed }}`, `model::TicketLinks { landing, repos }` | `web.rs` | server | P2 |
| Achievements panel | `workshop_sync::{Card, Cards, Head, Mark, AchievementsKept, Factory, RATE_WHOLE}` | `model::achievements::{Card, Cards, Head, Mark, Kept, Factory}`, copied field for field, `Mark::word` with it | `web.rs` | server | P2 |
| Token (usage) panel | `wire::{Group, Flow, LiveLine, UsageSeconds}`, `workshop_sync::{Book, Usage, SLOTS, USAGE_DAYS}` | `model::usage::{Answer, Group, Flow, Flight, LiveLine, SecondsRow, Book, Usage}`, read from the usage JSON; `Usage::read` moves (pure) | `web.rs` | server | P3 |

`TicketLinks::href` needs `settings::is_name` and `web::shell_ticket_path`.
Both are pure; P2 copies them into the Interface as private functions,
with a test that they agree with industry's at the synced tag.

`console.rs`, named in the brief as reading `workshop_sync`, draws no
page. It fetches and cleans a factory's console log over MCP and names
only `workshop_sync::ticket_chat::Fut`, a future type. It stays (section 9).

If alpha.2 is cut, P1 to P3 stay in industry through 2.x. They are
additions to the Interface's surface, so they can come in a later 2.x
minor. Their drawing code then still reads industry's internal types,
inside industry.

## 3. The tasks

Sizes: S under 300 lines written, M 300 to 1,000, L over 1,000 or a
large mechanical copy. Each task gives lines written and, separately,
lines copied or deleted, which are mechanical.

The acceptance commands name the Interface's gate, `scripts/verify.sh`
in tehas-interface (written in A1, run by CI once A0 lands).

### 3.1 Window A: Interface only, can run now

**alpha.1, the full move.** Tracks after A1, at most 7 at once:
T1 A2, T2 A3, T3 A4, T4 A7, T5 A8, T6 A9, T7 A0. Then A5, A6, A10, A11 in
order.

| Id | Repo | What | Files | Depends on | Acceptance | Size |
| --- | --- | --- | --- | --- | --- | --- |
| A0 | tehas-interface | **Lead, gate files.** `AGENTS.md`, `.github/workflows/verify.yml` (the gate on pull requests and main) and `release.yml` (section 4.5), `.pi/`. The owner approves in the lead's session | those three | none | the workflows run green on a pull request that changes only `README.md` | M, about 250 written |
| A1 | tehas-interface | Skeleton: root `Cargo.toml` workspace (`version = "2.2.0-alpha.1"`, the lints of industry's root), `rust-toolchain.toml` (industry's), `.cargo/config.toml` (`xtask` alias), `.gitignore`, `deny.toml` (crates.io only, as industry's), `.tehas/tehas.toml` (section 4.6), `scripts/verify.sh`, and `vendor/tehas/host/fun/` copied byte for byte from industry's `vendor/tehas/host/fun/` at the sync tag (the theme, fonts, `pages.css`, favicon, wordmark, `kit/` at tehas v2.1.0-beta.4 per #2740) with its lines of industry's vendor manifest | new files | none | `cargo metadata --locked` succeeds; `sha256sum` of each vendored file equals industry's at the tag | S, about 150 written, 369 KB copied |
| A2 | tehas-interface | Copy `crates/a2ui` (1.1) | `crates/a2ui/**` | A1 | `cargo test -p tehas-interface-a2ui --locked` passes, same test count as industry's `cargo test -p a2ui` at the tag | M, 20 written, 8,874 copied |
| A3 | tehas-interface | `crates/xtask`: `web` and `web check` (from `crates/xtask/src/web.rs`, 649, targets for `crates/pages`, a `url_dir` so the served paths stay `/crates/workshop/assets/...`, section 4.3); `tehas front <tag>` and `tehas kit` pulls with the manifest check (from `crates/xtask/src/lib.rs`: `pull_front`, `verify_front`, `untar`, `check_kit`, `with_kit`, `pull_kit`, `read_folder`, `differences`, `check_folder`); `types` (from `types.rs`, 193); their tests from `tests/it/web.rs`, `vendored.rs`, `types.rs` | `crates/xtask/**` | A1 | `cargo xtask tehas check` passes on the vendored folder; `cargo test -p xtask --locked` | L, about 250 written, about 2,300 copied |
| A4 | tehas-interface | `crates/site` as `tehas-interface-site`: `html.rs` (`escape`, `Html`), `markdown.rs`, `theme.rs`, `numbers.rs` (`full`, `compact`, `plural`, `ago` from `usage.rs`); `tests/it/markdown.rs` | `crates/site/**` | A1 | `cargo test -p tehas-interface-site --locked`; markdown tests the same count as industry's | M, about 60 written, about 1,450 copied |
| A5 | tehas-interface | `crates/pages` as `tehas-interface-pages`: `assets/` verbatim, `askama.toml`, `src/pages.rs` (the moving half, plus `set_version`, `landing_page`), `src/ticket_parts.rs`, `src/assets.rs` regenerated, `src/lib.rs` | `crates/pages/**` | A3, A4 | `cargo xtask web check` (the generated `assets.rs` is current); `cargo build -p tehas-interface-pages --locked`; every hashed name in `assets.rs` equals industry's `crates/workshop/src/assets.rs` at the tag (`diff` of the `pub const` lines) | L, about 120 written, about 8,900 copied |
| A6 | tehas-interface | The pages' tests: `tests/it/islands.rs`, `ticket_parts.rs`, `kit.rs`, `prototype_kit.rs`, `browser.rs`, the moving half of `pages.rs`, a small `support.rs`; the node tests and `tests/vendor/`; `chat.test.html` and `ticket.test.html` keep running through `browser.rs` | `crates/pages/tests/**` | A5 | `cargo test -p tehas-interface-pages --test it --locked`; `cargo test -p tehas-interface-pages --test it islands::the_property_files_run_at_their_larger_numbers` | L, about 300 written, about 4,500 copied and 12,716 vendored |
| A7 | tehas-interface | `prototype/` copied: `index.html`, `README.md`, `oracle/` (kit, `kit.sha256`, `scenarios.js`, `package.json`, lock); `oracle.config.js` with the prototype run only. The built run stays in industry until B7 (risk R6) | `prototype/**` | A1 | `cd prototype/oracle && npm ci && npm test` passes every scenario on the prototype | M, about 60 written, about 4,500 copied |
| A8 | tehas-interface | Architecture test: `scripts/architecture.py` at the stamp's hash, `.tehas/architecture.toml` carrying industry's checks that apply to the moved files (R11 kit-name loads, island contract, model-pure, the `html` escaper) with their counts measured here, never above industry's for the same files | `scripts/architecture.py`, `.tehas/architecture.toml` | A1 (A5 for the measured counts) | `python3 -I scripts/architecture.py` passes | M, about 400 written |
| A9 | tehas-interface | The sync helper, `cargo xtask sync`: `sync.toml` records the industry tag and, per copied file, its industry path, its path here, the sha256 at the tag and its mode (`verbatim`, or `edited` with a one-line reason). `sync check <industry-checkout> <tag>` lists each file whose industry copy changed since the recorded tag; `sync apply <industry-checkout> <tag>` copies `verbatim` files and prints `git diff <old>..<new> -- <path>` for `edited` ones, then rewrites `sync.toml` | `crates/xtask/src/sync.rs`, `sync.toml` | A1 (its file list is filled as A2 to A7 land) | `cargo xtask sync check ../tehas-industry v2.1.0-beta.2` prints nothing on a fresh clone; a test with a fake checkout shows a changed `verbatim` and `edited` file | M, about 450 written |
| A10 | tehas-interface | The wizard's front end (1.6), `crates/wizard-pages` as `tehas-interface-wizard`. **Can be cut to alpha.2 or left in industry** | `crates/wizard-pages/**` | A3, A4 | `cargo xtask web check`; `node --test` on its two test files | M, about 100 written, about 3,100 copied |
| A11 | tehas-interface | `CHANGELOG.md`, the `v2.2.0-alpha.1` tag through the release workflow, on the programme manager's go | `CHANGELOG.md` | A0, A2 to A9 (A10 if kept) | the release workflow is green at the tag; `cargo xtask sync check` is empty against the recorded tag | S, about 40 written |

**alpha.2, only if needed.** The seam splits that need more than
mechanics, and the kit if the 2.2 planning session moves it (section 7).
P1, P2, P3 can run in parallel (three tracks).

| Id | Repo | What | Files | Depends on | Acceptance | Size |
| --- | --- | --- | --- | --- | --- | --- |
| P1 | tehas-interface | `crates/model` (`tehas-interface-model`): `status::View` and its parts, `Known`, `Endpoint`, `ObeyaLinks`, `LineRows`. Move to `crates/pages`: `allowance`, `stuck`, `factory_row`, `pool_panel`, `endpoints`, `features`, `disk_panel`, `landing`, `liveness_panel::panel`, `alerts::banners`, `record::panel` over `LineRows`. Tests: `liveness.rs`, the panel tests of `alerts.rs`, `record.rs`, `pages.rs`; a test that reads `api/status.sample.json` | `crates/model/**`, `crates/pages/src/**` | A11 | the moved tests pass with the same assertions; the sample reads | L, about 400 written, about 1,400 copied |
| P2 | tehas-interface | `model::activity`, `model::achievements`, `model::TicketLinks`; move `activity_panel.rs`, `achievements_panel.rs`, `TicketLinks`; tests `activity.rs`, `achievements_panel.rs` and their fixture | as named | A11 (P1 for `crates/model`, or create it here if first) | the moved tests pass with the same assertions | L, about 350 written, about 2,700 copied |
| P3 | tehas-interface | `model::usage`; move the rest of `usage.rs`; test `usage.rs` and `fixtures/usage.json` | as named | A11 | the moved tests pass; `fixtures/usage.json` reads | L, about 300 written, about 2,500 copied |
| A12 | tehas-interface | The `v2.2.0-alpha.2` tag | `CHANGELOG.md` | any of P1 to P3, A10, K1 | the release workflow green | S, about 30 written |

**What can be cut from alpha.1 to alpha.2 with nothing broken:** A10 (the
wizard's front end; industry keeps it), A7 (the prototype; industry's
stays the oracle), A8 can land with the counts of A5 only, and A9 can
start as a hand-written `sync.toml` with `sync check` alone. A2 (a2ui) is
independent of the pages and can also slip. A1, A3, A4, A5, A6 and A11
cannot be cut: they are the move.

### 3.2 Window B: needs the 2.2 window (industry changes)

In order. B1 is task 1 of 2.2.

| Id | Repo | What | Files | Depends on | Acceptance | Size |
| --- | --- | --- | --- | --- | --- | --- |
| B1 | tehas-interface | **Sync assets from v2.1.x.** Run `cargo xtask sync apply <industry-checkout> <newest v2.1.x release tag>`: copy every `verbatim` file (the assets, the moved Rust, the tests, the prototype, the vendored `host/fun`), port each `edited` file's printed upstream diff by hand, refresh the copied samples, rerun `cargo xtask web` | as `sync.toml` lists | the 2.2 window opening; A11 | `cargo xtask sync check <checkout> <tag>` is empty; `scripts/verify.sh` green; the hashed names in `assets.rs` equal industry's at that tag | M, about 200 written, the drift copied |
| B2 | tehas-interface | Tag the next alpha (`v2.2.0-alpha.3`, or `.2` if A12 was not cut), the one industry pins | `CHANGELOG.md` | B1 | release workflow green | S |
| B3 | tehas-industry | **Lead and owner.** The dependency path: either the Interface is made public (owner) or CI gets a read credential for it (a secret, the owner's); `deny.toml` `allow-git` names `https://github.com/tehas-app/tehas-interface` (programme manager); `scripts/verify.sh` step for the property tests moves to the Interface (lead confirms it counts as CI) | `deny.toml`, `scripts/verify.sh`, CI settings | none; must land before B5 | `cargo deny --locked check sources` passes with the git source; a CI run fetches the pinned tag | S, about 20 written |
| B4 | tehas-industry | The frozen-pages snapshot, before anything is deleted: a test that renders every page and panel for fixed inputs and records the full HTML, and the path, type and sha256 of every served asset (`assets::FILES`, `PLAIN`), in `crates/workshop/tests/fixtures/pages-frozen.json` | `crates/workshop/tests/it/pages_frozen.rs`, the fixture | can run beside B1 | the test passes on the industry commit before B5 | M, about 250 written |
| B5 | tehas-industry | Repin a2ui: the workspace's `a2ui = { package = "tehas-interface-a2ui", git = …, tag = … }`; delete `crates/a2ui` and its member line | `Cargo.toml`, `Cargo.lock`, `crates/a2ui/**` | B2, B3 | `cargo test -p xtask --test it a2ui --locked`; `cargo xtask api-versions check` | S, about 40 written, 8,874 deleted |
| B6 | tehas-industry | Repin the pages: workspace dependencies on `tehas-interface-site` and `tehas-interface-pages` at the same tag; `site` re-exports; `workshop/src/pages.rs` keeps its staying half with `pub use interface_pages::pages::*`; `usage.rs` takes `numbers`; `set_version` in the router's constructor; one module `crates/workshop/src/ui.rs` is the only place that names the Interface crates (section 8.2); delete the copied assets, `assets.rs`, `ticket_parts.rs`, `site`'s `markdown.rs` and `theme.rs`, and the moved tests; if P1 to P3 landed, delete those panels too and fill the models | as named | B4, B5 | B4's snapshot, the route snapshots and every test pass with no fixture changed (section 5) | L, about 250 written, about 25,000 deleted |
| B7 | tehas-industry | The tools: `crates/xtask/src/web.rs` loses the workshop target (and the wizard's if A10 moved); `cargo xtask oracle-fixture` prints `interface_pages::ASSETS_DIR` and `prototype/oracle/built-page.js` reads it; `.tehas/architecture.toml` file lists; the quick-test path lists in `crates/xtask/tests/it/quick.rs` | as named | B6 | `cargo xtask web check`; the oracle's built run (`cargo xtask oracle-fixture` with `npm test` built mode) passes every scenario; `python3 -I scripts/architecture.py` | M, about 150 written |
| B8 | tehas-industry | The upgrade check (section 6): `cargo xtask hop` gains a hop from the newest signed v2.1.x release | `crates/xtask/src/hop.rs`, its fixtures | B6 | `cargo xtask hop` passes both hops | M, about 300 written |
| B9 | tehas-industry | Industry's own 2.2 alpha pins the Interface tag (with the 2.2 set's release flow) | `CHANGELOG.md` | B6 to B8 | industry's release workflow green | S |
| B10 | tehas-interface | **beta.1, the freeze.** `cargo xtask surface`: `api/surface-2.2.txt` of the Interface, one line per public item of its crates (the reader of `crates/xtask/src/surface/factory_api.rs` copied), add-only from here; std5 pin once the stamp exists (`r22-std5`) | `crates/xtask/src/surface.rs`, `api/surface-2.2.txt`, `.tehas/tehas.toml` | B9 | `cargo xtask surface check`; the beta.1 tag | M, about 350 written |
| B11 | tehas-interface | std5 conformance in the betas: R13 `model-imports` and `model-property-test` at 0, R11 `kit-dom-outside-render` at 0 (`r22-front-end-std5`), the oracle's scenarios per component where A7 asks | `crates/pages/assets/**`, tests | B10 | `python3 -I scripts/architecture.py` at std5 with the three checks at 0 | M to L, about 400 written (unverified: the counts at the std5 stamp are not measured yet) |
| B12 | both | rc and final with the 2.2 set: the release gate (property tests at their larger number), tehas-e2e at the tag attempt (section 6), then the final | tags | B11 | the gate and e2e green | S |

Window B tracks: B1 and B4 in parallel, B3 in parallel with both. Then
B2, B5, B6, B7, B8 in order (B5 can run beside B4). At most 3 at once.

**Critical path.** Window A: A1, A3, A5, A6, A11 (A0 must land before
A11). Window B: B1, B2, B5, B6, B7, B8, B9, B10, B11, B12, with B3 and B4
due before B5 and B6.

**Totals.** 53 tasks: 13 in alpha.1 (A0 to A11, with A10), 4 in alpha.2
(P1 to P3, A12), 12 in the 2.2 window (B1 to B12), 4 in the optional kit
phase (K1 to K4, section 7), 9 in the registration router (R1 to R9,
section 10), and 11 for flags and the hand-over (F1 to F5, U1a to U4,
section 12). About 19,700 lines written (about 5,900 for the mechanical
move); about 48,000 copied into the Interface (12,716 of them the vendored
property-test library and 4,883 the A2UI cases); about 25,000 deleted from
industry at B5 and B6, and about 11,000 more at the purges.

## 4. The repository's skeleton

### 4.1 Layout, designed for the end state

```
Cargo.toml              workspace; version 2.2.0-alpha.1; members by name
crates/a2ui/            tehas-interface-a2ui     (lib a2ui)
crates/site/            tehas-interface-site     escape, Html, markdown, theme, numbers
crates/pages/           tehas-interface-pages    page structs, templates, assets/, ticket_parts
crates/wizard-pages/    tehas-interface-wizard   (A10, if kept)
crates/model/           tehas-interface-model    plain page models (alpha.2)
crates/xtask/           web, tehas front/kit, types, sync, surface
vendor/tehas/host/fun/  the tehas front: theme, fonts, pages.css, kit/
prototype/              the prototype and its oracle
scripts/                verify.sh, architecture.py
.tehas/                 tehas.toml, architecture.toml
sync.toml               where each copied file came from
api/surface-2.2.txt     the Interface's public items (from beta.1)
```

Later crates sit beside these with no move: `crates/routes` (the
registrations, R1), `crates/server` (the axum router, the files and the
forwarding door; R2, U1a), `crates/views` (view lists and annex UI, U2a),
`crates/auth` (sign-in, U3a), sections 8, 10 and 12. `/host/*` gets no
crate: it goes at 3.0 with the factory's dashboard.

Rules that keep the end state open:

- No Interface crate depends on an industry crate. Industry depends on the
  Interface.
- Render functions are pure: inputs to `String` or bytes. They take no
  hyper or axum type, no `App`, no store, no clock.
- Models are `Serialize` and `Deserialize`, so they can later be the
  payload of an internal API.
- No industry name is compiled in: the version is handed in
  (`set_version`), the asset URL prefix is one constant.

### 4.2 Dependencies

serde, serde_json, askama (the same `0.14` as industry, so Cargo builds
one copy), chrono for P3. No hyper, axum or tokio in 2.2.

### 4.3 Front-end files: embedded

The files are embedded with `include_bytes!` in the generated
`assets.rs`, as today. Industry takes them by the crate dependency, with
no build step and no release asset. The scripts keep their relative
imports (`../../../vendor/tehas/host/fun/kit/…`), so `crates/pages/assets/`
sits at the same depth. The served paths of the scripts that keep their
repository path stay `/crates/workshop/assets/…` (A3's `url_dir`), so the
pages' bytes and the route snapshots do not change. Those paths are
internal and may be renamed in a later release.

`interface_pages::ASSETS_DIR` (`concat!(env!("CARGO_MANIFEST_DIR"),
"/assets")`) tells industry's oracle where the scripts are on disk.

### 4.4 The pin

```toml
# tehas-industry Cargo.toml, [workspace.dependencies]
a2ui = { package = "tehas-interface-a2ui", git = "https://github.com/tehas-app/tehas-interface", tag = "v2.2.0-alpha.3" }
interface-site = { package = "tehas-interface-site", git = "https://github.com/tehas-app/tehas-interface", tag = "v2.2.0-alpha.3" }
interface-pages = { package = "tehas-interface-pages", git = "https://github.com/tehas-app/tehas-interface", tag = "v2.2.0-alpha.3" }
```

`Cargo.lock` records the commit, so a moved tag fails `--locked`. Each
industry 2.2 tag pins one Interface tag of the same stage or later.

### 4.5 Release workflow (gate file, A0)

On a `v2.2.0*` tag: the tag equals the workspace version; the gate
(`scripts/verify.sh`: fmt, clippy `-D warnings`, `cargo test --workspace
--all-targets --locked`, node tests, `cargo xtask web check`, `cargo
xtask tehas check`, `cargo xtask sync check` against the recorded tag,
the architecture test, the prototype oracle); at an rc or final, the
property tests at their larger number. Then a GitHub release, marked
prerelease for alphas, betas and rcs, with the changelog section. No
binary.

### 4.6 The standard

The Interface follows the 2.2 core's line, std5, from its first stamp
(`r22-std5`). That stamp does not exist in window A. alpha.1 pins
`std4` in `.tehas/tehas.toml`, the line the copied code is held to in
industry 2.1, and moves to std5 at B10. Programme manager's call (Q4).

### 4.7 Tests that run here

Rust unit and integration tests; the node tests and the property tests
(fast-check, pinned in `tests/vendor/VERSIONS`), small numbers per pull
request, larger at the release gate; the island contract
(`islands.rs`); the browser pages when `INDUSTRY_TEST_BROWSER` names a
browser (`browser.rs`); the prototype oracle on the prototype. The
oracle's built run needs a server and stays in industry (Q6).

### 4.8 Gate files, lead tasks only

tehas-interface: `AGENTS.md`, `.github/workflows/*`, `.pi/` (A0).
tehas-industry: CI credentials or the Interface made public, and
`scripts/verify.sh` if the lead counts it as CI (B3);
`.github/workflows/vendored.yml` if A10 moves. No agent writes them.

## 5. The contract check

**Window A.** Industry is not touched, so its contract cannot change.
Proof: `git diff <tag>..` on industry shows no commit of this work. The
Interface proves it copied faithfully: `cargo xtask sync check` is empty,
the hashed names in its `assets.rs` equal industry's, the copied tests
pass with the same assertions.

**Window B, at B5, B6, B7 and every industry 2.2 tag**, in industry:

| Command | Proves |
| --- | --- |
| `cargo xtask surface check` | the surface the generator writes from the code equals the committed list; every line of `api/surface-2.1.txt` is still in it, and `api/surface-2.1-departures.txt` gains nothing from this work |
| `cargo xtask api-versions check`, then `git diff --exit-code api/` | `view-list 2.0`, `a2ui 2.0`, `obeya 2.0`, `gateway 2.0` keep their records |
| `cargo test -p workshop --test it route_snapshots` with `git diff --exit-code crates/workshop/tests/fixtures/route-snapshots.json` | every route answers the same status, headers, HTML title and length |
| `cargo test -p workshop --test it pages_frozen` (new, B4) | every page's full HTML and every served file's bytes are unchanged |
| `cargo test -p workshop --test it openapi_answers`, `cargo test -p xtask --test it openapi` | the routes answer as `api/openapi.yaml` says |
| `cargo test -p workshop --test it host_bridge obeya_routes obeya_api` | `/host/*` and `/annex/obeya/*` unchanged |

What to add: B4's snapshot, and the surface step's comparison with
`api/surface-2.1.txt` if 2.2's generator writes a new list (unverified
how 2.2 names its list; the generator writes `surface-2.1.txt` today).

**The Interface's own surface** starts empty and is frozen at beta.1
(B10): `cargo xtask surface check` there, add-only after.

## 6. The upgrade check

A 2.1 host upgraded to 2.2 needs no new setting, secret or unit.

1. **From the code.** The surface lines of kinds `setting`, `section`,
   `secret`, `file`, `command`, `flag` in the 2.2 list against
   `api/surface-2.1.txt`: this work adds none. B6's diff touches nothing
   under `crates/settings/`, `crates/service-containers/src/workshop.rs`
   (the workshop's unit) or `deploy/`: `git diff <B5 parent>..<B7> --
   crates/settings crates/service-containers deploy` is empty.
2. **From the program, B8.** `cargo xtask hop` today runs industry's signed
   v2.0.0 on the guide's settings trees (`crates/xtask/src/hop.rs`). Add a
   hop from the newest signed v2.1.x: download and verify it as the 2.0
   hop does, run its `industry settings check` on a 2.1 settings tree,
   then the 2.2 build's on the same tree with no new problem line, then
   boot the 2.2 workshop rig on the 2.1 state directory and check the
   route snapshots answer.
3. **On a host, at the tag attempt only.** tehas-e2e at the 2.2 rc
   attempt: install 2.1.x, `industry upgrade` to the rc, then check the
   same set of units, no new file in the secrets directory, the same
   cookie names, and the pages at the same addresses.

## 7. The kit phase (optional, separable)

Open for the 2.2 planning session. It depends on the Interface being
public (Q1): tehas-factory is public, and its build must not need a
private source.

| Id | Repo | What | Acceptance | Size |
| --- | --- | --- | --- | --- |
| K1 | tehas-interface | `kit/` at the repository root holds the kit (`kit 1`, `MANIFEST`, the files of tehas `host/fun/kit/`, 2,660 lines and the vendored Solid), copied byte for byte from tehas-factory at its newest tag; the Interface's tags carry it | the manifest's sha256 lines match | S, about 150 written |
| K2 | tehas-factory | A pull of the kit from an Interface tag into `host/fun/kit/` (same path, so `console/ops/src/update/kit.rs`, `pages.rs`, `assets.rs` and the plugin gate keep their reads), with the manifest check | the factory's tests pass with no kit byte changed | M, about 250 written |
| K3 | tehas-interface | The pages crate reads `kit/` instead of `vendor/tehas/host/fun/kit/`: one mechanical change of the relative import paths in the scripts | the island contract and the oracle pass | S, about 100 changed |
| K4 | tehas-annex-obeya | Obeya pins the kit from the Interface instead of the factory | Obeya's gate | S, about 50 written |

What tehas-factory keeps serving: `/_kit/_v/<version>/<file>` to plugin
views (`console/plugin/src/gate.rs`, `gate/path.rs`), the kit's version
numbering, and the events contract the kit's `events.js` raises
(`api/events.txt`, held by `test/kit_events_test.mjs`). That contract
stays the factory's, which ties the Interface's kit releases to the
factory's events (Q11).

## 8. The end state, and where routes come from

### 8.1 The end state

The Interface owns the whole public web stack: the axum server and
routing, sign-in (`workshop-auth`, `/auth/frame`), the doors for annexes,
the host bridge (`/host/*`), the annexes' UI plugins, view-list
gathering, the static files, and the gateway's public face if it fits.
Industry, the factory and the annexes answer it over internal APIs only.

**Addresses.** The owner, 2026-12-13: no alias, redirect, forwarding shim
or old-path stub only to keep a URL, wherever the only callers are our
own packages, released together in the same set. Each step picks the
address its design wants and moves our caller in the same set, as
industry 2.1 did when `/obeya/*` became `/annex/obeya/*` with no alias
period (CHANGELOG at v2.1.0-beta.2). Each surface row a step changes is
listed with the step and recorded as an owner-approved departure in
`api/surface-2.1-departures.txt` (or the 2.2 list's departures file).
Only what outside callers use stays stable: section 11 lists it for the
owner to confirm. A replaced piece has no old path once the new one is
on by default: the same release purges industry's code for it (section
12.2), so nothing is kept for a URL, as glue or as a dormant branch.

### 8.2 2.2 as thin wiring

In 2.2 no route moves and no surface row changes. B6 leaves industry's
`web.rs` as it is, with one rule: every call into the Interface goes
through `crates/workshop/src/ui.rs`, which fills the page structs and
models and calls the render functions. The later step moves `ui.rs`'s
callers into the Interface's router and replaces `ui.rs` with an
internal API; the drawing code does not move again.

2.2 choices avoided because they would make the end state harder:
Interface functions taking `App`, hyper or axum types; industry crates
as Interface dependencies; vendoring a copy of the Interface into
industry (a second copy to keep in step); building industry's version
into the Interface; models that cannot be serialized.

### 8.3 Where routes come from

At tehas-industry v2.1.0-beta.2:

- **Industry's own pages** are written by hand in
  `crates/workshop/src/web.rs` as axum `Router` tables (`landing_router`
  line 1720, `chat_router` 1746, `auth_router` 1757) and fallback arms
  chosen by `site` (line 522).
- **Obeya's 28 routes** are written by hand in industry: the door's four
  in `App::obeya_route` (`web.rs` line 3044) and the factory's 24 in
  `web/obeya.rs` (2,313 lines), with Obeya's rules in
  `workshop_sync::obeya`. Only the key and grant checks are generic
  (`AnnexKeys::admits`, `admit`).
- **Annex UI** is the one thing taken from a package: `industry annex
  apply` copies the embedded plugin files, checked against their digest,
  served on `<annex>-view` (`web/annex_view.rs`).
- **Menus** come from each annex's `GET /view-list`, polled as data
  (`web/view_lists.rs`).

One fact shapes the design: `/annex/obeya/*` is not Obeya's API. It is
industry's API, which Obeya's plant calls with its key and the person's
frame session (`docs/contract.md`, "The routes Obeya and the wizard call
on the workshop"; the caller is Obeya's industry adapter). A door that forwarded `/annex/obeya/...` to Obeya's
plant would send the plant its own calls. So the end state has two
doors, and section 10 plans both:

1. The Interface's own route tables for the core pages.
2. **The forwarding door**, from a person's browser to a plant's own
   routes: `/annex/<name>/...` on the people's site, forwarded to
   `[annex.<name>] url`. The plant owns those routes.
3. **The annex API**, from a plant to industry: generic over every
   registered annex, on industry's internal listener, not on the people's
   site. Obeya's rules move to its plant; what is left are industry's
   operations (section 10.4).
4. Annex UI from packages, as today.
5. Menus from view lists, as today.

With no URL kept for its own sake, the forwarding door takes
`/annex/<name>/`, the prefix its design wants, and the annex API leaves
the public site in the same set, with Obeya's adapter moved to the new
address.

2.2 does nothing that blocks this: Obeya's routes stay in industry,
untouched, and the Interface takes no route.

### 8.4 The path after 2.2

| Stage | What moves to the Interface | Internal API industry must offer | Flag (section 12) | Fits |
| --- | --- | --- | --- | --- |
| E1 | Static files: hashing, entity tags, gzip, `site::modules::plain`, as an axum `Router` industry merges | none | `ui-files` | 2.x minor |
| E2 | Page routes, as a `Router` built from the Interface's tables over a trait (the P1 to P3 models are its payloads; status as its public JSON); R4 | a narrow trait: status, known factories, achievements, activity, usage, menu entries | `ui-router` | 2.x minor |
| E3 | View lists and annex UI (`view_list.rs`, `web/view_lists.rs`, `web/annex_view.rs`) | the annex registry (names, URLs, vouched sets); status reads the lists through the trait | `ui-views` | 2.x minor; `view-list 2.0` unchanged, plugin builders read it (section 11) |
| E4 | Sign-in, `workshop-auth` and the sessions' presence; `/auth/frame` and the code trade | the App's credentials and the cookie key handed in; "may this person read this repository" | `ui-signin` | 2.x minor; the paths may change with Obeya's and the wizard's pages in the same set |
| E5 | The annex API and the forwarding door (section 10) | section 10.4 | `annex-api`, `ui-door` | 2.x minors |
| E6 | The Interface as its own program and unit on the people's address; industry answers on a local socket | all of the above over the socket | `ui-program` | a 2.x minor only if `industry upgrade` installs and starts it with no new required setting or secret; else 3.0. For the owner and the programme manager (Q13) |
| E7 | The gateway's public face (`/<pool>/v1/*`) | | none | stays industry's: outside callers use it (section 11) |
| E8 | **Deprecation of industry's web routes.** Each of industry's pieces above is recorded as an industry feature (`shipped`, on, with its seam) from F1 on, and marked `retiring` with `removal = "3.0.0"` once its replacement is `building`: deprecated in 2.x, named in the CHANGELOG and `docs/contract.md`. The release that ships the replacement on by default purges it (section 12.2), which may come before 3.0 | none | the industry side of each pair | from F1; purges in 2.2 to 2.5 |
| E9 | 3.0: every web route answered by the Interface; every pair already purged; the Interface's own flags retired and their checks deleted (r30-cleanup); the `/host/*` bridge goes with the dashboard (r30-legacy-ui) rather than move | | all retired | 3.0 |

The host bridge is not moved: it is frozen legacy and goes at 3.0. No
step needs compatibility code for a URL.

## 9. Risks and open questions

| # | Question or risk | Who decides |
| --- | --- | --- |
| Q1 | Settled: the owner made tehas-interface public on 2026-12-13, so tehas-industry, which is public, can take its crates with no credential. How it takes them (a vendored path crate as with `tehas-ports`, or a git source allowed in `deny.toml`) is Q2 and Q3. | the owner |
| Q2 | The decided pattern says "the same as `tehas-ports`". `tehas-ports` is not a git dependency: `cargo xtask tehas pull` vendors it into `vendor/tehas/console/ports/` and the workspace builds it as a path crate (`Cargo.toml` line 89, `docs/specs/2026-11-23-taking-tehas-ports.md`). Keep the git dependency (this plan), or vendor the Interface the same way (no credential, but the source lands in the public industry repository, which publishes it) | the owner, with Q1 |
| Q3 | `deny.toml` denies every git source (`unknown-git = "deny"`, `allow-git = []`) | the programme manager |
| Q4 | The Interface's standard pin in window A: `std4` until the std5 stamp, or no pin | the programme manager |
| Q5 | std5 A7 says "the industry serves the pages" and "the industry keeps the shell and the renderer". Industry still serves; the renderer's code lives here. Reword or read as met | the 2.2 planning session, then tehas-standard |
| Q6 | The oracle's built run needs `cargo xtask oracle-fixture`, which runs industry's router. It stays in industry, reading the scripts from the Interface (B7). The Interface could later serve a fixture of its own from models | the 2.2 planning session |
| Q7 | Drift between the clone and the 2.1 line until 2.2 opens. 2.1 is still moving (#2743 added page-model property tests after beta.2). Kept small by `cargo xtask sync check` against each new industry v2.1.x tag, run by the Interface's lead at each tag, and by B1 | the programme manager |
| Q8 | The 2.2 base branch of tehas-industry: `origin/main` is behind the 2.1 line. Unverified which branch the 2.2 core batch works on | the programme manager |
| Q9 | The wizard's front end (A10): in this move or not | the 2.2 planning session |
| Q10 | Whether P1 to P3 run in alpha.2 or wait for a later 2.x minor | the programme manager |
| Q11 | The kit's `events.js` holds a factory contract (`api/events.txt`); moving the kit ties the Interface's releases to it | the 2.2 planning session |
| Q12 | E4: sign-in moved as a library inside industry's process, a 2.x minor | the owner and the programme manager |
| Q13 | E6: the Interface as its own program and unit, 3.0 or a 2.x minor | the owner and the programme manager |
| Q14 | Two doors: the forwarding door at `/annex/<name>/` for people, and the annex API on the internal listener for plants, in place of one door forwarding `/annex/obeya/...` to Obeya's plant (section 8.3) | the owner and the programme manager |
| Q15 | The registration crates and the U crates kept out of the Interface's frozen surface (`unstable-routes`) until their industry feature ships | the programme manager |
| Q16 | tehas-flags: `gh` does not find `tehas-app/tehas-flags` and the clone has no tag, so industry cannot pin it yet (unverified whether it lives elsewhere) | the owner |
| Q17 | The pair keys `replaces` and `purge`: in `.tehas/features.toml`, if tehas-flags accepts unknown keys, or in `.tehas/pairs.toml` | the programme manager, with tehas-flags' maintainer |
| Q18 | The purge pull request: a token for the Interface's release workflow to open pull requests in tehas-industry | the owner (a secret), the lead (the workflow) |
| Q19 | The list of outside callers in section 11 | the owner |
| R1 | A missed `set_version` call shows a wrong footer; the route snapshots' HTML lengths catch it | caught by tests |
| R2 | Two askama versions if the pins drift; both sides pin `0.14` and `cargo tree -d` is part of B6's acceptance | the lead |

**Corrections to the code facts in the brief and the first plan.**

- `console.rs` does not draw a page and is not part of the seam: it is the
  console log client over MCP (section 2).
- `fragment.rs` is the host bridge's merge of Obeya's fragment and the
  surface generator reads it by path; it stays in industry. The first
  plan's table lists it among the moving files.
- No industry program uses `crates/a2ui`; only `crates/xtask`'s tests do.
- `crates/wizard` has a front end of its own, not named in the brief.
- `tehas-ports` is vendored, not a git dependency, and `deny.toml` forbids
  git dependencies (Q2, Q3).

## 10. The second workstream: the router built from registrations

The mechanical move (sections 1 to 7) comes first and waits on nothing
here. This workstream is real work beside it, in the same task format.

### 10.1 What it builds

1. The Interface's own route tables for the core pages.
2. The forwarding door: `/annex/<name>/...` on the people's site,
   forwarded to that annex's plant, which owns those routes (10.3).
3. The annex API: what a plant asks of industry, generic over every
   registered annex, on industry's internal listener (10.4). This is where
   Obeya's 28 routes go.
4. Annex UI from packages, as today (`web/annex_view.rs`, moved as a
   library at E3).
5. Menus from view lists, as today (`web/view_lists.rs`, E3).

### 10.2 The tasks

Stages: "A" is window A (Interface only, can start now, after A11; it
does not hold up alpha.1); "2.3" and "2.4" are industry minors, each with
Obeya's matching release in the same set.

| Id | Repo | What | Files | Depends on | Acceptance | Size | Stage |
| --- | --- | --- | --- | --- | --- | --- | --- |
| R1 | tehas-interface | Registration types and the pure router builder: `Registration { part, kind: Core \| Door \| AnnexView, prefix, methods, audience, stream }`, the door document's type (10.3), a function from a set of registrations to one ordered route table: a core route wins a clash, a clash between two parts drops both and says so, same order on every run | `crates/routes/**` (`tehas-interface-routes`) | A11 | unit tests and property tests: any set of registrations gives a table with no overlap and the same order on every shuffle of the input | M, about 600 written | A |
| R2 | tehas-interface | `crates/server` (`tehas-interface-server`): an axum `Router` from R1's table; the forwarding door's handler (10.3) over two traits industry supplies, `Sessions` (who is signed in, may this person read this repository) and `Plants` (the URL and derived door key of a registered annex); tests against a fake plant served in process: pass-through of status and body, a server-sent stream passed frame by frame, the header rules, each refusal's problem shape, the signature | `crates/server/**` | R1 | `cargo test -p tehas-interface-server --locked` with the fake plant | L, about 1,400 written | A |
| R3 | tehas-interface | The core page table: industry's page routes (`landing_router`, `chat_router`, `auth_router` and the page arms of `site`) as a registration table of paths and handler names, with a test that the table names the same paths as industry's routers at the sync tag (from `crates/workshop/tests/fixtures/route-snapshots.json`'s case names, copied by the sync) | `crates/pages/src/routes.rs` | R1; B1 refreshes it | the test passes against the copied fixture | M, about 300 written | A |
| R4 | tehas-industry | Behind the flag `ui-router` (section 12): industry builds its page routers from R3's table through R2's builder (E2); the handlers stay industry's and are bound by name; the hand-written routers stay the branch not taken | `crates/workshop/src/web.rs`, `ui.rs` | B6, R2, R3 | the route snapshots and B4's `pages_frozen` pass with no fixture changed, with the flag on and off in a test build; in the shipping release, the purge of `web-router` (12.2) and `cargo xtask pairs check` | M, about 500 written, the hand-written routers deleted at the purge | 2.2 to 2.5, building until it passes |
| R5 | tehas-industry | Behind the flag `annex-api`: the annex API on industry's internal listener (the workshop's loopback address, or a socket in the state directory; no new setting): the ten APIs of 10.4 under `/v1/<api>/...`, generic over registered annexes, admitted by the annex key and the grant words admins already write in `[annex.<name>] grants`; the handler bodies of `web/obeya.rs` moved behind them, the old routes calling the same bodies until 3.0; with the flag on, `annex` joins the served APIs and `/annex/obeya/*` is not mounted | `crates/workshop/src/web/annex_api.rs` and a module per API; `web/obeya.rs` thinned to calls | B6, F1 | a test per route of 10.4 over recorded answers; the grant words of `deploy/README.md` admit the same calls as today; the Obeya route tests pass with the flag off | L, about 1,800 changed | 2.2 to 2.5 |
| R6 | tehas-annex-obeya | Behind Obeya's flag `industry-annex-api`: Obeya's industry adapter calls the annex API at its new address when industry serves `annex` (10.3, 12.3), else the old routes; Obeya's own rules move to its plant: its answer shapes, its five sentences, the release planning view, the problem report (10.4) | Obeya's `crates/adapters/src/industry/**` and its plant | R5 (or a fake of it), F3 | Obeya's gate; Obeya's scenarios against an industry build with `annex-api` on and off | L, about 1,200 written | any Obeya release of the 2.2 to 2.5 sets |
| R7 | tehas-industry | The purge of the pair `annex-api` replaces `annex-obeya-routes` (section 12.2): ship `annex-api` on by default; delete `App::obeya_route`, the rest of `web/obeya.rs`, the rules Obeya took from `workshop_sync::obeya`, their tests and samples; `python3 -m tehas_flags remove annex-obeya-routes`; record the departures of 10.5; `annex = "1.0"` takes the `obeya` line's place in `api/versions.toml` | as named, `api/surface-2.1-departures.txt` (or 2.x's), `api/versions*` | R5, and R6 shipped in Obeya's release of the same set | `cargo xtask pairs check`; `cargo xtask surface check`; `cargo xtask api-versions check` | M, about 200 written, about 2,500 deleted | the minor where R5 and R6 both pass |
| R8 | tehas-industry | Behind the flag `ui-door`: the forwarding door at `/annex/<name>/` on the people's site, mounting R2; each plant's door document read like its view list (start, change, 120 s keep, size cap); `api/door.schema.json`, `door = "1.0"` in `api/versions.toml`; `industry status --json` lists each part's door entries beside `view_lists` | `crates/workshop/src/web/door.rs`, `api/` | R2, F1 | a test with a fake plant through industry's whole router; `cargo xtask api-versions check` | L, about 900 written | 2.2 to 2.5 |
| R9 | tehas-annex-obeya | Behind Obeya's flag `door-screens`: Obeya's screens reach the plant through the door: the UI plugin embedded in its package (framed by the shell) and its surfaces call `/annex/obeya/...` on the people's site; whether Obeya's own site stays is Obeya's project manager's call | Obeya's `plugin/` and plant | R8 (or a fake door), F3 | Obeya's oracle scenarios through the door, and without it | M, about 500 written | any Obeya release of the 2.2 to 2.5 sets |

Tracks: R1, then R2 and R3 in parallel (window A). In industry, after B6
and F1, R4, R5 and R8 in parallel, each switched off until it passes; R6
and R9 in Obeya beside them; R7 when R5 and R6 both pass. Section 12.4
has the whole set of tracks.

**Where the two workstreams meet.**

- M1: R2's `crates/server` and R1's `crates/routes` sit beside
  `crates/pages` (section 4.1); nothing of the mechanical move moves again.
- M2: B6's `ui.rs` is the seam R4 rebinds.
- M3: B4's `pages_frozen` and the route snapshots are R4's acceptance.
- M4: B1's sync refreshes R3's copied route fixture.
- M5: B10's freeze. R1 to R3 are public items of the Interface. They are
  marked unstable (a cargo feature `unstable-routes`, off by default and
  left out of `api/surface-2.2.txt`) until the industry feature that uses
  them ships, so the 2.2 freeze does not hold them. Programme manager's
  call (Q15).

**Dropped because no URL is kept for its own sake:** a shim that forwards
`/annex/obeya/f/...` to the annex API; compatibility answers in the new
API's shape; an alias for the annex API's new address. The old routes are
not glue either: while `annex-api` is building they are the live path,
and the release that ships `annex-api` on by default purges them
(section 12.2).

### 10.3 The forwarding door

- **Registration.** A plant registers by what industry already holds,
  `[annex.<name>] url`, its key and its grants, plus a door document it
  serves at `GET /door` beside `GET /view-list`:
  `{"door": 1, "part": "obeya", "routes": [{"prefix": "/f/{factory}/", "methods": ["GET", "POST"], "for": "repository-readers", "stream": false}]}`.
  The schema is industry's (`api/door.schema.json`), closed like the view
  list's. Read at start and on change, with the view list's caps and keep
  time; a refused document leaves that part's door closed and says so in
  `industry status --json`.
- **The person.** The people's site session (`__Host-industry_session`),
  checked by the Interface's sign-in. The route's `for` is checked before
  forwarding: `signed-in`, `repository-readers` (with `{factory}` from the
  path, as `obeya_reader` checks today), `admins`.
- **The annex.** The door signs each forwarded request with a key derived
  from the annex key (HKDF, label `door`): `x-industry-door:
  t=<unix>,sig=<HMAC-SHA256 over method, path, t, login>`. The plant
  refuses a signature older than 60 s. No new secret.
- **Headers sent to the plant.** `x-industry-annex: <name>`,
  `x-industry-person: <login>`, `x-industry-door`, `x-industry-apis`,
  `x-request-id` (made when absent), `x-forwarded-proto`,
  `x-forwarded-host`, and from the browser only `accept`, `content-type`,
  `content-length`, `if-none-match`, `last-event-id`. Dropped: `cookie`,
  `authorization`, every `x-industry-*` the browser sent, hop-by-hop.
- **Headers sent back.** The plant's, without `set-cookie` and hop-by-hop
  headers; the people's site's own security headers on top. The door
  passes `application/json`, `application/problem+json` and
  `text/event-stream` only: a plant sends data, not markup (UI layer rule
  1), so any other type answers 502.
- **Errors.** The plant's status and body pass as they came. The door's
  own answers are RFC 9457 problems in the one shape (`site::problem`,
  #2093): 401 sign in, 403 forbidden or not a reader, 404 no such route
  registered, 413 body too large, 502 the plant refused or broke, 504 no
  answer in 10 s. A failing plant never blocks sign-in or another part
  (rule 4, fail to plain).
- **Streaming.** `text/event-stream` is passed frame by frame, unbuffered,
  with no overall timeout, a comment line every 15 s when idle, an
  unfinished event bounded as the gateway bounds one (#2199,
  `crates/gateway/src/proxy/relay.rs`), and closed when the person's
  session ends. Obeya's events today are made by industry
  (`obeya_events`); after R6 the plant subscribes to the annex API's
  `events` and serves its own stream through the door.

### 10.4 Obeya's 28 routes, and the annex API that replaces them

The annex API, on industry's internal listener, named by what it serves:
**registry** (which factories an annex is on for), **people** (the frame
session trade and end, who, may read, may write, and writes made as the
person), **tickets** (the open tickets, one ticket with its chat and
preview, an entry, act, comment, withdraw, change, text, file),
**flow** (a ticket's events), **queue** (read, move), **releases** (read,
offers, prepare, release, plan, apply, place), **sessions** (a ticket's
cycle console over the factory's MCP), **activity** (the millwright's),
**skills** (the factory's), **events** (a factory's stream and a
person's chat).

| Route today (`/annex/obeya/...`) | What it does | Industry state it needs | Annex API | Where it ends |
| --- | --- | --- | --- | --- |
| `POST take` | trades a `/auth/frame` code for a frame session | `workshop-auth` frame sessions | people | annex API |
| `GET serves` | the factories Obeya is on for | annex registry, `ObeyaAccess` | registry | annex API |
| `POST signout` | ends the frame session | `workshop-auth` | people | annex API |
| `GET who` | the person, repositories, `can_read`, `allowed` | `wizard_api::who`: people, store, known repos, sites | people | annex API; the composition Obeya shows moves to the plant |
| `GET f/<f>/tickets` (also as itself) | the open tickets | the board's tabs, the store | tickets | annex API |
| `GET f/<f>/queue` (also as itself) | the order of work | `queue_json`, the queue view | queue | annex API |
| `POST f/<f>/queue` | moves a ticket, as the person | `queue::{Order, Pin}`, GitHub as the person | queue, people | annex API |
| `GET f/<f>/releases` (also as itself) | the releases and offers | `workshop_sync::milestones` (`Offers`, `Lineup`), `queue::release::Board` | releases | annex API; Obeya's view of it to the plant |
| `POST f/<f>/releases/prepare`, `release`, `plan`, `apply`, `move` | release presses, as the person | `queue::release` (`Plan`, `Slot`, `Write`), milestones, GitHub | releases, people | annex API; the plan's presentation to the plant |
| `GET f/<f>/skills` | the factory's skills for Obeya's chat | factory API, `ChatHost::Obeya` | skills | annex API (the chat host word becomes the annex's name) |
| `GET f/<f>/ticket/<n>` | the ticket with its chat and preview | the store's chat rows, the board, the ticket port | tickets | annex API |
| `GET f/<f>/ticket/<n>/entry/<id>` | one chat entry | the store | tickets | annex API |
| `GET f/<f>/ticket/<n>/debug` | the ticket's flow | `workshop_sync::flow` | flow | annex API |
| `GET f/<f>/ticket/<n>/session` | the cycle's console | `console.rs`, factory MCP | sessions | annex API |
| `POST f/<f>/ticket/<n>/act` | a press, or an answer to the millwright's ask | the ticket port (`tehas_ports::Outcome`), the store | tickets | annex API |
| `POST f/<f>/ticket/<n>/comment` | a keyed comment, as the person | GitHub as the person, `CommentKey` in the store | tickets, people | annex API |
| `POST f/<f>/ticket/<n>/withdraw`, `change` | the wizard's withdraw and change | `wizard_api` (`Withdrawn`, `Changed`), the store | tickets | annex API |
| `POST f/<f>/ticket/<n>/text` | edits the ticket's text | GitHub as the person, freeze check | tickets | annex API |
| `GET f/<f>/activity` (also as itself) | the millwright's activity | `workshop_sync` activity | activity | annex API |
| `POST f/<f>/file` | files a new ticket, sub-issue link, problem label | `wizard_api` filing, `write_as`, `link_sub`, `mark_problem` | tickets, people | annex API |
| `GET f/<f>/report`, `POST f/<f>/report` | can the person file a problem with Obeya; file it in Obeya's own repository | `report.rs`, GitHub as the person | people (a write as the person, limited to the annex's own repository) | the plant: it is Obeya's own feature |
| `GET f/<f>/events` | the factory's stream and the person's chat | the board's broadcast, the chat store | events | annex API; the plant re-serves it through the door (R9) |

That is 4 door routes and 24 factory routes; 4 of the 24 also answer
the annex as itself. Every operation stays industry's: Obeya's rules
are presentation and policy. What moves to the plant is `report`, the
shape of `who`, the release plan's presentation and Obeya's sentences.
Unverified in detail: which parts of `workshop_sync::obeya` (`Machine`,
`Releases`, `asks`) are Obeya's policy and which are industry's release
logic; R5's first step reads them and records the split.

### 10.5 Surface rows each step changes

A replaced piece's rows leave the list in the release that purges it
(section 12.2), each an owner-approved departure in that release's
departures file (`api/surface-2.1-departures.txt` today), with no URL
glue.

| Step | Rows |
| --- | --- |
| 2.2 mechanical move (B1 to B12) | none |
| F1 | additions: `section industry.toml [flags]` and one `setting` row per feature, optional, at its record's default |
| R4, its purge | none (page paths are internal) |
| R5 | additions only: `annex 1.0`; the annex API is on the internal listener, not in the public list |
| R7, the purge of `annex-obeya-routes` | departures: the 28 `route ... /annex/obeya/...` rows; `header x-industry-annex`, `header x-industry-annex-key` and, if no other public route still carries them, `header x-industry-apis` and `header x-industry-session` (the generator decides: the wizard's routes carry `x-industry-session`); the 5 `obeya-sentence` rows; the `obeya` API version line. Kept: the `[annex.<name>]` settings with `grants`, `url`, `listen`, `INDUSTRY_ANNEX_OBEYA_KEY`, `industry annex apply`, all host-side |
| R8 | additions: `route * /annex/<name>/...` rows the generator reads from the door, `header x-industry-door`, `header x-industry-person`, `door 1.0` |
| The purge of `industry-signin` (E4) | `route GET /auth/frame`, `route POST /annex/obeya/take`, `route POST /wizard/take` only if their paths change |
| 3.0 | the `/host/*` rows and `bridge-menu-item obeya` with the dashboard (r30-legacy-ui); the Interface's flags retired (r30-cleanup) |

### 10.6 Order, releases and the contract

| Step | Can start | Fits | Suggested release |
| --- | --- | --- | --- |
| R1, R2, R3 | now, Interface only, after A11 | no industry contract involved | Interface alphas, unstable until it ships |
| R4, R5, R8 | after B6 and F1 | a 2.x minor: `building` (off, refused in a release build) until it passes; then shipped on by default and its pair purged in the same release; no new setting beyond the optional `[flags]`, no secret, no unit | the first of 2.2 to 2.5 where it passes; my suggestion: R4 and R5 in 2.3, R8 in 2.4 |
| R6, R9 | beside them, in Obeya | Obeya's releases in the same sets | with R5 and R8 |
| R7 | R5 and R6 both pass | a 2.x minor, with the owner's approval of its departures | the same minor |

Nothing here waits for 3.0.

## 11. What outside callers use, kept stable

The owner to confirm. Everything not on this list may change in a 2.x
release when our own callers move in the same set, as an owner-approved
departure.

| Kept stable | Outside caller | Where it is pinned |
| --- | --- | --- |
| tehas's plugin API: `/_kit/_v/<version>/<file>` and the plugin contract | third-party plugins | tehas-factory `console/plugin/src/gate.rs`, `gate/path.rs`; tehas's contract |
| `view-list 2.0` and its schema, `a2ui 2.0` and the chat catalog | plugin builders write view lists and surfaces against them (`docs/specs/2026-12-01-ui-layer.md` 7.2: "public, because plugin builders write against it") | `api/view-list.schema.json`, `api/chat-catalog.schema.json`, `api/versions/` |
| The model gateway: `/<pool>/v1/...`, its key and issue header, its statuses and content types | model clients, SDKs, people's own tools (`endpoints` on the landing page) | `gateway-*` rows |
| The senders' messages: `POST /api/<factory>/messages`, `GET /api/<factory>/messages/<id>` | outside senders with `[workshop.senders.<name>]` and `INDUSTRY_WORKSHOP_SENDER_<NAME>` | `docs/contract.md`, "The senders' messages to the chat" |
| `GET /health` | operators' monitoring (unverified who calls it) | `route GET /health` |
| The `industry` command line: commands, flags, exits; `tehas industry` | admins and their scripts | `command`, `flag`, `exit` rows |
| Settings, sections, values and secrets on a host, the files industry reads | admins | `setting`, `section`, `value`, `secret`, `file` rows |
| `industry status --json` (`"api": 2`) and the other `--json` outputs | operators' tools | `api/status.schema.json` |
| GitHub labels, markers, milestone names | people and outside tools reading the repositories | `label`, `marker`, `milestone-*` rows |

Our own callers, not kept for their own sake: Obeya (`/annex/obeya/*`),
the wizard's pages (`/wizard/*`, `/auth/frame`), the factory's dashboard
(`/host/*`), the pages' own `/api/*` calls other than the senders', and
`factory-api`'s public items (read by industry's crates and tehas-e2e;
unverified that nothing outside reads them).

## 12. Feature flags and the hand-over

### 12.1 The mechanism

tehas-standard v3 rule C11, as the tehas-flags library implements it
(read at its local clone, commit 8fdc040; `README.md`, `example/`). Each
repository keeps `.tehas/features.toml`, generates a typed registry
(Rust `Feature` and `REGISTRY`, JavaScript `FEATURE` and `REGISTRY`) with
`python3 -m tehas_flags generate`, reads `[flags]` from its program's
settings with `Flags::from_setting`, and chooses old or new at one seam
per feature. States: `building` (off; a release build refuses it with 78;
`retire-by` within 90 days of `added` unless a `why` says otherwise),
`shipped`, `retiring`, `retired`, then removed. Work orders follow the
same pattern across 2.2 to 2.5; so does this.

- **Industry** reads `[flags]` from `industry.toml`, a new optional
  section (F1), and builds two flag sets from it: its own registry and
  the pinned Interface's. Feature names are unique across the set: the
  Interface's start with `ui-`.
- **The Interface** is a library: it holds its record and generated
  registries, and takes its flag values from industry. Its Rust takes a
  `Flags` value; its pages get `data-flags` (the Interface's flags, on or
  off) and `data-apis` (the APIs industry serves) on the shell's root
  element, written server-side by the shell template, so the scripts read
  both with no extra request (F2).
- **Obeya** keeps its own record and reads its own settings (F3).

**How the two sides of one feature agree.** The backend advertises, the
front end asks. A backend feature that serves an API adds it to the
served APIs only when its flag is on: `wire::SERVED_APIS` becomes the
static list plus the APIs of the features that are on, shown in
`industry status --json` under `apis`, in `x-industry-apis`, and in the
pages' `data-apis`. A front-end feature is in effect only when its own
flag is on and the API it needs is served. So either side can land first:
a front end with no backend stays on its old drawing; a backend with no
front end serves an API nobody draws. Obeya asks the same way: its plant
reads industry's served APIs (`GET /v1/apis` on the internal listener,
else `x-industry-apis` of its last answer). I prefer this to reading
another side's flag names: an API version is already the contract
between the parts, survives E6 (separate processes) unchanged, and is
checked by `fits` when an annex names what it needs.

### 12.2 The pairs, and the purge

Every replaced piece is one pair: a new feature and the industry
feature (or code) it replaces. The pairing lives in the new feature's
record entry, `replaces = "tehas-industry:<feature>"`; the old feature's
entry in industry's record lists what goes with it,
`purge = ["crates/workshop/src/web/obeya.rs", ...]`: its handlers,
templates and assets, tests and samples. The surface rows go through the
generator and are recorded as approved departures. If tehas-flags refuses
unknown keys (unverified), the two keys live in `.tehas/pairs.toml`
beside the record instead (Q17).

The life of a pair, release by release:

| | Before it is ready | The release that ships it | Later 2.x | 3.0 |
| --- | --- | --- | --- | --- |
| New feature | `building`: off, refused in a release build | `shipped`, `default = true` | `retiring`, `removal = "3.0.0"` | `retired`, its checks deleted (r30-cleanup) |
| Old industry feature | `shipped`, on, `retiring` once the new one is building (E8) | purged: code deleted, `tehas_flags remove`, departures recorded | gone | gone |

No release has a pair with both sides on, or both off, and no shipped
new feature is `default = false` while its old side lives.

**The mechanism.** I pick a check in industry's CI that reads both
records, with the Interface's release workflow opening the purge pull
request, and tehas-e2e checking the release set:

1. **`cargo xtask pairs check` in tehas-industry (F4).** Industry pins the
   Interface, so it is the one place that sees both records at exact
   commits: its own `.tehas/features.toml`, and the Interface's at the
   pinned commit, read from the Cargo checkout (`cargo metadata` gives its
   path). It fails when a pair has the new side `shipped` with
   `default = true` (or retired) while industry's old feature is still in
   the record or `tehas_flags uses` still finds it, or the new side not
   shipped while the old one is removed. Its failure prints the purge
   plan: the paths of `purge`, the `uses` lines, the surface rows that
   would go. Pairs inside industry (`annex-api` and
   `annex-obeya-routes`) are checked the same way.
2. **The purge pull request.** When an Interface tag flips a pair to
   shipped, the Interface's release workflow opens a draft pull request
   in tehas-industry: the repin to that tag, the `purge` paths deleted,
   `tehas_flags remove <old>`, the regenerated surface with the departure
   lines filled in, and the seam collapsed to the new branch where the
   code allows. It fails CI until an agent finishes what the deletion
   leaves; the lead lands it. It needs a token that may open pull
   requests in tehas-industry (a secret, the owner's) and is a change to
   a workflow (a gate file, the lead's) (Q18).
3. **At start (F1).** Industry refuses, with 78, settings that turn a
   pair both on or both off in a test build.

Why not a tehas-flags `check` rule that knows about pairs: the library
reads one repository's record and no file of another; pairs need two
records at pinned commits, which only the consumer knows. The library
may grow it later.

### 12.3 The release-set check

A test in tehas-e2e, `tests/pairs.rs` (F5), run at tag attempts as
every e2e run is: from the manifest's tags of tehas-industry,
tehas-interface and tehas-annex-obeya, it reads each record at its tag
and asserts for every pair that exactly one side is reachable: the new
side `shipped` with `default = true` and the old side removed, or the new
side not shipped and the old side live. It also asserts that no shipped
feature of a pair is `default = false`. This enforces the rule of one.

### 12.4 The pieces, their flags and their seams

The mechanical copy is not flagged per page: B6 replaces code by the same
code, proven byte for byte by `pages_frozen`, so there is no behaviour to
choose between, and a flag would mean keeping both copies, which the rule
of one forbids. P1 to P3 are not flagged for the same reason. Flags start
where behaviour can differ.

| Piece | New feature (repository) | Replaces | Seam | Default before ready, at ship, after | Suggested ship |
| --- | --- | --- | --- | --- | --- |
| Page routes from registrations (R4, E2) | `ui-router` (Interface) | `tehas-industry:web-router`: the hand-written page routers of `web.rs` | the router constructor in industry's `ui.rs` | building off; shipped on, `web-router` purged; retiring | 2.3 |
| Static files (U1) | `ui-files` (Interface) | `tehas-industry:web-files`: the asset arms of `web.rs`, `site::modules`, `site::gzip` for pages | the asset route registration | as above | 2.3 |
| View lists and annex UI (U2, E3) | `ui-views` (Interface) | `tehas-industry:web-views`: `view_list.rs`, `web/view_lists.rs`, `web/annex_view.rs` | the list poll's start and the `<annex>-view` site arm | as above | 2.4 |
| Sign-in (U3, E4) | `ui-signin` (Interface) | `tehas-industry:web-signin`: `auth_router`, the `workshop-auth` wiring | the auth router registration | as above | 2.4 or 2.5 |
| Forwarding door (R8) | `ui-door` (Interface server crate, mounted by industry) | nothing in industry; its people's side pairs with Obeya's below | the door's route registration | building off; shipped on | 2.4 |
| Obeya's screens through the door (R9) | `door-screens` (Obeya) | `tehas-annex-obeya:own-site`: the same screens on Obeya's own site, if they are the same | Obeya's plant start | building off; shipped on, own site purged | with `ui-door` |
| The annex API (R5, R7) | `annex-api` (industry) | `tehas-industry:annex-obeya-routes` | the workshop's start: the internal listener and the served `annex` API | building off; shipped on, old routes purged | 2.3 |
| Obeya on the annex API (R6) | `industry-annex-api` (Obeya) | `tehas-annex-obeya:obeya-routes-client`, its adapter's old calls | Obeya's industry adapter constructor | building off; shipped on, old client purged | with `annex-api` |
| The Interface's own program (U4, E6) | `ui-program` (industry) | `tehas-industry:web-server`, the workshop's people's listener | `industry workshop create` and the unit it writes | building off; shipped on | 2.5 or 3.0 (Q13) |

### 12.5 What may coexist

Only backend functions that people cannot reach, and only in test
builds or as unmounted code: the Interface's `crates/server`, `views` and
`auth` linked into industry but not mounted while their features are
`building`; the annex API on the internal listener in a test build while
`/annex/obeya/*` still serves Obeya; the page-data trait of E2 beside
industry's own handlers. A building feature is refused in a release
build, so no release carries two paths of anything. None of these is
ever a second page, a second route for a person, or a second sign-in.

### 12.6 The tasks

| Id | Repo | What | Files | Depends on | Acceptance | Size | Stage |
| --- | --- | --- | --- | --- | --- | --- | --- |
| F1 | tehas-industry | Take tehas-flags: `.tehas/features.toml` with industry's replaced pieces as features (`web-router`, `web-files`, `web-views`, `web-signin`, `annex-obeya-routes`, `web-server`: `shipped`, on, each with `seam` and `purge`), the generated registry, `[flags]` in the settings crate, the flags read at start in `industry` and the workshop, the Interface's registry read from the same table, `apis` computed, `flags` in `industry status --json`, the start-up refusal of a pair both on or both off; the `generate --check` CI step is the lead's | `.tehas/features.toml`, `crates/settings/**`, `crates/wire/build.rs`, `crates/workshop/src/main.rs` | B6; tehas-flags pinnable (Q16) | `python3 -m tehas_flags check`; `generate --check`; a test of each refusal | M, about 600 written | 2.2 window |
| F2 | tehas-interface | Its record (`ui-router`, `ui-files`, `ui-views`, `ui-signin`, `ui-door`, each `building`, with `replaces`), generated Rust and JS registries, the `Flags` hand-in, `data-flags` and `data-apis` in the shell, `flags.pure.js` with its property test | `.tehas/features.toml`, `crates/pages/**` | A11 | `generate --check`; the pages' tests with the flags on and off | M, about 500 written | A |
| F3 | tehas-annex-obeya | Take tehas-flags, if Obeya has not (unverified): `industry-annex-api`, `door-screens`, and its old pieces as features with `purge` | Obeya's `.tehas/features.toml`, its settings | none | `python3 -m tehas_flags check` | M, about 400 written | any Obeya release |
| F4 | tehas-industry, tehas-interface | `cargo xtask pairs check` in industry (12.2); the purge pull request step in the Interface's release workflow (lead, gate file, with the owner's token) | `crates/xtask/src/pairs.rs`; `.github/workflows/release.yml` of the Interface | F1, F2 | a fixture of each failing case; a dry run of the purge step against a scratch fork | M, about 500 written | 2.2 window |
| F5 | tehas-e2e | `tests/pairs.rs`, the release-set check (12.3) | `tests/pairs.rs`, `manifest.toml` gains the Interface's tag | F1, F2 | it fails on a manifest with a pair both on, passes on the real one | S, about 250 written | 2.2 window |
| U1a | tehas-interface | `crates/server` serves the files: industry's asset arms, `site::modules::plain` and `site::gzip` copied, over the pages' `assets` | `crates/server/src/files.rs` | R2 | the asset answers equal industry's route snapshots for the asset cases | M, about 300 written, about 400 copied | A |
| U1b | tehas-industry | Ship `ui-files`, purge `web-files` | as `purge` lists | U1a, F1, F4 | route snapshots unchanged; `cargo xtask pairs check` | M, about 150 written, about 500 deleted | a 2.x minor |
| U2a | tehas-interface | `crates/views`: `view_list.rs`, `web/view_lists.rs`, `web/annex_view.rs` copied as a library over two traits, `Registry` (annexes, URLs) and `Vouched` (the vouched sets), with their tests | `crates/views/**` | R2 | the copied tests pass over fakes | L, about 500 written, about 5,000 copied | A |
| U2b | tehas-industry | Ship `ui-views`, purge `web-views`; status reads the lists through the trait | as `purge` lists | U2a, F1, F4 | `industry status --json` `view_lists` unchanged in shape; `cargo xtask pairs check` | M, about 400 written, about 5,000 deleted | a 2.x minor |
| U3a | tehas-interface | `crates/auth`: `workshop-auth` (1,103 lines) and the auth routes, over two traits, `Secrets` (the App's credentials, the cookie key) and `Readers` (may this person read this repository) | `crates/auth/**` | R2 | the copied auth tests pass over fakes | L, about 600 written, about 2,500 copied | A |
| U3b | tehas-industry | Ship `ui-signin`, purge `web-signin` and the `workshop-auth` crate; Obeya's and the wizard's pages moved to any new path in the same set | as `purge` lists | U3a, F1, F4 | the sign-in route snapshots; `/auth/frame` tests; `cargo xtask pairs check` | M, about 400 written, about 3,000 deleted | a 2.x minor |
| U4 | tehas-industry, tehas-interface | The Interface as its own program (E6) behind `ui-program`: the binary in the Interface, the unit `industry workshop create` writes, the internal socket; purge of `web-server` | as named | U1b to U3b, R4, Q13 | the upgrade hop installs and starts it with no new setting; e2e | L, about 1,500 written | 2.5 or 3.0 |

### 12.7 Parallel tracks

With flags, the pieces no longer wait on each other. At most 10 tracks:

| Track | Tasks | Window |
| --- | --- | --- |
| 1 | The mechanical move: A0 to A11, then B1 to B12 | A, then 2.2 |
| 2 | Flags: F2 now; F1, F4, F5 in the 2.2 window; F3 in Obeya | A and 2.2 |
| 3 | Page models: P1, P2, P3 | A |
| 4 | Router from registrations: R1, R3, then R4 | A, then 2.2 to 2.5 |
| 5 | The door: R2, then R8 | A, then 2.x |
| 6 | The annex API: R5, R7, with Obeya's R6 | 2.x |
| 7 | Obeya through the door: R9 | 2.x, after R8 |
| 8 | Files: U1a, then U1b | A, then 2.x |
| 9 | Views: U2a, then U2b | A, then 2.x |
| 10 | Sign-in: U3a, then U3b | A, then 2.x |

U4 and the kit phase take a track when one frees. The only order across
tracks: every industry task needs B6 (the pin) and F1 (the flags); every
purge needs F4; R2 comes before U1a, U2a and U3a. Each lands, switched
off, in any minor from 2.2 to 2.5; 2.1 takes nothing.
