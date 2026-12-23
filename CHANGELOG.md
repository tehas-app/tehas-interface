# Changelog

The Interface's changes, one section per release, newest first. The
Interface begins with this release; there is nothing before it.

## Unreleased

## [2.3.0-alpha.8] (2026-12-23)

The Interface's own program signs people in through its industry, and an annex
in its frame too. It shows a factory's pages to whoever may read that factory's
repository, draws the page of a view that an annex opens as a page, and says how
old its numbers are and what failed since. Every press names the person its page
was drawn for. It needs an industry that answers the calls named below, and the
crates' interface changes.

- The client has the calls that sign a person in and out, 25 to 29
  (tehas-app/tehas-interface#106): the provider's address, the person for a
  code, whether somebody may read a factory's repository, the sign-out, and
  the code for an annex's page. The program gets a login and a random handle,
  never the person's token. Each call goes out once and has a time limit, and
  no error or log line shows what was sent.
- A person signs in to the program through industry
  (tehas-app/tehas-interface#112): it asks industry for the provider's address
  and hands it the code, and keeps a login and industry's random handle, never
  a token. When industry refuses or does not answer, a page says so in a
  sentence, with a link to begin again.
- A session ends 24 hours after its sign-in at the latest, and earlier when the
  sign-in ends at the provider or after 12 hours without a request on any of
  the sites. A restart of the program ends every session. An open live stream
  ends with its session, and so does a hand-off to another site that is still
  under way.
- A sign-out ends the session of the browser's cookie, and every session on the
  other sites that comes from the same sign-in, whatever industry answers. When
  a browser that has a session on a site signs in there again, the old session
  ends in the same way.
- When industry answers that the provider no longer takes a person's sign-in,
  the session it was asked about ends, with that person's older ones in all
  their browsers. One they signed in to later stays until the same is said of
  it or of a later one, and for 24 hours after its sign-in at the most.
- The program tells industry once of each handle that has no session left. It
  does not tell it again when industry does not answer, and a restart tells it
  nothing.
- On https the session cookie has the `__Host-` prefix on every site. A sign-in
  under way is held by the browser, and is good for one way back. Two tabs that
  sign in at once share its cookie, and the last answer to reach the browser
  says what is in it: one of the two may have to begin again.
- A sign-in that is refused leaves one line in the program's log, with the step
  it came to or the status industry answered. No code, state, handle, login or
  address is in it.
- The program does not start when the origins industry names do not agree with
  one another, or are http under a suffix of more than one label.
- What the crates offer changes with it.
  - tehas-interface-auth, gone: `Failed`, `Person::token`, `Auth::names`,
    `Auth::pending`, `host_names`, `host_site_cookie` and
    `clear_host_site_cookie`.
  - tehas-interface-auth, changed: `Person::new` takes the login, industry's
    handle and the end of the sign-in at the provider. `Auth::start` asks for
    no link and answers a `Start`. `session_of` takes the site too. `Exchange`
    has an async `link`, whose state is a `Secret`, and a new `sign_out`, which
    answers a `Told`. `Given` has a new field, `log`. `SignIn::gate` and
    `SignIn::person` are called on an `Arc`. `Auth::end_login` takes the
    `Person` a call was made for. The session's cookie lasts `SESSION_MAX`, not
    `IDLE`.
  - tehas-interface-auth, new: `SESSION_MAX`, `Person::handle`,
    `Auth::dropped`, `Auth::sweep`, `SignIn::end_login`, `SignIn::sweep`,
    `cookie_names`, `Start`, `Told`, `Log` and the module `names`;
    `SignIn::session` and `SignIn::alive` are public.
  - tehas-interface-inside: `Inside::sign_in_link` takes the code host's web
    host, `SignedIn` has `ends_at`, and `PersonHandle::expose` is public.
  - tehas-interface-model: `Exchanged` has `ends_at`.
  - tehas-interface-pages: `signin_failed` is new.
  - tehas-interface-program: `Refusing` and `refusing` are gone, and `Industry`
    and `through_industry` stand in their place. `call_for` is new. `Mount` has
    no `obeya`, and its `exchange` is made from the `hello` of each start.
- In the program a factory's pages follow its repository, as in industry 2.2
  (tehas-app/tehas-interface#142). Anyone may read the page of a public
  repository's factory, its token numbers and its live stream, signed in or not.
  Of a private one only who may read the repository gets them: another signed-in
  person reads that their account cannot, and who is not signed in is asked to
  sign in, as on every other page. When it cannot be found out, no page answers,
  also for a factory whose repository industry does not know just now.
  A ticket's data and events, and every press, still want a sign-in.
- The shell's bar names a signed-in person only the factories they may read, and
  the page of an annex's view answers for any other as for a factory that does
  not exist.
- The program asks industry each time and keeps no answer. An open live stream
  of a factory ends within seconds once industry no longer says yes. When
  industry answers slowly or not at all it ends within 30 seconds, or within 65
  when that happens while the stream begins.
- In tehas-interface-inside a read ends after ten seconds without its whole
  answer, as an industry that is not answering. A stream has that limit until it
  begins. The public family has none.
- A read of the annexes that fails is in the program's log by its kind, once per
  change and at most every ten minutes.
- An answer that the provider no longer takes a person's sign-in counts only
  while a session of that sign-in is still open. A sign-out in one browser no
  longer ends that person's older session in another when such an answer is under
  way. In tehas-interface-auth `Auth::end_login_in` is new, and
  `SignIn::end_login` ends nothing for a person with no session left.
- A press names the person its page was drawn for
  (tehas-app/tehas-interface#149). When somebody else has signed in to the same
  browser since, in another tab, the press does nothing: the page says who is
  signed in now and keeps what was typed. It holds for the chat, the ticket page
  and its logbook box, the milestones, and an annex's view framed in a page. A
  page that was open during the update works as before.
- The program's pages say how old the token use is and what failed since, as
  industry's own page does (tehas-app/tehas-interface#151): that the gate gives
  no answer any more, that the token use or millwright's activity was not read
  yet, and that the activity did not read the last time, with the rows of the
  last good read under it. Industry is no longer named for a failure that is not
  its own.
- When a call behind a page fails, neither the page nor its stream nor the log
  line about it has the error's own text, only a sentence by its kind. It could
  hold a value of the answer, or the path of the socket. A program that cannot
  start still logs why.
- Numbers of which industry does not say how old they are are drawn with no age,
  and not as read just now.
- With a gate that works the pages have the graph of the tokens of each second
  and their mean from the first drawing on, and it stays when the panel is
  swapped. An open live stream reads the other numbers again every 15 seconds,
  also while the seconds come.
- In the internal API the calls 3 and 6 can say when the last try failed and of
  what kind it was, never its text, and 3 can have the last line of the seconds
  in `live_line`. An industry that sends none of this is drawn as before. In
  tehas-interface-model the module `reading`, `usage::Sent` and
  `usage::sent_line` are new, and in tehas-interface-inside `usage` and
  `activity` answer a `Reading`, so `UsageRead` has lost `age` and has `live`.
- An annex signs a person in inside its frame through the program
  (tehas-app/tehas-interface#112): `/auth/frame` asks industry for the one-use
  code and posts it to the origin it was asked with, and to no other. Industry
  says whose origin that is, and its refusal is shown as it says it, but for one
  that holds the origin or the challenge. Whoever is not signed in signs in first
  and comes back to the same page. The origin and the challenge each have to be
  there once and whole.
- The program passes `/annex/<name>/` on to industry for every annex, not for
  Obeya alone, and from the landing site alone, where industry answers it. A
  name of another shape is a path nobody knows.
- The Room page speaks of any annex, not of Obeya alone.
- What the crates offer changes with it.
  - tehas-interface-auth, gone: `Seat`, `Served`, `challenge`,
    `SignIn::take_frame`, `Given::obeya`, and of `Auth` `frame_code`,
    `frame_take`, `frame_person`, `frame_alive` and `frame_end`. Industry keeps
    the codes and sessions of frames.
  - tehas-interface-auth, new: `Exchange::frame`, which every `Exchange` has to
    have, and its answer, `Framed`.
- `hello` can name the addresses the people's proxy connects from, as
  `proxies` (tehas-interface-model: `Hello` has the new field). It is
  optional, and read and kept, not used yet.
- The table of the pages' routes says what industry 2.2 says about who may see
  a page (tehas-app/tehas-interface#139). A page or file of one factory follows
  its repository, a new word in the table: anyone may read it while the
  repository is public, but for a ticket's data and events, which ask for a
  sign-in, and its readers alone while it is private. The releases follow it
  too and are no longer open to all. Every press of a person still needs a
  sign-in. The page of one annex view, `/v/<part>/<view>`, is in the table.
  This changes what the crates offer: `Audience::FollowsRepository` in
  tehas-interface-routes and `Handler::ViewPage` in tehas-interface-pages.
- Two refusals of a sign-in no longer name GitHub or leave the subject open, as
  in industry 2.2: "the sign-in's answer holds no code" and "the sign-in's
  answer of who signed in has no login".
- The program draws the page of a view that an annex's plugin opens as a page,
  `/v/<annex>/<view>`, as industry 2.2 does (tehas-app/tehas-interface#139).
  It asks for a sign-in and nobody may frame it. It may frame the files of
  that plugin and of the views its bar frames, no others. The bar no longer
  frames such a view: it links to its page, once for each factory the annex is
  on for. For that the internal API's list of annexes (endpoint 30) says which
  factories those are, in a field that must be there (`factories` of
  tehas-interface-model's `Annex`). An answer without it does not read, and then
  no view is shown.
- No file of an annex's view over 16 MiB is read or served, and a view list
  that leaves out many views, or others each time, is reported in a few lines
  at most every ten minutes, both as in industry 2.2.
- A site of tehas-interface-server can be told whose factory it is
  (`Site::of_factory`), so that it serves the table of a factory's own ticket
  site, whose paths name no factory. `build` of tehas-interface-routes refuses
  a route that follows its repository on anything but `GET`, and its error is
  now `BadCore`; such a route of a view is left out, with
  `Reason::FollowsNotGet`. The views crate's `PluginView` has a new field,
  `page`, and the crate has `LARGEST` and `serves_version`.

## [2.3.0-alpha.7] (2026-12-23)

Two parts leave the pages, as 2.3 drops them: the achievements panel and the
ticket's chat with the assistant. The ticket page has a box for its logbook
instead, which keeps its text until it is surely posted. The Interface's own
program follows what its industry says about its sites, its code host and its
factories. It needs an industry that sends the new fields of `hello`, and the
crates' interface changes; both stand below.

- The Interface's own program follows more of its industry
  (tehas-app/tehas-interface#106). It names the code host industry is built
  for, and links tickets there alone, in place of a fixed GitHub
  (tehas-app/tehas-interface#137). On each factory's own site it passes
  `/host/` on and answers nothing else, and an annex's view may be framed by
  the landing page and the factories' dashboards, no longer by the ticket
  sites (tehas-app/tehas-interface#140). The menu and the chat links name the
  factories that have a chat, the menu has Releases for a factory with
  milestones, whose page links them, and the token panel says how old its
  numbers are.
- Ticket links and framing go by the whole origin of the site they name, port
  and scheme with it; sign-in, its redirects and its cookies go by the
  landing site's. A `signed-out` in industry's own spelling,
  `urn:tehas:industry:signed-out`, ends the sessions of its login. An industry
  of another release stops the program with 78 and names both versions,
  whatever the rest of its `hello` looks like.
- What the crates offer changes with it.
  - tehas-interface-model: `Hello` gains `milestones` and `adapter`, of the
    new type `Adapter`; `Origin` gains `origin`; `OriginSite` gains `Factory`.
    `Hello::limits` and the type `Limits` are gone.
  - tehas-interface-inside: `Inside` has calls 9 to 17, two of them streams
    (`Events`, and `Start` for where the chat's begins). `Call` has two new
    public fields, `person` (a `PersonHandle`) and `window`, so a literal of
    it no longer compiles without them. `usage` answers a `UsageRead`, the
    document with its age. `Error::SignedOut` is no longer a unit variant: it
    and `Error::Problem` have the refusal's `body`. On calls 9 to 17 a 503
    with a JSON object as its body is an `Error::Problem`, not
    `Error::Quiet`. `is_signed_out` is the one rule for that refusal.
- The logbook's box keeps its text until the ticket page has its own answer
  that the comment is posted (tehas-app/tehas-interface#146). When a sign-in
  ends while a text is in the box, the page stands and says so, and the tab
  keeps the text, also when the page is loaded again, until it is posted or
  emptied or another person opens the ticket there. When the answer is lost,
  or is not the page's own, the page says that the comment may be on the
  ticket already. The box now sends `{"kind":"log","text":"...","key":"..."}`:
  one key for one text, so that the industry can post it once. A further press
  of the same text sends the same key, until the box is emptied, another text
  is posted, or two later ones are pressed. A reason typed for Hold stays while
  something is added to the logbook.
- After the update, load the open ticket pages again: in a tab that was open
  since before it, the box to write in no longer works.
- The achievements panel is gone from the landing page and from a factory's
  page, as 2.3 drops it (tehas-app/tehas-industry#3128). A factory's
  `usage.json` answers its `panel` alone, and the page's poll reads past an
  `achievements` key that an older industry still sends. This changes what the
  crates offer: tehas-interface-model has no `achievements` module,
  tehas-interface-pages has no `achievements_panel`, `pages::Landing` has no
  `achievements` field and `pages::factory` no such argument, and
  tehas-interface-inside does not ask endpoint 7, whose number stays unused.
  The token fields of the usage model stay as they are.
- The chat with the assistant is gone from the ticket page, with its attached
  files, as 2.3 drops it (tehas-app/tehas-industry#3129). The pane it was in is
  named Activity and keeps the presses, the ticket's history, the question's
  answers and the quick actions. The logbook has a box in its place: "Add to
  logbook" posts what is written there as a comment on the ticket, as the
  person. It sends a press of the kind `log` to the ticket's `act` route, with
  no `row`, which an older industry refuses. Kept rows of the old chat
  are not drawn. This changes what the crates offer:
  `tehas_interface_pages::ticket_parts` has no `ACCEPT`, `FILE_MAX`,
  `FILES_MAX`, `FILES_TOTAL`, `size` or `SHAPED_NO_LOG`, and has a `LOG_MAX`.

## [2.3.0-alpha.6] (2026-12-22)

The pages take the last changes industry 2.2 made to them: the adapter named
by its label, the shell that frames an annex's view and relays its calls,
and the Milestones page's reason for a refusal. The program starts, and the
internal API has its client.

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
- **The pages name the adapter by the label industry hands in**, as
  industry 2.2's own pages do: the body's `data-adapter` that the scripts
  read, the sign-in button, the queue's, the milestones' and the ticket
  page's words. Industry names it once with
  `pages::set_adapter(label, web_host)`, beside `set_version`, from its
  shipped entry; until it does, the pages say "the adapter". A ticket's
  links out are checked by `ticket_parts::item_url` on that web host, by
  the rule of the ports' item page reader, in place of `github_url` on
  github.com (`item_url_on` takes the host as an argument).
- **The shell frames an annex's view and relays its calls**, as industry's
  workshop does from v2.1.1 (Obeya's room, tehas-app/tehas-industry#2586
  and tehas-app/tehas-industry#2587). `PluginFrame` gains `annex` and
  `view`; the bar tells each framed `<tehas-plugin-view>` its annex
  (`data-annex`), its view, the theme (`VIEW_THEME`) and the locale
  (`VIEW_LOCALE`), and loads `shell-relay.wire.js`
  (`assets::SHELL_RELAY_WIRE_JS`), which sends a view's calls to the
  landing site's `/relay/<annex>/` route as the person. `pages::view_page`
  draws a view an annex opens as a page, one frame the size of the page,
  with the theme's new `plugin-page` rules. The program's bar fills the
  two new fields from the view it frames. The relay, `view.html` and the
  relay's Node test are new files that the recorded industry commit does
  not hold yet.
- **The Milestones page says a refusal's title as its reason**, as
  industry's does from v2.1.1 (tehas-app/tehas-industry#2952): a read that
  comes back as a refusal in the one problem shape carries its reason in
  `title`, and a person whose sign-in ended saw an empty page. The page now
  says the title, the older `error` text when there is none, and the
  status when it has neither. Its new Node test loads the page against a
  stand-in server.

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
