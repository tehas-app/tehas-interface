# Interface as its own program, beside Factory and Industry

Status: draft
Date: 2026-12-15. Issue #62.
Changed 2026-12-23 (#106), in 2.4 and 2.6: what `hello` and `usage` carry, the person on 11, the query of 15, and how `signed-out` and a 503 are read. Also the bodies of 25 to 29, in 2.4 and 3.2; the end of a session and the sign-in under way, in 3.1 and 3.2; and what `hello`'s origins are held to, in 2.6. The same day, in 2.4, 2.6, 3.1 and 3.2: the limits of 25 to 29, the address 25 answers, what the answer of 28 does, the end of a handle in industry, and the browser's cookies. And in 2.2, 2.4 and 2.6 (#151): how old the answers of 3 and 6 are, what failed since, and the line of seconds beside 3. In 2.1, 2.3, 2.4, 2.6 and 3.5 (#141): the relay of a framed view's calls, 33.
Changed 2026-12-23: 2.7 is new, the program's own limits. 2.4 has the people's proxy in `hello`. In 2.7, 3.2, 3.3 and 3.5: the places of a framed view's calls, and what an open page asks.
Changed 2026-12-24, in 1, 2.3, 2.5, 2.7 and 3.4: the calls of annexes and senders are refused at the people's address, and `/host/*` alone is passed on.
Changed 2026-12-24, in 2.4, 2.6, 2.7, 3.2, 3.3 and 3.5: whom the answers of all factories are for, and the word by which a page knows that they changed.
Changed 2026-12-24, in 2.1, 2.4, 2.6 and 3.2: the table has the calls there are and no other, 14 says where it stops, what a 403 and what `unsure` say, and that the status document has a number of its own.
Changed 2026-12-25, in 2.2 and 2.4: the colours of the models, beside 3. And in 2.3, 2.6 and 3.5: a press that names nobody, and the one answer of a press in doubt.
Changed 2026-12-26, in 2.4, 2.6 and 2.7: what a factory holds for a person, 34.

**Goal:** a design for the owner and tehas-pm7 to decide on. Interface
becomes a core package in the full sense: its own program and service on a
host. It owns everything people meet. tehas-industry keeps its state and
answers the program over an internal API. The work runs beside tehas v2.2.
Nothing here is built yet.

What was read:

- this repository at `v2.3.0-alpha.5` (26fb154);
- tehas-industry at 478a4422, the B6 commit, where industry draws its pages
  through `crates/workshop/src/ui.rs` (read only);
- the RipHub plan for v2.2.0: sections 1 to 8, section 11 for its dates and
  section 12 for the owner's answers; and its unit table (`units.tsv`), for
  the unit ids named below;
- the issues of this repository named below, with their comments.

Industry paths below are at 478a4422.

## 0. The owner's words, and what they change

- "interface should be just for the user facing functionality, everything in
  there is internal" (2026-12-15).
- Asked whether Interface is a core package: "it should be". Asked
  whether that can run beside v2.2: "can we do that in parallel with v2.2
  work?" (2026-12-15).
- v2.2 is only RipHub: GitHub out of Factory and Industry.
  Interface is 2.3. Its alphas are built on industry's `v22_riphub` and may
  be broken on their branch. It stays alpha at least until 2.2 is in its
  betas (`docs/plans/2026-12-13-implementation.md` lines 3 to 25).

What this changes in today's text:

- These places say Interface is a library, with "no server of its own"
  and "no new program, unit, port": README lines 8 to 10, AGENTS.md lines 13
  to 16 and 73 to 75, and `docs/plans/2026-12-13-interface.md` lines 30 to
  31. AGENTS.md is a gate file: the lead edits it once this is decided.
- The implementation plan's end state, section 8.1 (lines 543 to 562) and
  stage E6 (line 633), becomes the target of 2.3, not of 2.5 or 3.0.
- tehas-standard std5 A7, "the industry serves the pages", needs new words
  (the implementation plan, Q5, line 649).

## 1. The boundary

**The program owns** what people meet:

- the people's listener, the address `[workshop] listen` names, where Caddy
  sends `industry.`, `chat.`, `<factory>-host.` and `<annex>-view.`
  (`crates/service-containers/src/names.rs` lines 191 to 260);
- every page and its route: the core page table
  (`crates/pages/src/routes.rs` from line 128) on the landing, chat and host
  sites;
- every file the pages load (`crates/server`);
- the views: the view lists' poll and each annex's view site
  (`crates/views`);
- sign-in and the people's sessions: cookies and hand-off codes
  (`crates/auth`);
- the door from a person's browser to a plant (`crates/server`, R2).

**Industry keeps** everything else:

- state: the store, the board, the queue, tickets, milestones, activity,
  achievements, the factories' MCP, pi and the assistant;
- presence and the chat's control lock, which gate the operator's writes;
- settings and secrets: the program reads neither;
- every write to the code host, as the person or as the App;
- frame sessions for annexes, the annex API (R5) and Obeya's routes until R7;
- the gateway, and the factory dashboard's bridge `/host/*` until 3.0 (the
  implementation plan, line 638);
- its public routes (industry `docs/contract.md` lines 205 to 215): the
  senders' messages, `/annex/<name>/*` and `/host/*`. The program passes
  `/host/*` on unchanged and refuses the others (2.5).

This follows the owner's line: what people meet is the program's; every
operation, credential and public API stays industry's. The program has
nothing public of its own. `/auth/frame` and `/health` are industry's public
routes that the program answers (`docs/contract.md` lines 211 to 212). They
keep their paths and behaviour, and their surface rows stay in industry's
list, held by a test to the program's table (N10).

Rejected: pages only, as at B6 (not what the owner asked); the gateway's
public face in the program too (outside callers, the App's key, not user
facing).

## 2. The internal API

### 2.1 Transport, and who may call

Two Unix sockets in the workshop container, both served by
`industry-workshop`. Each checks the peer's uid on accept (`SO_PEERCRED`).
No port, no setting, no secret of a file: the paths are compiled in.

**systemd makes the sockets and passes them in** (socket activation): a
`.socket` unit for each, written by `workshop create`, which sets owner,
group and mode, and `Sockets=` on `industry-workshop.service`. The workshop
runs as `millwright` and could not bind in a folder of root's. With
activation the folder stays root's, so no process of `millwright` or
`interface` can remove or replace a socket. The uid check on accept stays,
and is what refuses `millwright` on `ui.sock`. Rejected: a folder of
`millwright`'s (pi runs as that user until I-PIUSER and could put its own
socket in the program's way).

| Socket | Callers | How each is known | What it serves |
| --- | --- | --- | --- |
| `ui.sock`, made by systemd in a folder of root's: owner `millwright`, group `interface`, mode 0660 | the program alone | the uid of the user `interface` | the endpoints below |
| `mill.sock`, industry's own, made by systemd the same way | the `industry-workshop queue` command, which the millwright's skill scripts call | the uid industry runs its agents as: `millwright` today; after RipHub's I-PIUSER, the agents' own user, at the path that unit gives (its `agent.sock`) | the queue, read and moved as the millwright; nothing else |

The rules:

- **The people's site never takes a request with no person as the
  millwright's.** Every queue move on it carries a person and a window
  (2.3). The millwright's moves have their own way, `mill.sock`, which is
  not the people's site, and the program never calls it.
- `ui.sock` refuses every uid but `interface`. Neither `millwright` nor
  pi's own user can call it, before or after I-PIUSER.
- `mill.sock` is industry's. Which uids it admits follows I-PIUSER; the
  program has no part in it.
- The `queue` command, the one reader of `INDUSTRY_WORKSHOP_LISTEN` in
  industry's tree (industry `crates/workshop/src/main.rs` lines 64, 89 and
  568; `skills/millwright/scripts/queue` and `approvals` call the command),
  moves to `mill.sock` in the same release, with no alias.

Rejected: loopback TCP (any local process connects, so it needs a token, a
new secret, and a port).

### 2.2 Shape

- HTTP/1.1 over the socket, as hyper serves it: the same statuses, problem
  shapes and event streams as on the web.
- Where industry publishes a document, the API answers it as it is:
  `industry status --json` (`"api": 2`), the gateway's `usage --json` and
  `live --json`. Beside the fields of `usage --json` stand two more, the
  last line of `live --json` and the colours of the models (2.4).
- Everything else is a type of `crates/model`, `Serialize` and
  `Deserialize`. Industry depends on Interface and fills them, as `ui.rs`
  does today: `status` (line 46), `line_rows` (65), `known` (97),
  `ticket_links` (115), `activity` (123), `achievements` (185 to 212),
  `usage_read` (213), `Kept::live` (247). No schema file: both sides compile
  the same crate at the same tag.
- Writes answer the JSON the page's script reads today, so the scripts do
  not change.
- The bodies of the public family (2.5) are streamed, not buffered. A press has
  its body whole before it goes to the socket: 64 KiB at the most, and 785,536
  bytes on 20, which can hold a text for the logbook. Industry keeps its own
  check. The ticket's chat with its files has left the pages.
- Streams are `text/event-stream`, passed event by event with the door's
  stream code (`crates/server/src/stream.rs`). A browser's `last-event-id`
  is passed on, so industry replays from it as today (`web.rs` line 6417).

### 2.3 What the program sends with a call

- **The person**: `x-industry-person: <handle>` (section 3).
- **The window**: `x-industry-viewer: <id>`, from the page's `x-viewer`
  header or, on the chat's event stream, its `?viewer=` (`web.rs` lines 6042
  and 6408). Industry checks it as today. It names a window, never a person.
- **The request id**: `x-request-id`, made when absent.

The program strips every `x-industry-*` header a browser sends before it
adds its own. On industry's public routes (2.5) it strips only
`x-industry-person`, `x-industry-viewer`, `x-industry-login`,
`x-industry-account`, `x-industry-factory`, `x-industry-press`, `x-industry-caller`
and `x-industry-caller-word`; the rest belong to the callers.

**The page's person** goes no further than the program. A press goes with the
session the browser has at that moment, which is another person's after a
change in another tab. So each press of a page names in `x-industry-login` whom
the page was drawn for (tehas-app/tehas-interface#149), and in
`x-industry-account` the number of their account, where the page has it. The
program compares them with the session's login, whatever the letters' case, and
its account, once, for every request that names them, before anything is done for
it:

- When they differ it answers 409, in the words of industry's own check. Nothing is
  asked of industry. A press is told that nothing was posted, and the page shows that;
  a read is told that the page was drawn for somebody else.
- Each such 409 has `x-industry-other-person: true`, and the pages go by it. The word
  is the program's alone: no answer of industry or of an annex that it passes on has it,
  and no other 409 is taken for this one.
- Another account of the same login is refused in the same way, with a sentence
  that names no login. Where the page has no number, or an empty one, the
  login alone decides. A page with a number is refused where the sign-in has none.
- A press without `x-industry-login` does nothing: 400, in one sentence that names
  neither the person nor what was pressed. A press is a request that does more than
  read, for a route of the pages that is for who is signed in, or a `POST` under
  `/relay/`. Sign out is none, as its plain form can name nobody. A read without the
  header goes on. The own login given twice is refused in the same way. An empty one,
  or two of which one is another's, get the 409. With no session the gate answers,
  or under `/relay/` the relay's own 401, whatever is named. A press whose id came
  before, or does not read, is told so first (2.6). The header is no
  sign-in and gives no right.
- This is the program's own rule. Industry's web server takes a press without the
  header, as its contract says.
- `/auth/` is left alone, and what is under `/annex/` is refused before (2.5).
  Under `/relay/` the 409 and the 400 carry `x-industry-relay: refused`, so a
  framed view hears that its press was refused and no more. The page around it
  shows the sentence of the 409, and nothing for the 400, which no page of
  Interface meets.
- Every read of a page names the same two, its live stream among them, so nothing of
  somebody else is drawn into it. At that 409 the page loads itself anew. A framed
  view's read does so too; the annex's own 409 is the view's. A page sees no header of a
  stream that is refused, so a 409 there has it ask the question of the last point below.
- A load that brings the same person again does not help. So the page tells the next
  one, in the tab's storage, what it had asked and whom it named. The next one takes
  that out as it begins. Where it names the same person and is refused again before
  that question was answered well, it shows one sentence, with nothing else of the
  page, and rests.
- A page asks the same each time it is shown or gets the focus, by a small file
  that needs no call of industry and no place. It asks too when the focus goes from it
  into the frame of a view. The focus alone has it ask once in five seconds at most, and
  a question that comes sooner is put off. So one that stood open while somebody else
  signed in is loaded anew once it is looked at, also after its stream has ended.
- It is passed on to nobody: not with a call, not on a public route, to no
  annex, and it is in no log.

**The view's factory.** A call of a framed view names in `x-industry-factory` the
factory its view was opened for, the element's `part`. The program checks it and
names it on 33 (3.5). Under every other path the header changes nothing, and it is
passed on to nobody.

### 2.4 The endpoints

Each is under `/v1` on `ui.sock`. "P" means the call carries a person, "W" a
window as well.

| # | Endpoint | Carries | For | New? |
| --- | --- | --- | --- | --- |
| 1 | `GET hello` | | the start: versions, listener, each site's host and whole origin (the factories' own sites too), the factories with a chat, those with milestones, the code host's label and web host; optional, as `proxy`: the people's proxy, `{"address","word"}`, the address it connects from and the word it sends, 1 or more hexadecimal digits; anything else there is read as no proxy, and the log says so (2.7) | new |
| 2 | `GET status` | P | landing, factory page, panels; with what is missing, as below | new |
| 3 | `GET usage` | P | landing, `usage.json`; how old it is and what failed since, as below; the last line of 4 in `live_line`; in `colours` the colour, 1 to 6, that industry keeps for each model of the two that has one | new |
| 4 | `GET live` (stream, `?factory=`) | P | `/live`, `factory/{f}/live` | new |
| 5 | `GET known` | P | every page's bar; ticket setups; in `factories` those the person may read, and in `repos` those whose repository is known (3.3) | new |
| 6 | `GET activity` | P | landing; how old it is and what failed since, as below | new |
| 7 | | | unused: no page asks for the achievements | |
| 8 | `GET line` | P | landing's line panel | new |
| 9 | `GET factories` | P | chat's `factories` | new |
| 10 | `GET f/{f}/milestones` | P | milestones page and JSON | new |
| 11 | `GET f/{f}/releases` | P | releases page and JSON | new |
| 12 | `GET f/{f}/ticket/{n}` | P | `ticket_json` | new |
| 13 | `GET f/{f}/ticket/{n}/events` (stream) | P | `ticket_events`; its data is `parts`, each as the event of its name, under the law of 20 | new |
| 14 | `GET f/{f}/lines?after=` | P | chat's `lines` | new |
| 15 | `GET f/{f}/events` (stream, `?after=` or `?tail=`) | P, W | chat's `events`, presence | new |
| 16 | `GET f/{f}/queue` | P | chat's `queue` | new |
| 17 | `GET f/{f}/waits` | P | chat's `waits` | new |
| 18 | `POST f/{f}/milestones` | P | a milestone press | new |
| 19 | | | unused: the ticket's chat has left the pages | |
| 20 | `POST f/{f}/ticket/{n}/act` | P | `ticket_act`; `parts` is HTML that industry draws, and a page shows it as it is: that every value in it is text is held by industry's tests `parts_escaped::no_value_of_the_view_is_markup_in_a_part`, with `parts_escaped::the_law_of_the_parts_knows_every_field_they_are_drawn_from` for a new field, and `ticket_page::what_people_wrote_on_a_ticket_is_text_in_its_parts` for the stream and the answer of a press | new |
| 21 | `POST f/{f}/say` `{"text","key"?}` | P, W | the operator's word; a text that comes again with its key is posted once | new |
| 22 | `POST f/{f}/waits` `{"issue","question"?}` | P, W | a wait pressed; a row that asks another question than the page showed is a 409 | new |
| 23 | `POST f/{f}/queue` | P, W | a move by a person | new |
| 24 | `POST f/{f}/control` | P, W | control taken | new |
| 25 | `POST people/link` `{"site","state"}` | | sign-in: the provider's address, `{"url"}`, https and on the web host of `hello` | new |
| 26 | `POST people/exchange` `{"site","code"}` | | sign-in: the person, for a code, `{"login","handle","ends_at","account"?}` and no other field; `ends_at` is when the sign-in ends at the provider, in seconds since 1970, or `null`; `account` is the person's account there (3.2) | new |
| 27 | `GET people/reads/{f}` | P, or nobody | whether this person, or anybody, may read the repository, `{"reads":"yes"\|"no"\|"none"\|"unsure"}` and no other field; or, where asking again does not help, a refusal: 403 `forbidden`, 503 `unavailable` or 503 `no-way-to-tell` (3.3) | new |
| 28 | `DELETE people` | P | sign-out, 204, also for a handle industry no longer has | new |
| 29 | `POST people/frame` `{"origin","challenge"}` | P | `/auth/frame`: a one-use code for an annex's page, `{"code"}`; the challenge is a SHA-256 in base64url with no padding, 43 characters | new |
| 30 | `GET annexes` | P, or nobody | names, origins, served, pins, the factories each is on for; which those are, and that the field is always written, `Annex::factories` in the model says; only the landing page may frame the files of its view; and what its own view list puts in the menu, `Annex::menu`, and the page it has for people, `Annex::page`, both of which an older industry leaves out | new |
| 31 | | | unused: what signs for the door gets a number when it is built | |
| 32 | `GET public/host/...` | | the bridge of a factory's dashboard, `/host/*` on the factory's own site, and no other of industry's public routes (2.5) | public |
| 33 | `GET, POST, PUT, PATCH, DELETE relay/{annex}/{path}` (a stream with `Accept: text/event-stream`) | P | one call of a framed annex view (3.5) | new |
| 34 | `GET f/{f}/held` | P | what the factory holds for a person, on its page; as below | new |

An unused number is not given again.

14 has 500 lines at the most, the first of those that come after the one it names.
It does not say whether there are more: ask again after the last one, until none
come. A line numbered as the one it names, or lower, or with no whole number, makes
it a wrong answer: the program hands none of it on.

A line of 14 and 15 may have a `state`. `not-answered` is a message of a program
that a restart of the workshop left without an answer
(tehas-app/tehas-industry#3367): the page says so below its words. A line without
one, or with one that the page does not know, is drawn as a line of its kind.

34 is for a person who may read the factory's repository and is one of its allowed
labellers. Anybody else is refused, in the same words whatever the factory holds. The
answer is `{"held":[{"issue","why","text","clear","cut"?}],"age","more"?}`: the rows in
the factory's order, 200 at the most, `more` the number left out where there are more,
and `age` the seconds since the factory's poll they are of. `clear` is a sentence that
says what a person does about it, and no command, though it may name one. `cut` is
`true` where it is not whole. A list that was not read, or a factory without a chat, is
`{"held":null,"said"}`, with a sentence for the person. The page asks after it has
loaded and every 30 seconds, and draws the texts as text, with one blank for a run of them.
It offers nothing to copy or to run, and sends `clear` nowhere. For
a refusal, a doubt, an industry without the call and an empty list it has no section
and no word.

2, 3, 4, 5, 6, 8, 9 and 30 are of all factories. Industry gives of them what the
person of the call may read, and the program draws what it is given: it leaves
nothing out by itself, and it adds no name that it knows from `hello`.

- What belongs to a factory the person may not read is left out: its row in a
  list, its card, its line. In 3 and 4 the numbers of such a factory stay, so that
  the totals are true, and have `factory` `""`, `person` `"-"` and `issue` `null`.
  `running` of a pool in 2 is of the whole pool. Where a number is short of
  something the page says that, and not how much or of how many factories.
- The endpoints of 5 and the disk of 2 are of the host, and are given to a person
  whom at least one factory takes work from. For anybody else they are missing,
  and the page has neither the panel nor a word on it. `hold` of 2 says to
  everybody that the disk guard holds.
- A call for nobody has what anybody may read. 30 for nobody names every annex,
  its origins and its pin, each on for no factory: the view sites are served by it.
- Each 200 has the header `x-industry-seen`: `whole` or `waiting`, a space, and 16
  lowercase hexadecimal digits. The digits change when what the answer may hold
  changed, and say no more: they are made of what this person may read. `waiting`
  says that industry is still finding out about some factory. An answer without
  the header, or with one that is not of this form, is no answer (`seen` in the
  model).
- On 4 for all factories the event `seen`, with `{"seen":"whole ..."}` as its data,
  says the same: first when the stream opens, and then at each change. On 4 for
  one factory, which is answered to its readers alone, there is neither the header
  nor the event.

While somebody is signed in, these calls alone name nobody: 1, 25, 26, the public
32, and 30 for a view's own site. Every other names the person.
`crates/program/tests/it/whose.rs` walks all addresses and holds it.

On 3 and 6, what industry reads on its own clock and keeps (#151). Both say it
in one way, in the headers and the refusal, so the bodies stay what they were
and either side works with an older other one. The words and the types are in
`crates/model/src/reading.rs`, the header's name is `READ_FAILED` of
`crates/inside`.

| Industry has | It answers | The page says |
| --- | --- | --- |
| a good read, and the last try went well | 200, `Age` | the numbers and their age |
| a good read, and the last try failed | 200, `Age`, `x-industry-read-failed` | the same, and that the last try failed: the memory at once, the token use once its numbers are more than two minutes old |
| no good read, and it did not ask yet | 503 `not-read-yet` | not read yet |
| no good read, and the last try failed | 503 `not-read-yet`, `x-industry-read-failed` | the token use is not available; the memory did not read, and why |

- `Age` is the seconds since the last good read, and the one place that says
  it. Without it, or with one that is no age, the token use is drawn with no
  age, and a failed last try is said at once.
- `x-industry-read-failed` is there only while the last try is a failed one. It
  is a JSON object, `{"kind":"no-answer","at":1793534437}`: the kind is
  `no-answer`, `unreadable`, `locked` or `other`, and `at` is when, in seconds
  since 1970. An unknown kind is `other`, and a value that does not read is a
  failure of which no more is known. The text of the error is never sent: it
  can name a path or hold a line of the records. The page says the kind in the
  words of `activity_panel::why`. No page shows `at` yet, as industry's shows
  none.
- "Not read yet" and "asked, no answer" are one refusal, told apart by that
  header, and not two: the header then means the same beside a 200 and a 503,
  and there is one place for the kind and the time.
- `live_line`, in the body of 3, is the last line of `live --json` that industry
  still draws: it leaves out one that is too old. With it a page has its graph
  and its count in flight when it is first drawn and each time the panel is
  swapped, and not from the next second of 4 on.

What a call behind a page ends in when it gives no answer reaches the page or
the log as a sentence of the program's own, by its kind, with the status at the
most. The error's text can hold a value of the answer or the socket's path. A
program that cannot start logs why, that text included.

4 sends each line of `live --json` as the data of one event, as it comes. The
program draws from it and from 3, which it reads again every 15 seconds.

The list `CALLS` of `crates/inside` has the number, the method and the path of
each call the client can make. Tests hold it against the client's functions.

On 18 and 20 to 24, a person's presses:

- A 200 is `application/json`, or it is no answer. The body and the answer go on
  as they were written, so a field more in either needs no change of the client.
  24 has no body.
- The body of 20 is the act as the page wrote it. An answer and a reply have
  `question`, the number of the question that the page showed, where the view
  named one. When another one waits now, or none, it is a 409 and nothing was
  sent. A text for the logbook has a `key`, as a message on 21 has.
- The body of 21 is `{"text","key"?}`. The page makes the key once for each text,
  200 bytes at the most, and a longer one is not sent. Industry answers a second
  press with it as it answered the first and posts nothing more.
- Each goes out once, on a connection of its own, and the client never tries it
  again. The program waits 150 seconds for the whole answer, and reads 64 MiB of
  it at the most.
- A 4xx, or a 503 that is a problem with a title, means that nothing was done.
  Whatever may have begun is a 502 or a 504, and its title says what to do.
- What came of a press that has no good answer is one of these. Of the last alone
  it cannot be said that nothing was done.

| The client says | When |
| --- | --- |
| not sent | the call names no person, or no window on 21 to 24, or holds what no call can carry; or the body or the key is too long |
| not reached | `ui.sock` took no connection |
| refused | a 4xx, with its words and on 423 the `holder`; or a 503 that is a problem with a title |
| signed out | 401 `signed-out` (2.6) |
| not known | the connection ended; the answer broke off, does not read or is too long; 150 seconds passed; or any other 5xx, with its words |

On 25 to 29:

- The program waits 10 seconds for an answer, 5 on 25 and 28, and 45 on 26. It sends
  at most 8 KiB and reads at most 16 KiB.
- A 200 is `application/json` on 25, 26, 27 and 29, or it is no answer.
- The address of 25 begins with `https://` and the web host of `hello`, with no
  user part and no port, goes on with `/` or `?`, and is printable ASCII with no
  space. It has the state as the program sent it, and sends the browser back to
  `<site>/auth/callback` with the code and that state, `<site>` being the whole
  origin the program named.

On 33:

- It carries the path and the query as the view wrote them, the write's own
  method, and its JSON with `Content-Type: application/json` where it has any.
  `x-industry-factory` is the factory the view was opened for, and
  `x-industry-framed` the version it is framed from, each only where there is
  one. `Accept` is `application/json` or, for a stream, `text/event-stream`. A
  body has 16 MiB at the most, which industry takes. What industry does with it
  all is in 3.5.
- The annex's answer is a 200 with `x-industry-annex-status`, the annex's own
  status from 200 to 599, with the annex's `Content-Type` and body, 1 MiB at the
  most. A stream is a 200 with `x-industry-annex-status: 200` and
  `text/event-stream`, each piece as the annex sends it.
- Industry's own word is in `x-industry-relay`: `refused` with a 4xx, `reload`
  with 409, `failed` with 502, and `down` with 503 when the annex was not asked,
  502 when it gave no answer, and 504 when its time was over. 503 promises that
  the annex got nothing of the call, so a connection it refuses is 503. Once
  anything was sent it is 502 or 504. The program goes by the word and the status
  and says each in its own sentence; it does not read the body, a problem as any
  other.
- 401 `signed-out` (2.6) is the third kind, with neither header. Industry answers
  it only before it asks the annex. After that a write may have been done, and it
  must not be told as refused. An annex's own
  401 has `x-industry-annex-status`, so it signs nobody out.
- An answer with both headers, with one of them twice or with none of the three
  shapes is no answer.

**30 endpoints**, by 33 numbers. 4 answer what is public already: 2, 3, 4 and the
bridge at 32. 26 are new: 12 reads (2 of them streams, 13 and 15), 6 writes, 5 for
people, 2 for annexes and their views, and 1 to start. Obeya's 28 routes are not
here: they stay industry's and go to the annex API (R5).

### 2.5 Industry's public routes on the people's sites

The program owns the listener, and this address is for people. Of industry's
public routes it passes one on: `GET` under `/host/` of a factory's own site, the
bridge of the factory's dashboard, to endpoint 32, byte for byte, with `Host`,
path, query and headers. It strips only its own headers (2.3) and sends no body.
The call is for nobody: no session is looked for, whatever cookie comes. `/host/*`
leaves at 3.0. The route is public and keeps its address, so this is no address
kept for its own sake (the implementation plan, section 8.1).

An annex and a sender are programs, and each asks with a key of its own. The proxy
in front sends their calls to industry itself, so none comes here, and the program
never has such a key. One that comes all the same is refused: whatever is under
`/annex/`, and `/api/<factory>/messages` with what is under it, on the landing,
chat and host sites, by any method, in any case of letters and with empty parts
anywhere. The answer is a 404 of the type `not-for-programs`. It comes before the
body is read and before a session is looked for, asks industry nothing, and is the
same whatever name, factory or key was sent. An annex is told that the proxy in
front has to send its calls to industry. A sender is told that this address takes
no messages from programs, and that who runs this industry can say which one does:
the sentence names no host and no port. So whoever has set up a program by hand
finds out what is wrong, and a stranger learns nothing of this installation. A 404 of the plain kind would
hide a wrong setting, and for nobody it would be the sign-in.

A framed view's calls are a person's: they go by `/relay/`, with the session (3.5).

An answer goes back as industry wrote it, but for `proxy-status`: with that
header industry's proxy marks an answer of its own, so the program sends it on
no answer, neither before a body nor after it.

An annex's view site passes none of them on, and a factory's own site only
`/host/*`: any other path has the site's own 404.

`/health` is not passed: the program answers `ok` itself, and only while
`hello` answers.

Rejected: the program passing these calls on (their keys would go through the
program that strangers can reach, and their streams would take the places of the
people).

### 2.6 Errors and versions

- Errors are RFC 9457 problems, the one shape industry uses (#2093).
  - 401 with a type whose last part, after `/` or `:`, is `signed-out`: the
    provider no longer takes the person's credential. The program ends the
    sessions of that person on every site, up to the sign-in it asked about, and
    industry drops the handle. 27 and 29 answer this for a handle
    industry does not know, too. On 28 it does the same. For a handle industry
    does not know 28 answers 204. The answer speaks of the handle the call was
    made with. The program counts the sign-ins in the order in which their
    answers of 26 reached it, with no clock, and ends those of that person up to
    and with the one of that handle, and none that came after it. Which are theirs
    the account says that 26 named, and the login only where one of the two sign-ins
    has no account. So a sign-in from before the login changed ends too, and
    whoever had that login before them stays signed in. Two sign-ins
    of one person that cross can so be numbered the other way round; the bound
    of 3.2 holds for both. The answer counts only while a session with that
    handle still lives. Where that one has ended meanwhile, by a sign-out, by
    its time or by a new sign-in in its place, industry may know the handle no
    more: the answer then ends nothing, and the page that asked is answered as
    for nobody. 28 is asked after the end, so its answer always counts. A page's
    call that names nobody, and one of 32, counts as one with the handle of
    whoever sent the request. Not so 30: any refusal of it means that there are no views. Of two handles of one person
    the later one lives until a call with it, or with a still later one, is
    answered so. A session handed to another site is of the sign-in it came
    from, and so is a hand-off. Heard within five minutes before the end that
    26 named for that sign-in, or after it, the answer says only that the
    credential has run out: then that sign-in ends alone, on every site, and
    the person's others stay.
  - 403, 404, 409, 423 (the control lock) and 429 pass to the page.
  - A 404 of the type `no-such-call`, or a 405, says that there is no such call. On
    9 to 17 it is a wrong answer and says nothing of the ticket or the chat: the
    page has the line that industry is not answering. On 34 it is the same answer, of
    which the page says nothing.
  - A 403 is industry's last word: on 10 to 17 this person may not read the
    repository, on 34 that or they are no allowed labeller of the factory, and on 18
    and 20 to 24 they may not press this. Or the code host
    refuses the person the question itself, on 10 to 17, on 27 and on 4 for one
    factory. That is not always of the person alone: it says that the code host
    does not let this sign-in ask now. A refusal of the factory's app is a doubt, and so is a
    spent limit where it can be told. GitHub may send a limit as a 403 too. It publishes how to
    tell it: `x-ratelimit-remaining` is `0` for the first limit, and for a second one
    there is "an error message that indicates that you exceeded a secondary rate
    limit", where `retry-after` may be missing
    (https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api).
    It does not publish the message itself. The adapter goes by these headers and by
    the words "rate limit" and "abuse detection"; a limit that comes with none of them
    reads as a refusal of the person. A 403 ends no sign-in. Where industry does not reach the
    code host for the factory, these reads answer 503 of the type `unavailable`. Both have
    the sentence of industry's own page. Where it could not be found out otherwise, the
    answer is a 503 of the type `unsure`, on 10 to 17 and 34 and on 4 for one
    factory; or, where asking again does not help since the code host has no such
    account or the repository's name cannot be asked for, of the type
    `no-way-to-tell`, on all of these and on 27. It is a doubt and no refusal of the person: it
    passes to the page, which asks again by itself. On 4 it is the line that industry is not
    answering.
  - A press, 18 and 20 to 24, has one answer in every doubt, whatever is the reason
    and whatever name it is on: the 503 `unsure`. It passes to the page, and the press
    was not done. A text for the logbook that may have been posted before is told that
    instead. The program reads no type of a press's 503: each one with a title is
    told alike.
  - The program waits ten seconds for the whole answer of a read (1 to 17, 30
    and 34), and as long for a stream (4, 13 and 15) to begin; 2.4 names the limits
    of 18 to 29, and 3.5 those of 33. What has not come by then is no answer. A stream that has begun
    has no time limit of its own; those of 32 are in 2.7. How many reads go out at once,
    and how long an answer may be, is in 2.7.
  - 503, or no socket: the page is drawn plain, with a line that industry is
    not answering. Sign-in is never blocked by it (UI layer rule 4).
  - On 3 and 6 a 503 of the type `not-read-yet` is an answer: industry is there
    and has no good read yet (2.4). Any other 503 on them is the quiet above.
  - On 9 to 17 and 34 a 503 with a JSON object as its body is a refusal, and so is any
    other 5xx that is a problem with a title. Both pass to the page as the ones
    above do.
  - On 25 and 26 a 503 with a title is a refusal like a 4xx (3.2).
  - On 32 an answer of any status goes on whole, a 5xx with its words too. Only
    where there is no answer does the line that industry is not answering stand.
- A person's press goes one way on every site (`crates/program`, `web/press.rs`;
  the list in 2.4 says what the client knows of it):
  - It is taken when the page's person is the one signed in (2.3), the session
    lives, the `Origin` is this site's own and the body is JSON. 21 to 24 name
    their window too. It has a place (2.7). The body has its time (2.7) and its size. Then the session is
    looked at once more, and one call goes out.
  - One press is one call, also when the browser sends the request again by
    itself, as it may when the connection ends before the answer. The page gives
    each press an id in `x-industry-press`: the mark of the program's run, which
    is on the root of every page (`data-run`), and 32 random hex digits. A request with an id
    that came before makes no call. It waits for the answer of the first and is
    told the same.
  - The id is held to the sign-in, the address with its site, and the body it came
    with. With another address or body it is a 400. From another sign-in it is the 504 of a
    press that is not known, and so it is when a check refuses the request that
    brings it again. An id of the wrong shape is a 400.
  - The program keeps an id for five minutes after its answer, 64 of a person and
    4,096 in all, and 32 MiB of answers. When there is no place, the one answered
    longest ago goes. An id whose answer is not kept any more is a 504.
  - Ids are not kept over a restart. A press with the mark of another run makes
    no call and is a 504: it is not known, load the page again, sign in and look.
  - The page waits 160 seconds for the answer to a press, the sending of its body
    included. Then it says that it is not known.
  - A press without an id, as from a page with no mark, is taken as one that is new.
  - The program asks industry nothing before it, so no read holds a press up.
    Whether the person may do it is industry's to say, and so is whether there is
    such a factory. The program itself says a 404 only of what can be no factory's
    name, by its letters (`is_name` of `crates/model`), and a 400 of what is no
    ticket's number. A name that `hello` does not have goes to industry like any
    other, after the same checks. While industry cannot tell what the person may do,
    it has one answer for every name, from v2.3.0-beta.1 on: the 503 `unsure`. It
    carries nothing out then.
    Once it can, a name that is none is its 404. So a press tells a person no name
    that a page does not tell them.
  - Who is not signed in gets a 401 on every address of a press.
  - A call that went out runs to its end also when the browser has gone, so a
    `signed-out` is heard.
  - The page is told what is known. Industry's refusal, or its 5xx with a title,
    goes on as written. Its words are kept back when they are too long, or have a
    control character or the person's handle in them. Not reached is a 503, and
    not sent a 400, that says that nothing was done. All else is a 504 that says that it is not known,
    and to look before pressing again. So for a page's script a 4xx, or a 503 with
    a title, means that nothing was done, and everything else but a 200 that it
    is not known.
- Both sides come from one industry tarball and one pinned Interface tag
  (4.3), so they never differ on a host. `hello` names industry's version,
  the Interface tag and the API version. That version is the number of the calls of
  2.4 alone: the status document of 2 has an `api` of its own, and the two move
  apart. The program stops with 78 on a mismatch, which only a broken install gives. The API is internal and
  changes in any release, with both sides.
- The program does not start on origins in `hello` that do not agree: the
  chat's, each host site's and each factory's own is what the landing site's
  gives by the rule for names, scheme and port included, and an http origin is
  under a suffix of one label. These are what the sign-in goes by.
- Industry keeps all its own checks: the operator, the control lock, the
  sender's key, the reader's right. The program's audience checks come first
  and do not replace them.

### 2.7 The program's own limits

A person is counted by the number of their account, or by their login where it is
not known, in every share that this table gives one person. So a new login gives nobody a second one.

| What | Limit | At the limit |
| --- | --- | --- |
| Reads under way at once (1 to 17, 30 and 34) | 128; 16 for one person; 64 for all who are not signed in | the next one waits for a place, 8 seconds at most in the share of a person and 2 among all, and then counts as not answered |
| Connections of ended reads kept for the next | 32, for 30 seconds | closed; the program looks every 30 seconds, so within a minute |
| The answer of a read | 64 MiB | it counts as an answer that does not read |
| One event of a stream (its id, its name and its data together), and one line of it | 8 MiB | the events before it are handed on, and the stream ends as an answer that does not read, since the same event would come again |
| `hello` | 8 MiB | the program does not start |
| People's connections served at once | 1536, or fewer where the program may open few files | the next one waits until one ends, in the queue of the listener handed over |
| The whole head of a connection's first request | 10 seconds | the connection is closed |
| A connection between two requests | 150 seconds, the next head included | the connection is closed |
| An answer that waits to be read | 64 KiB have to be taken in every 120 seconds | the connection is closed |
| Pages drawn at once for visitors who are not signed in | 64; one address up to 32, and 8 when more are taken | the next one waits in a line of 256, one address 64 of them and those of no known address 192, for 2 seconds at most, and then meets a page and `Retry-After: 2`: 429 when it is the address's share, else 503 |
| Pages drawn at once for the signed in | 128; 8 for one person | the same, in a line of 512, one person 64 of them |
| Files of the views' sites on their way at once, and with them the visitors who wait for a page | 864; 160 for one address; 648 for all those of no known address | a file over the share of its address waits for one of the same address to leave, 30 seconds at most, in a line of 432, one address 272 of them. Then, or where the line has no room, a word in plain text, with the same statuses and `Retry-After: 2` |
| An answer after which its connection goes on | 32 KiB, to somebody signed in | a larger one is the last on its connection, and so are a stream and each answer to a request with no live session |
| Live streams open at once | 192 for the signed in, 24 for one person, and the last 48 for people who have none; 64 others for all visitors, 12 for one address once 32 are taken, or 48 where no address is known | 429 when it is one's share, else 503; the page says so and asks again by itself. A view hears `down`, 429, and may ask again |
| Answers with the lines of a chat (14) on their way at once | 8; 2 for one person | 429 when it is one's share, else 503; `Retry-After: 2` |
| Reads of framed views (33) under way at once | 256; 32 for one person | the view hears `down`, 429, and may ask again |
| Writes of framed views (33) under way at once | 64; 4 for one person. Of those with a body over 64 KiB, or of no named length: 16; 2 for one person | the view hears `refused`, 429; nothing was done, and the page says so |
| Presses on the program's own pages (18 and 20 to 24) under way at once | 256; 4 for one person | 429 before the body is read; nothing was done, and the page says so |
| Sign-ins that begin (25), at once | 32; one address up to 16, and 4 when more are taken | a page and `Retry-After: 5`: 429 when it is the address's share, else 503 |
| Sign-ins that come back (26), at once | 64; one address up to 32, and 8 when more are taken | the same. The state and its cookie stay good, so a reload finishes the sign-in |
| Passed-on calls (32) under way at once | 64; one address up to 32, and 16 when more are taken | 429 when it is the address's share, else 503; `Retry-After: 2` |
| The time the body of a press has to arrive | ten seconds in all, and 30 for a press on a ticket, which may hold a long text for its logbook; the same as at industry | 400, `Connection: close`, in industry's words; nothing was done |
| The time the body of a framed view's call has to arrive | 30 seconds of rest between two pieces, and ten minutes in all | 400, `Connection: close`; nothing was done |
| The head of the answer of a passed-on call | 45 seconds | 504 |
| An answer of a passed-on call that says nothing | 60 seconds | it breaks off |
| A passed-on call whose connection breaks before the answer | | 502 |
| A stop | 8 seconds for the requests under way | what is still open is closed |
| Sign-outs told to industry (28), at once | 4, and 1024 wait | the one that waits longest is not sent |
| One line of the log on a sign-in, or on 25 to 29 | once a minute | the same one is counted, and the number written at the end of the minute |
| Sign-ins of one person | 16, with one session on each site | the one used longest ago ends |
| A request's `Host` | one, a name with a port in digits or none | 400, before a site is looked for; `/health` answers all the same |
| The code host's label | 40 characters | a page shows it cut, with `…` |

- **What waits, and how long.** A read waits 2 seconds at most for its place among
  all and then has its own 10, so 12 at the longest. A person whose share is under way
  waits for a read of their own to end before that, up to 8 seconds more, and holds
  nothing of the 128 meanwhile. Eight landing pages of one person are 48 reads, so three
  rounds, and industry may hold each for 2 seconds. Visitors wait for their share
  within the 2 seconds: a longer wait there would only pile up their pages. A stream
  has its place until it begins. The one question for all the views' sites (30) is of no
  share. These take no place and never wait for one: 25 to 29 and 32. So a press
  or a passed-on call never waits for a read. They have places of their own.
- **Why 128.** The landing page makes six reads at once, so 21 such pages go
  out in the first round. Measured in four runs, with a stand-in at the other
  end of `ui.sock` that takes 50 ms for an answer: 400 landing pages asked for
  at the same moment all came whole, the last after 1.2 to 1.6 seconds, and the
  program had at most 386 to 542 files open.
- **A passed-on call has a connection of its own**, closed after its answer.
  The client keeps idle connections for each `Host` apart, so kept ones would
  be of little use to the next call.
- **A passed-on call has its place** until its answer has ended or its browser
  has gone. A factory's dashboard asks when its page opens and then once a minute
  while it is seen, one call at a time, and a link to a ticket is one more. So the
  32 of one address are 32 people behind it who ask at the same moment.
- **A long line** costs the same for each of its bytes, in however many pieces
  it comes. One run took 18 ms for 4 MiB in pieces of 8 KiB. A line that is too
  long ends its stream. The page hears `failed` with `last` as the last event and
  does not ask again, since it would end so each time: the landing page and a
  factory's go on with the numbers they read every half minute.
- **People's connections.** One takes at most one call of its own beside the
  reads, and all such calls have places, 992 together, also those of a press whose
  browser has gone. So the program looks up how many files it may open, takes 417 off for
  everything else, and serves half of the rest as connections, 1536 at most and
  16 at least. It says in its log when that is fewer than 1536. With 1536 it opens
  3489 files at the most.
- **What visitors hold.** All that visitors who are not signed in can hold at once is
  1152 connections: 64 pages, 864 files of views and visitors who wait, 64 live
  streams, 64 passed-on calls and 96 sign-ins. So
  384 are left for the signed in, whatever visitors do through the proxy: it opens a
  connection here only for a request whose head is whole, and a visitor's request with
  no place is answered at once, its body unread. Who reaches this address past the
  proxy can hold a connection for ten seconds with half a head. With fewer
  connections every number of places is as much smaller. The two tables of the
  sign-ins keep an eighth of the connections each, up to their 32 and 64, since
  everybody must be able to sign in: it takes many addresses to fill either, more
  the larger the program is. What they have more than their part is
  taken from the files of views. So visitors hold three quarters at the most at every
  size. The lines of chats and the large writes bound memory, and keep an eighth too.
  A test names every table of places and what visitors hold
  of it, so a new one is counted too.
- **Live streams.** Visitors and the signed in take no place from each other. A
  visitor's stream ends after 15 minutes, a quarter more or less by chance, and the
  page asks again two seconds later, so the 64 go round. Its last event is `again`:
  the page says nothing of it, and learns that the server is well. A person's stream
  has no such end.
- **An office behind one address.** A browser has six requests to a view's site under
  way, and does not ask again for a script it was refused. So 160 files on their way and
  272 that wait are 72 people. One that waits holds its connection, so it counts within
  the 864. It costs nobody a place: where all 864 are taken or waited for, whoever may
  have a place gets it, and the last one who came of the address with the most in the line leaves
  it. In the same way an address with fewer in the line comes in for one with more, so
  that a few who ask for much share the line with an office and do not keep it out.
  An IPv6 /48 counts there as one. It still takes six addresses to fill all the
  places, as without a line. Measured with a slow line in front: files of 100 KB hardly
  wait, since the system's buffers take them whole, and with six of 400 KB at once for
  each of 70 people the longest wait was 6 seconds at 100 Mbit/s and 25 at 25. Only a
  `GET` without a body waits, since of any other the program does not see that its
  client has gone. A client that sends a second request behind the first and goes is not
  seen to go either, and keeps its place in the line for the 30 seconds. That costs the
  line of its own address alone, and no browser does it. With fewer connections than
  1536 the line is as much shorter: with 303, 61 wait and 38 of one address. At a stop
  who waits has the same eight seconds as every request. More than 72
  people at one moment, or a proxy that asks for all files of a page at once, still
  meet the limit.
- **An answer that nobody reads.** The time begins when a write has to wait,
  and nothing is counted once all is written. So a stream that has nothing to
  say stays open. The system keeps 64 KiB for each connection, and not its own
  larger number, since it says that there is room only when much of it is free.
  Measured over loopback, up to 0.4 MB are read before a write goes on. So who
  reads 3.5 KB a second on a connection of their own is never closed. Behind a
  proxy that shows only when its own buffers have room again, after up to 1.7 MB,
  so there it takes up to 14 KB a second. That is for an answer larger than those
  buffers, of 3 to 5.6 MB when measured with a plain one: a smaller answer the
  proxy takes whole. An answer of 16 MiB may take eight and a half hours at the
  slowest.
- **Who a visitor is.** The limits on sign-ins, pages and passed-on calls give
  each visitor a share, by address. The program is behind the people's proxy, and
  so are other programs of the proxy's host, which connect from the same address.
  So `hello` names the proxy by its address and by a word that industry makes and
  gives to the proxy alone. The proxy writes the address a request came from into
  `x-industry-caller` and the word into `x-industry-caller-word`, over whatever a
  visitor sent. The program believes the first only on a connection from the
  proxy's address and with that word, once, compared in constant time. Else the
  address of the connection itself counts, and so it does where the proxy names no
  one address. The proxy's own address in the header names nobody: another program
  of its host passed the visitor on. The program reads no other header for this.
  Both are taken off every request before anything reads it, also `/health`, and
  whether they are believed or not. No call to industry has them, and a passed-on
  call has no `X-Forwarded-For` either. The word is in no log, no error and no
  answer. A request from the proxy's address without the word is said in the log,
  with no word on what was wrong with it, and so is one from another address than the
  proxy's. One from the program's own machine is said only where it has the header for the
  word: then `hello` may name the wrong address for the proxy. The address is for the counting alone: no
  right and no line of the log takes it. An IPv6 address counts as its /64, and with it the /48 above, which
  has two shares; an IPv4 address, also behind the translator's `64:ff9b::/96`, and a device of a tailnet count by
  themselves. Where no address is known, all
  such visitors are told apart by nothing: together they may have three
  quarters of the places. The log says once, at the start, that `hello` names
  no proxy, or names one that is no address with a word.
- **By which name a site is asked for.** The proxy serves whole names of its own list
  alone, also under a suffix that `hello` does not name. So a request that came through
  the proxy is for the site whose name begins with the same first label, where
  there is one such site and no other. From there on its `Host` is that site's own
  name, for the pages, the sign-in, the checks of the origin and a passed-on call. Only a
  sign-in does not begin there: a browser keeps the cookie it begins with for the name in
  its address bar, and the code host sends it back to the own name. So a `GET` of
  `/auth/signin` by another name is answered 303, `no-store`, with the same path and query
  on the site's own origin, before a cookie is set, a place taken or industry asked. The
  query then ends with `industry-sent-on=1`. A proxy in front of the people's one may
  write another name into every request, also while the browser stands on the own one:
  a request that brings the mark is not sent on again, and the sign-in begins where it
  is. The mark is taken off before anything reads the request, and gives nothing. The
  same goes for a page of the chat's or of a host's site whose visitor the gate would
  hand off to the landing site: they go to the same page by the site's own name first.
  Data, a press and any other method are answered where they are. The
  word gives no right: whoever asks for a site by its own name has the same
  answer. A request that did not come through the proxy is answered by the sites' own
  names alone. Where its first label is a site's, the log names what it asked for, 16
  such names in an hour, each cut at 100 characters and in quotes.
- **Places.** Where a share is spoken of, the first part of the places goes to
  anybody, the next to whoever has less than a share, and the last quarter to
  whoever has none. A place is free again when its work ends, when the browser
  goes, and when the work breaks.
- **A page's place** is taken before anything is asked for the page. A person's
  is kept until the answer has left, a visitor's until it begins, so that one who
  reads slowly keeps no page from the next. So who finds none meets the same answer whether the
  factory is public, private or none at all. A place that comes free goes to the
  first in the line who may have it. A visitor's page has one read under way at a
  time, so visitors have 64 of the 128 reads at the most, and never hold up the
  signed in. A page for a person has nine at the most. A
  file of a view's site has places of its own, since that site knows nobody, and
  keeps one until it has left. A browser asks for all the files of a view at once
  and not again for a script it was refused, and then the view stays broken. So
  there is room for thirty people who open a view of 28 scripts at one moment. All
  who ask within a second of a question to industry about the views take its one
  answer, unless it is there already, and all who
  are sent the same file at one time are sent it from one copy in memory. So one
  more file costs its connection and little else. What needs no answer
  of industry's to be drawn has no place.
- **The lines of a chat** may be 64 MiB in one answer, so eight are 512 MiB at the most.
  No page asks for them by itself: a chat has its lines from its stream.
- **A press's place** is taken before its body is read, and nobody waits for one. It
  is kept until industry has answered, also when the browser has gone, since the
  press goes on without it. A press counts with an id and without, and so does one
  that a browser sends again. The body of an act on a ticket may have 785,536 bytes,
  so 256 of them are 192 MiB at the most, and it is let go once industry has
  answered.
- **A slow body.** A slow line has ten minutes for a framed view's call, so 16 MiB
  come at 28 KB a second. A press has ten seconds, and one on a ticket 30: the
  longest text of a logbook comes in 29 at 50 kbit a second. It is never a 408, after which a browser may send the
  same press again by itself. It keeps its place meanwhile. For the signed in those
  places are shares of a person: six people with two large writes each hold 12 of
  the 16, and each other person one of the last four.
- **A framed view's call** has its place before industry is asked anything for it
  and before its body is read, and nobody waits for one. It keeps it until its
  answer has left. A body may be 16 MiB, and takes twice that for a moment while
  its parts are put together, so the large ones have a number of their own: 512
  MiB at the most.
- **What the open pages ask.** All open streams that have the same question for
  industry ask it together and once: 27 for each person and factory, and 30 for
  each person. The questions for different persons and factories are spread over one
  second, so that they do not all go out at once.
- **When an answer has left.** Its last byte is with the system then, or the
  connection is gone. The proxy may still wait for its visitor with the rest. So
  a connection ends after an answer of more than 32 KiB, and after each answer to
  a request with no live session, `/health` and the passed-on calls among them.
  Measured over loopback, a connection for each answer costs 0.12 ms.
- **A sign-in's place.** One that comes back has its place only after its state
  and cookie were found good, and keeps it until industry has answered or the 45
  seconds are over, also when the browser goes. One that begins loses its place
  with the browser.
- **At the start** the program refuses a `hello` that names one host for two
  sites, a host with an empty part, or a web host that is no name. A long name
  is no reason not to start, and an empty web host is none.

## 3. Sessions and sign-in

### 3.1 Sessions

They live in the program's memory, as in industry today: the session cookie is
a random id, with nothing signed in it (`crates/auth/src/lib.rs`; industry
`crates/workshop-auth/src/auth.rs` lines 4 to 6). A restart signs everyone out,
as today.

A session ends after 12 hours without a request on any of the sites, 24 hours
after the sign-in (`SESSION_MAX`), and when the sign-in ends at the provider
(`ends_at` of 26), whichever comes first. A request on one site counts for
every session of the same sign-in, so they run out together. One handed to
another site counts from the same sign-in. The gate asks this on every request,
and every open live stream at its regular check, every five seconds.

A sign-in under way is held by the browser, for ten minutes: the state and a
short-lived cookie carry the site, the browser's nonce, the path to go back to
and the time, under a mark made with a key that the program makes in memory at
each start. The program keeps only which states were used. The first way back
with a state, good or bad, drops that state's cookie. A browser has one such
cookie on a site, for all its tabs, and the last answer to reach it says which
sign-in the cookie is of. A way back of another one is refused and leaves the
cookie, so the one it is of still gets in. After a restart a sign-in under way
fails with a sentence and a link to begin again.

A sign-in that succeeds ends the session whose cookie the browser brought with
it, and what was handed from that session to other sites, as a sign-out does. It
does so once the new session stands, so a sign-in that fails ends nothing. The
browser keeps the session's cookie for 24 hours, as long as a session can live.
So does a site that takes a hand-off: where the cookie the browser brought there
names a session of another sign-in, that sign-in ends on every site, once the new
session stands. One of the same sign-in ends no other session, and a hand-off that
is refused ends nothing.

A sign-in has one session on each site: one handed over again takes the place of
the one there. A person has 16 sign-ins at once, and one more ends the one that
was used longest ago, on every site.
A page or data that is still being made when its session ends is not handed over:
the program looks at the session again once the answer is there, and gives what
nobody signed in gets. A write is told in its own way, as it may have been done.

On https the names of both cookies have the `__Host-` prefix, on every site. A
cookie that is not ASCII is left out, and the others count. Two session cookies
with one name and different values sign nobody in; a sign-out then ends the
session of each.

### 3.2 The person handle

- At sign-in industry makes the person (endpoint 26). It answers the login,
  a new random handle for each sign-in, also of a login that has one already,
  64 lower-case hex digits, as every id of its random source, and when the
  sign-in ends at the provider, or `null`. It may name the person's account at the
  provider too, by the text that stays when the login changes. The program refuses
  an answer with any other field, one that is not `application/json`, and a login
  that is none: letters, digits and single hyphens inside, 39 at most. An end that
  has passed is a failed sign-in.
- `account` is the account's id at the provider as a text, or it is not there: 1 to 19
  letters, digits and hyphens, such as a number, or a UUID. Any other text, an empty
  one, `null` or a JSON number is a failed sign-in. Both of these are good:

      {"login":"person-1","handle":"<64 hex digits>","ends_at":1800000000,"account":"4711"}
      {"login":"person-1","handle":"<64 hex digits>","ends_at":null}

  The program keeps it with the session, for the end of a person's sign-ins (2.6)
  and for their shares (2.7). It sends it nowhere.
- The program sends each of 25 to 29 once. An answer that was lost is a failed
  sign-in. A refusal is a 4xx, or a 503 with a title. Its title is a sentence
  for the person: the program shows it in the page and writes only the status
  to its log. A title over 200 characters, with a control character, or with
  the state, the code, the challenge, the handle or the origin of 29 in it is
  not shown; a sentence of the program's own stands there. Any other 5xx is
  industry not answering.
- The program keeps the handle in the session and sends it on every call
  for the person (2.3).
- Industry keeps the person's provider token under the handle, as
  `People::hold` does today. The token never reaches the program.
- Sign-out (28) and `signed-out` (2.6) drop the handle.
- The program sends 28 for a handle once its last session has ended, however it
  ended: a sign-out, one of the ends of 3.1, or `signed-out`. It looks for
  sessions past their time every minute. It sends 28 too for a handle that got
  no session, because the program refused the person or the browser had gone.
  Nobody waits for the answer. Four go out at once and up to 1024 wait; past
  that the oldest is left out, and the log says how many. Only `signed-out`
  changes anything here: it ends the person's sessions up to the sign-in of that
  handle (2.6), and no later one, or none but its own when it had run out. A 28
  that is lost is not sent again, and a program that stops sends none.
- So a later sign-in can live on a credential that the provider no longer
  takes. It does so for 24 hours after the sign-in at the most (`SESSION_MAX`),
  or until the end that 26 named, when that is earlier. The program holds both
  by its own clock and asks nobody for them, so they hold too when industry is
  never asked or never answers. The hours are those of the computer's clock:
  one that is set back makes them longer by as much. An open live stream ends
  at its next check, five seconds later at the most. Before that such a sign-in
  ends when a call with its handle, or with one of a later sign-in of that
  person that had not run out, is answered `signed-out`, or after 12 hours
  without a request.
- The calls with a handle, besides 28, are 2 to 6 and 8 to 24 for a person, 27, 29,
  30 and 33.
  The program makes 27 for a factory's page, its numbers and its live
  stream, there at each check, so every five seconds, and as often for the streams
  of a view and of the landing page; and for each call of a view (3.5). It makes 5
  and 30 for the bar of every page, the landing page, the room and the page of an
  annex's view too (3.3), and 29 for `/auth/frame` (3.4). To 27 industry may answer
  for five minutes from what it kept: so about five minutes for whoever uses one of
  these. A page whose bar is answered so meets the sign-in. The landing page's live
  stream asks for the first factory with a chat, and ends when the answer is
  `signed-out`. 32 carries no handle.
- So industry ends by itself a handle that nobody gives back: that of a 26 whose
  answer was lost, of a 28 that was lost, and of a program that stopped. No
  session of the program's lives longer than 24 hours after its 26.

**What a program gone wrong could do:** act only for people signed in now,
through calls industry checks as theirs. It holds no token and no key. The
door's keys stay in industry, which signs each door request for the
handle's own login (one local call per request, one per stream; it has no
number yet). Under that, `ui.sock` admits only the program's uid.

Rejected: a signed header (a shared key, so a new secret); the program
naming the login, trusted on the uid alone (it could name any login).

### 3.3 The exchange

The program implements `Exchange` and `Readers` (`crates/auth/src/seams.rs`)
over endpoints 25 to 29. Industry does the exchange behind
them: today with the App's client secret; in 2.2 through the gateway's
exchange (RipHub units I-P15a and I-P15b; DS1; the owner's key placement
"A", RipHub plan section 12). The program holds no App credential. Industry
keeps the login check and the words of a failed sign-in (the comment on #60).

`reads` is asked every 5 s for each open stream (the comments on #45), so
industry keeps each answer up to five minutes per person and factory. The
program keeps none. Nobody is an admin yet (`Readers::admin`).

**A factory's pages follow its repository**, by industry's read gate
(tehas-app/tehas-industry#2943). The program asks 27 for each `GET` that the
route table says follows a repository, for the person or for nobody, before it
reads anything for the page. For a person it may ask twice, and 5 beside it, as
said below:

| 27 | Nobody signed in | A signed-in person |
| --- | --- | --- |
| `yes` | the page | the page |
| `no` | the sign-in, as on any other page | 403, `not-a-reader`, in the same words for a factory without a repository |
| `none`: no factory has this name | not said to a call for nobody | the page itself answers: 404; the 502 below while 5 is `waiting` or does not answer |
| `unsure`, or no answer | the sign-in | 502, `bad-gateway`: that it could not be checked, or while 5 is `waiting` that it is still being checked |
| a 403 `forbidden`: the code host refuses the person the question; or a 503 `unavailable`: industry does not reach it for this factory | not said to a call for nobody | the same status and sentence, where the sentence is fit to show |
| a 503 `no-way-to-tell`: the code host has no such account, or the repository's name cannot be asked for | not said to a call for nobody | 502, `bad-gateway`: that it could not be checked, and who can say why |
| `signed-out` | | the person's sessions up to this sign-in end, or its own alone (2.6), then the sign-in |

- A ticket's data and its events want a signed-in person of a public
  repository too, and so does all of a factory's chat: its page, its lines, its
  events, its queue and its waits. Every press does.
- A repository that is open to anybody is open to this person too, as it is to
  nobody signed in, with no name that a stranger does not see; a 403 comes there on
  what asks for a person alone.
- So a `yes` of 27 may be of what anybody reads, and a chat is not that: it asks for
  the person's own right. For who is signed in, the program makes a read of the chat
  (17) before it opens the page of a factory's chat, or the way to it on the landing
  site. A 403 is the page's, `signed-out` leads to the sign-in, `unsure` is the 502 that
  says that it is still being checked, and `no-way-to-tell` the 502 of the table above.
  Any other failure of that read shuts no page: the page makes it again and says so
  itself.
- No answer of a page that follows the repository tells who is not signed in a
  private factory from an unknown name, by its status, its words or its headers.
  A host name may tell it.
- For nobody signed in, 27 answers `yes` for a public repository and `no` for
  everything else: a private one, a name industry knows no repository of, and a
  repository it could not find out about. For a signed-in person it answers
  `none` where industry has no factory of this name, and `unsure` where it has
  not read its list of factories yet or could not find out: then the page is the
  502 and an open stream ends. A factory whose repository industry does not know
  answers the people on its own list, `yes`, and everybody else `no`.
  A word the program does not know is `unsure`, and so is a refusal that is none of
  the three above. An older industry says `unsure` for them too, and an older program
  takes them for no answer: either opens nothing.
- Where 27 has not said `yes` within 0.3 seconds, and on a factory's own pages not
  `no` either, the program asks 5 what the person may read. From then on a `yes` of
  27 opens the page as soon as it comes, and so does a 5 that names the factory. But a
  5 that was asked before 27 said `no` or `none` opens nothing after it: its name counts
  as not there, so the answer is the one that a name that is none has. A 5 asked later
  opens it again. A refusal of 27 counts here as a `no`, and ends no wait. Else 5
  decides:

  | 5 | A factory's pages, data and chat | A view's page, and a framed view's calls (33) |
  | --- | --- | --- |
  | has every word, and does not name it | what 27 says, as above; asked once more where 5 had to be asked again | 404 |
  | is `waiting`, and took a second or more | 5 is asked again. After 8.5 seconds the 502 that says that it is still being checked | the same; a framed view hears `down` |
  | is `waiting`, and took less | that 502 at once: industry waits for no word any more and still lacks some | the same |
  | fails | 5 is asked again, a second after the last time. After 8.5 seconds the 502 that says that it could not be checked. Where 27 had no answer either, at once | the same |
  | does not answer | after 8.5 seconds that 502 | the same |
  | was `waiting`, and then does not answer | after 8.5 seconds the 502 that says that it is still being checked | the same |
  | was `waiting`, and then fails | asked again as one that fails, and that it could not be checked | the same |
  | says `signed-out` | the sign-in | the same |

- What this does not do. Industry waits eight seconds for a word, so a `yes` that
  takes nine is not seen; the next try has it. A sign-out in the wait is met when the
  wait is over, after 8.5 seconds at the most. The page of a view reads its bar after
  the wait, so it can take 10.5 seconds, and longer where 5 does not answer at all.
  Where the person's share of the reads is under way, the reads of that bar wait for a
  place first, up to 10 seconds more (2.7). A read of 5 in the wait itself may
  find no place too: it counts as one that fails, within the same 8.5 seconds.
- A browser that asks for a page has the 502 of what is still being checked as a page,
  which loads itself again: after 3, 6, 12 and 24 seconds, each longer by chance by up
  to a half. It does so only while it is looked at. After the fourth time, or when the
  person stops a load, it stands still and says so. A browser that does not tell of a
  stopped load has one for stopped that takes longer than 30 seconds. How often it has is one number in the
  tab's storage, which the next page takes out as it begins, so a load by the person
  starts anew. But where its own load brought neither this page nor one that opens, the
  number stays for two minutes, and this page counts on from it. Where the tab keeps
  nothing, or is full, it tries once. Each load is a read like any other, with the
  person's share of the places. The page is the same for every name. What could not be
  checked, and an answer to a script or into a frame, stay the problem that they are.
  A browser that does not say that it asks for a frame, as over plain http to another
  host, gets the page there and does not show it.
- An open stream of a factory ends at its next check when the answer is no
  longer `yes`. The checks are five seconds apart, and a call that is not
  answered in ten seconds counts as `unsure`. So the stream ends 15 seconds at the
  most after industry stops saying `yes`, or 20 when a slow `yes` was under way.
  A stream that begins has the `yes` of the gate first, then three reads, each with
  its wait for a place (2.7), and then its first check. Industry itself may say
  `yes` for up to five minutes from what it kept. The session is looked at
  beside these questions and waits for none of them.
- The landing page, `/usage.json` and `/live` follow no repository. Whoever is
  signed in has them, with what industry gives that person (2.4).
- The bar names the factories of 5 for the person, and no other. Of the annexes it
  has those that 30 names for one of these factories, their links to a view's page
  and the views of their own lists included: one that is on for no factory of the
  person has nothing in the menu. The page of a view answers for a factory the person may not read as for
  one that does not exist.
- The menu has the views an annex names in its own list too, among the
  program's own items by number, but none before the first of those, Industry:
  one numbered lower comes right after it, and so does a plugin's view. A list is a stranger's text: one with more than
  64 KiB of words, or with a character that hides, puts nothing in the menu, and
  a view that leads off the site is left out. So is one whose address names a
  factory that the person may not read or that nobody knows, or cannot be read.
  An address names one in its path where a route of the landing site does, in the
  `factory` of its query, and in the fragment on the chat; escapes are decoded.
  One under `/auth` cannot be read. `{factory}` in an address is the first factory
  the bar names to the person.
- Each entry of an annex, of its list or of its plugin, has the annex's name
  under its title, at every width. One called as an item of the core's (Industry, Chat, Sign in, Sign
  out, Releases) or as a factory is left out, compared without case, spaces and
  characters that are not seen (white space, those that hide, and the property
  Default_Ignorable_Code_Point of Unicode 15.0). A letter that only looks the
  same passes, and the name under it says whose it is. An annex may use its
  own name also where a factory has the same. A list puts eight entries in the
  menu at the most, the first by their numbers; which annexes run, and so how
  many lists there are, the operator chooses. A run of white space in a title is
  one space, and a title longer than 24
  characters is cut with a `…`. An annex's title stands for the Releases of a
  factory only where the annex is on for that factory. A plugin's view in the
  bar has a place of 160 by 40 pixels, also while it loads and where it does
  not. One entry at the most is marked as the page one is on, the program's own
  first.
- The pages of one factory have a row below the bar: the overview, the
  milestones and the releases where the factory has them, its chat where it has one,
  and its dashboard. On each of them the bar marks the program's own entry for the
  factory, and no other. For a factory with no chat the menu has no such entry. An
  entry of an annex for one of the two stands in the row and not in the menu, where
  the annex is on for the factory.
- The releases have two addresses. `/factory/<factory>/releases` is the one that the
  factory's dashboard frames: it has no bar and names nobody. With `?menu` behind it,
  as the row links it, it is a page with the bar, and nobody may frame it. The address
  says which, since a browser says what it asks for on https and localhost alone.
- A factory's row on the landing page links Obeya's room, `/v/obeya/room?factory=`,
  where that page opens for the person and the factory, and else nothing of
  Obeya's: a `page` that 30 has for it is not linked. Another annex's `page` is
  linked as 30 gives it.
- A view that its manifest does not open as a page is framed in the bar of the
  landing site alone. The bars of the chat's and the host sites link to its page,
  `/v/<annex>/<view>` on the landing site, which takes no factory for it. A view's
  page opens with no factory in its address for whom the landing page shows the
  view, by its frame or by a link. For anybody else there is nothing by that name,
  and while industry is still finding out, that is the answer. Where two plugins
  of an annex name such a view alike, the address opens neither and no bar links
  it.
- While industry is still finding out what the person may read, or has given no
  answer to 5, each page with a bar says: "Industry is still finding out which
  factories you may read. What is missing comes by itself." No page says meanwhile
  that there is nothing. Once it is known, who may read none is told "No factory
  here that you may read.", and in the chat "There is no chat here that you may
  read."
- A page has the value of `x-industry-seen` that it was drawn by, where all of its
  answers have the same one. Its script takes the page anew when the stream or the
  numbers come with another, and after 5 seconds, six times, and then every 30
  while the page says that something may be missing. It puts in place what differs.
  Only a framed view that is new in the bar comes with the next page, since the
  page's policy names the frames it may load. The chat's page asks for its list of
  factories again in the same way; it is a 202 while one may be missing.
  The chat says so too, above its box, where the page has no such line, until the
  whole list is known.
- The tab that the chat's address names opens when it comes late, unless the person
  has touched the message box, by its focus or by words: from then on the page opens
  no tab by itself. The one that came is marked, and theirs to press. What is
  written in the box stays with the factory whose chat was open, by whatever way
  another is opened. While no chat is open the box takes no words and nothing
  counts as a touch.
- What is written in the chat's box and not sent is kept in the browser tab's own
  storage, up to 4000 characters for each factory, with the key of a press whose
  answer did not come, so that the same words are posted once. A ticket's page keeps
  the text of the logbook's box in the same way. Both go by the number of the
  person's account, which the bar of every page has as `data-account` where the
  sign-in named one: a page for another account takes what is kept away, one for
  nobody or with no number leaves it and keeps nothing. Where nothing is kept, the
  page says to copy the message.
- An answer to a person who is signed in, page or data, says `private, no-store`
  and has no entity tag, so a browser asks for it again also when it goes back or
  restores a tab. A page that the browser holds shows nothing when it comes again,
  and is loaded anew; what was written on it is in none of its boxes. Every box says
  `autocomplete="off"`, so the browser fills in none.
- Once the sign-in has ended the chat says "Sign in again to go on.", a link to the
  chat's address. It asks no more after a 401 or a 403. A list of factories that is
  refused with a 401 while the chat's stream is open is said in the same words. When the
  stream opens again after that, which it does for the page's own person alone
  (2.3), the page asks for the list again.
- A page looks no more, and says so, once its answer shows that the sign-in has
  ended: a 401, the way to the sign-in or its page, or another person's page.
- When the value changes on the landing page's stream, the numbers it had go, and
  it draws the next second from numbers that were read after that.
- The page of a view asks about its own factory first and by itself. It is the 404 only where the answer is known: no,
  or no such factory or view, or industry has every word and does not name the factory.
  When it could not be found out the answer says so, whatever view is named, and can be
  asked for again. It asks 27, for whatever name the address has, known or not, and 5
  where that is no yes. So a factory the person may not read and a name that
  is none have the same answer after the same calls.

### 3.4 Frame sessions stay industry's

- `GET /auth/frame?origin=<origin>&challenge=<challenge>` is answered by the
  program, which has the person's session, on the landing site alone. It holds
  the shape of the two: one whole http or https origin as a browser writes it,
  with no path, and a challenge of 43 characters (2.4), each once in the query.
  Anything else is 400, signed in or not.
- The program keeps no list of annexes and makes no check of its own on whose
  origin it is. It asks industry for the one-use code (endpoint 29), with the
  handle, the origin and the challenge. Industry finds the annex whose door is
  open by the whole origin. It answers a code, or a refusal whose sentence the
  program shows. The sentence goes by the annex's name, or by none where the
  origin is no annex's.
- With a code the program answers a page whose one script posts it to exactly the
  origin that was asked with. No other page may frame it, and no cache keeps it.
  A code whose person's session has ended while industry made it is not handed
  over.
- Whoever is not signed in gets the sign-in, whose way back leads here with the
  same two values. So a stranger's origin gets the sign-in first and the refusal
  after it, and no code in either; industry's own server refuses it before it
  looks at a session. `signed-out` ends the sessions that 2.6 says and leads
  to the sign-in too.
- The annex trades the code at `POST /annex/<name>/take` with its key. Every
  later call carries `x-industry-session`. None of it comes to the program
  (2.5). Industry keeps the frame codes and sessions, resolves
  them as `obeya_route` does (`web.rs` line 2957), and ends them with the
  person's handle.
- So the frame trade sits where R5 puts it: in the annex API's `people`, on
  industry (the implementation plan, section 10.4). #47, #48 and #49 do not
  change. `crates/auth` keeps no frame code and no frame session.
- Today the frame codes and sessions live in the `workshop-auth` crate
  (`Auth::frame_code`, `frame_person`, `frame_end`, industry
  `crates/workshop-auth/src/auth.rs` lines 613 to 695), which N10 deletes.
  So N9 first moves them into industry's own code, beside `obeya_route`,
  where R5's `people` takes them later. Rejected: sparing the crate until R7
  (a second sign-in left in industry for a release or more).

### 3.5 The relay of a framed view

A view that an annex serves makes no call of its own. The page around its frame
makes it at `/relay/<annex>/<path>` on the landing site, with the person's
cookie and `x-industry-relay: call`. The program checks it and asks industry
(33), which holds the annex's key and the person's session there. The checks, in
their order, with the word and the status of each refusal:

| What | Answer |
| --- | --- |
| a path that is not a plain one | `refused` 400 |
| a press that names another person (2.3) | `refused` 409 |
| a press that names nobody (2.3) | `refused` 400 |
| a method that is not `GET` or `POST` | 404, as on any path nobody knows |
| a call that is not the page's own: without the header, from another site, or a page load | `refused` 403 |
| a header of the relay named twice | `refused` 400 |
| nobody signed in | `refused` 401 |
| too many calls or streams of that person, or of everybody, are under way (2.7) | a write `refused` 429, a read or a stream `down` 429 |
| an annex that is not served or not pinned; or a factory the view's own page (`/v/<annex>/<view>?factory=`) would not open for | `refused` 404, one answer for all |
| no answer to 30; or 27 is no `yes` while 5 is `waiting` or does not answer (3.3), where the annex is served; or 27 says `yes` and 30 is `waiting` and does not name the factory | `down` 503: a doubt is no refusal, and the view may ask again |
| the write's method (`x-industry-method`), the path, or the framed version | `refused` 400 |
| a body over 16 MiB, one that does not arrive in time (2.7), or no JSON | `refused` 413, 400 |
| with a body, 27 and 30 once more before the call goes on | `refused` 404 or `down` 503, as above |
| no live session when the call is to go on | `refused` 401 |

- What the annex answers goes on with its status, its body and one of three
  content types, `application/json`, `application/problem+json` and
  `text/plain`. No other header of it does. Every answer has `Cache-Control:
  no-store`, `X-Content-Type-Options: nosniff` and a `Content-Security-Policy`
  that lets nothing load or run.
- 33 has 45 seconds for the whole answer, or for the head of a stream. The annex
  has 30 of them for its part alone, and industry's own checks come before it. A
  call goes out once.
- The page waits 70 seconds for a call with no body: 20 for 27 and 30, which has 10
  and waits up to 10 for its places, the 45 of 33, and 5 more. For one with a body it
  waits 690: the ten minutes of the body more, and 20 to ask again. A body that is
  too large it does not send.
- Of a write with no place nothing was done. It is `refused`, as every write that
  surely did not go out, but for `down` with 503. The page says so and says nothing
  of a doubt. A read or a stream with no place is `down`, since one may be free in a
  moment, and a view takes `refused` for the last word.
- A body is checked to be JSON and goes on byte for byte. The check builds nothing
  of it, so it takes no more memory than the body has.
- A write whose answer did not come is `down`, and one whose answer is too large
  or cannot be passed on is `failed`, each with a sentence that it is not known
  whether it was done. One that surely never went out is not told so: it is
  `refused`, or `down` with 503. The view hears the word, and the page around it
  shows the sentence. No later write takes that one away. It goes when the page is
  loaded again.
- A call that has gone to industry is not called back. A write is told as the
  annex answers it. A read is handed over to a live session alone, else it is
  `refused` 401.
- A stream passes piece by piece, and ends when the person signs out. The page does
  not open one again that has ended: the view must ask again itself, and is answered
  as the table says.
- A stream that ends after it began tells no reason. The view hears `lost`, and
  unless the view opens it again within five seconds the page says that the view
  gets no more updates and may be out of date. These words go when the view
  opens it after all. They stand beside those on a write, and neither takes the
  other away.
- The page tells one stream from another by its path with the query, as the view
  wrote it. So a view that opens a lost stream again keeps the same query. One that
  asks with another, such as the number of the last event, is told as out of date
  though it is live. It can ask for what it missed in a read of its own.
- The page cannot tell a stream that the annex ended on purpose from a lost one, and
  says the same of both. So an annex leaves a stream open when there is nothing more
  to say, and the view stops it.
- An event of more than 1 MiB is too large for a view. The view hears `failed`, its
  stream ends, and the page says that it gets no more updates, as for a lost one.
- The log has the kind of a failure alone: no annex, no person and no path.

**What industry does with 33.** This half comes with 33. Its own words, with the
status of each:

| What | Answer |
| --- | --- |
| no handle | `refused` 401 |
| a handle that is unknown or has ended, before the annex is asked | 401 `signed-out`, with no word |
| a header of the call twice; another method; a path, a query or a version of the wrong shape; a body that is no JSON or does not arrive | `refused` 400 |
| a body over 16 MiB | `refused` 413 |
| an annex that is unknown, not served or not pinned, or whose door is shut; a factory it is not on for, or a plain no to whether the person may read it | `refused` 404, one sentence for all |
| whether the person may read that factory cannot be found out just now, where the annex is on for it | `down` 503: a doubt is no refusal, and the annex is not asked |
| a read with no live handle when the answer is handed over | `refused` 401 |
| a framed version it does not serve now, or the annex's own `reload` | `reload` 409 |
| the annex was not reached, so it got nothing | `down` 503 |
| the connection was lost after sending | `down` 502 |
| the annex's 30 seconds are over | `down` 504 |
| an answer over 1 MiB, of a type that does not go on, or with a status under 200 or over 599 | `failed` 502 |

- It finds the person by the handle, and asks for the handle once more before the
  annex is asked. A handle that is not live is `signed-out`.
- It puts the path, with its query, behind the annex's API root, `/api/`, and
  nowhere else on the annex's site. It checks the path, the method, the body and
  their sizes itself.
- It checks `x-industry-framed` against the versions it serves the annex's views
  under now. One it does not serve is `reload`, and the annex is not asked. For
  one it does, the annex is told the release that is pinned, in that header, and
  never the version the page named.
- An annex that answers `x-industry-relay: reload` does not serve that release.
  Industry answers its own `reload`. No other header of an annex's under
  `x-industry-` counts or goes on.

**The factory a call names.** `x-industry-factory` is what the page says, and it
gives no right. The program reads it so:

| The header | What it means |
| --- | --- |
| not there | the view was opened for no factory, as one in the bar is. Nobody's right to a factory is asked, and industry is told of none. The call goes on for the person who is signed in, and gets what the annex gives that person |
| there once | the factory by its own name, as it is written. The annex must be on for it, and the person must be allowed to read it |
| empty, in other letters, with a slash or anything else that is no factory's name | a factory nobody knows: `refused` 404, as for one the person may not read |
| there twice, the same name or not | `refused` 400 |

**The factory the annex is told.** This comes with 33. Industry checks the
factory that 33 names: the annex is on for it and the person may read it. It then
hands it to the annex in `x-industry-factory`, the one name on the whole way.

- Industry alone sets it, on a call that has the annex's key. One that any caller
  brings is dropped. It is not there when the view was opened for no factory. An
  annex goes by the header only on a call that has its key.
- It narrows a call and gives no right. An annex that has it answers for that
  factory alone. A path, a query or a body that is about another one is refused.
- When it is missing, the view was opened for no factory. It does not mean every
  factory. An annex that asks industry for the person's own standing goes on by
  that. An annex that knows its caller by a key alone, with no person, refuses
  whatever is about a factory.
- When it names a factory that the annex's settings do not hold, the annex answers
  as for one that the call is not about, so the answer does not say which it is.

## 4. The host

### 4.1 Where it runs

In the workshop container, as its own unit and user. The container already
holds the people's listener and the annex view copies. Caddy goes on sending
the same names to the same address.

Rejected: a container of its own (a new container, address and Caddy
targets, and the socket would cross containers); the host (Caddy changes,
far from the state).

- **Program:** `industry-interface`, pushed into the container with the
  workshop's programs (`PROGRAMS`, `workshop.rs` line 152).
- **User:** `interface`, a system user with no shell; not `millwright`.
- **Unit:** `industry-interface.service` in `deploy/workshop/`, `After=` and
  `PartOf=` the workshop, written by `workshop create`. `Restart=always` with
  `RestartSec=5` and `StartLimitIntervalSec=0`, after 78 too: at the start limit
  systemd closes the socket of a unit that people ask on, and a restart after a
  pause keeps it open.
- **Listener:** systemd listens at `[workshop] listen`, by a socket unit of its own,
  and hands the program that socket under the name `people`. The program opens
  none by itself. Handed none, or anything else, it ends with 78 before it asks
  for `hello`. It holds the one socket for as long as it runs, and accepts on it
  once `hello` has answered: until then a connection waits. Where `hello` names
  another address than the socket's, it serves neither, says both, and asks again
  after its pause. `industry-workshop` takes its two sockets from systemd as well
  (2.1). The port is the same, so Caddy and `names.rs` do not change.
- **Files it reads:** none of the settings and no secret. The one secret it has beside
  the people's handles is the word of the people's proxy, which comes in `hello` (2.7). The annex view
  copies are root's, in a folder of mode 0755, with the copies and their sets
  read only (`workshop.rs` lines 64 to 75). Any user reads them, as
  `Vouched` asks (`crates/views/src/seams.rs` lines 32 to 55).
- **Logs:** stderr to the journal: `incus exec workshop -- journalctl -u
  industry-interface`.
- **Health:** systemd restarts it; `/health` as in 2.5; `workshop create`
  checks that the unit is active.

No new setting, and no secret that a person sets: the E6 condition (the implementation plan,
line 633). It adds a unit and a user, which industry makes itself
(decision 1).

### 4.2 Upgrades

`industry upgrade` installs the programs, then runs `workshop create`
(industry `crates/industry-host/src/upgrade.rs` lines 945 to 1024).
`create` always restarts the workshop (`workshop.rs` lines 875 to 879).

- **From 2.1 or 2.2.** The release carries `industry-interface`, a `host`
  line in `crates/industry/src/release-programs`. `create` pushes it, writes
  its unit, restarts the workshop on its sockets, then starts the program on
  the port. There are a few seconds with no pages. People sign in again, as
  after any restart today.
- **Until industry answers.** Industry answers on `ui.sock` at the end of its own
  start. In the first minute after its start the program tries again 1.5 seconds
  after a try ended, and later 30 seconds after. In that minute the log has one
  line for each new reason, and later one for each failed try. The line that names
  industry's version comes once the listener is there. A broken pair of versions ends
  the program with 78 at once (2.6), and a stop during the pause ends it at once.
- **A failed workshop step** reports and asks for `create` again, as today.
- **Back to an older tag.** The older `create` knows neither the program's unit
  nor its socket's, and the older workshop cannot take the port while systemd
  holds it. So both units must go first. 2.3's `create` removes units it does not
  want, and 2.3 removes these two itself when `ui-program` is off. Below 2.3, the
  release text says how to remove them (decision 7).
- **The hops:** B8's `cargo xtask hop 2.1`, and one from 2.2, start the
  program on the old state (N11).

### 4.3 Releases

Inside industry's signed tarball:

- Interface holds the program's code, its unit template and its tests;
- industry's workspace builds the binary from the pinned tag, as every
  program;
- its release workflow signs it with industry's minisign key.

So there is one trust root and one download, and no skew. RipHub's DS8 ships
the plugin the same way. Nothing new is the owner's. Interface keeps its
source tags, with no binaries (AGENTS.md line 73).

Rejected for 2.x: a release of its own (a new signing key and upload
credentials, which only the owner can make; two artefacts to keep in step).
It can come at 3.0, if Interface is to run without an industry.

## 5. The work

### 5.1 One pair, not six

The program owns one listener. It cannot serve some pages while industry
serves the rest, without both sides in one release or a forwarding shim. So
there is one feature pair:

- `ui-program` replaces `tehas-industry:web-server`, in **industry's**
  record, as the implementation plan's section 12.4 has it (line 1005). Its
  seam is industry's: `workshop create` writes the unit, and the workshop
  binds the sockets or the port.
- Interface's five building features (`ui-router`, `ui-files`,
  `ui-views`, `ui-signin`, `ui-door`) are removed from its record, unshipped.
  N1 to N8 are building steps behind `ui-program`, tested in the program over
  the fake.
- `ui-program` is `building`: off, and refused in a release build. So no
  released industry offers anything twice.
- **The risk, plainly:** it is one minor, all or nothing. The release that
  ships `ui-program` on purges `web-server`, `web-router`, `web-files`,
  `web-views`, `web-signin`, the `workshop-auth` crate and the page half of
  `web.rs` and `ui.rs` (the implementation plan, section 12.2): about 12,000
  lines. If any piece is not ready, that release stays at B6 and the program
  waits for the next minor.

R4, U1b, U2b and U3b are skipped. They would bind each piece to `App` inside
industry first, and U4 would bind it again over the API.

### 5.2 The order, against RipHub

RipHub changes what the pages draw and how they act, not only sign-in:

- DS9 and I-N3a put the provider's label on the pages and `data-adapter` on
  the shell. Those files are Interface's since B6, so the change comes in
  by the sync (B1's step). Redone after RipHub: the sync, and the route
  snapshots and `pages-frozen.json` the tests copy.
- I-P14 takes credentials out of `ticket_port` and `ticket_acts`, behind
  endpoints 12 and 18 to 20. Redone: those endpoints' types and the fake's
  answers.
- I-P15a and I-P15b rewrite sign-in. Redone: endpoints 25 to 29.

So the Interface-only work goes in this order, least to redo first:

1. **Now:** N0, N1, N2a (the reads RipHub does not touch: 1 to 6, 8, 30, 32),
   N4, N6a, N8.
2. **Next:** N3a and N5, over N6a's sessions and the fake.
3. **After RipHub's beta.1**, when its tree is whole and its interface frozen
   (RipHub plan section 8, stage discipline): N2b, N3b, N6b, and N7, which
   needs the call that signs for the door from N2b.
4. **Industry's N9 to N11** start from `v22_riphub` after that beta.1 and
   land on industry's `v2.3`. The purge lands after 2.2.0, when the 2.3 line
   rebases onto it (RipHub plan section 5, item 5). Before beta.1, RipHub's
   tracks 9 and 10 rewrite `web.rs`, `main.rs` and `workshop.rs` daily.

Cost of doing it now: about 4,000 lines against a fake, of which about 1,000
(N2b, N3b, N6b, N7) wait for RipHub anyway. Builders and reviews are shared with
RipHub's crunch, which has no slack before its beta.1. Cost of waiting until
2.2.0 (planned for 2027-01-03 at the earliest, plus the freeze; RipHub plan
section 11): nothing is built twice, but the rest of 2.3 waits on the
program.

## Tasks

Sizes as in the implementation plan: S under 300 lines written, M 300 to
1,000, L over 1,000.

| Task | What | Done when |
| --- | --- | --- |
| N0 | Interface, S. Remove the five building features and their registries from `.tehas/features.toml`; update `docs/architecture.md`. F2 (#31) is closed, so this is a task of its own | `tehas-jig check`; the flags tests pass with no feature |
| N1 | Interface, M. `crates/program`, the binary: connects to `ui.sock`, reads `hello`, binds the listener, picks the site by `Host`, answers `/health`, stops cleanly. No settings, no secrets | it starts against a fake industry; it exits 78 on a version mismatch |
| N2a | Interface, M. `crates/inside`: the API's client and types for endpoints 1 to 8, 30 and 32. `crates/fake-industry`: a socket server with recorded answers and the peer check. After N1 | each endpoint round-trips its model over the fake |
| N2b | Interface, M. Endpoints 9 to 29 and the one that signs for the door, with the person, the window and `last-event-id`. After N2a and RipHub's beta.1 | the same |
| N3a | Interface, M. The pages that read endpoints 2 to 8 alone: landing, factory page, room, `usage.json`, the live streams, with each `Handler`'s checks. After N2a, N6a | their cases of the route snapshots and `pages-frozen.json` pass over the fake |
| N3b | Interface, L. The milestones and releases pages, the ticket and chat pages and every write, ported from `web.rs`. A queue move needs a person and a window: no rule takes a request with no person (2.1). After N2b, N3a, N6b | the remaining page cases pass; a queue move with no person is refused |
| N4 | Interface, S. The files: U1a's handlers in the program. After N1 | the asset cases of the route snapshots pass |
| N5 | Interface, M. The views: `Registry` over endpoint 30, `Vouched` over the folder (the comment on #57). After N2a, N6a | U2a's tests pass through the program |
| N6a | Interface, M. Sessions and the gate in the program, with a fake `Exchange`: cookies, hand-offs, `end_login` on `signed-out`. After N1 | U3a's session tests pass through the program |
| N6b | Interface, M. `Exchange` and `Readers` over endpoints 25 to 28; `/auth/frame` over 29. After N2b, N6a | a fake provider signs a person in and out through the fake industry |
| N7 | Interface, M. The door: `Plants` over endpoint 30, signed by a call of its own, the door documents polled; R8's notes kept (the comments on #45). After N2b, N6a | R2's tests with a fake plant pass through the program, behind a TLS proxy and over HTTP/2 |
| N8 | Interface, S. The pass-through (2.5), with the header rules of 2.3. After N1 | the `/host/*` cases pass through to the fake, and those of senders and annexes are refused |
| N9 | industry, L, behind `ui-program` (recorded with F1). The two sockets and the endpoints in `industry-workshop`, over `App`; the handles; door signing; the frame codes and sessions moved out of `workshop-auth` into industry's own code (3.4); the `.socket` units; the `queue` command onto `mill.sock`. After B6, F1, N2b, RipHub's beta.1 | Interface's client tests run against the real server; the fake's recordings match it |
| N10 | industry, L. The host and the purge: `industry-interface` in `release-programs` and the pack; its user, its unit and the three `.socket` units, the workshop's two and the people's, in `workshop create`; the program's two units removed when off; ship `ui-program` on; purge the five pieces and `workshop-auth`; public rows held to the surface list. About 500 lines written, about 12,000 deleted. After N3a to N9, F4 | `cargo xtask pairs check`; `surface check` with no departure; the route snapshots unchanged |
| N11 | industry, M. The hops from 2.1 and 2.2 start the program on the old state. After N10 | both hops pass; the units and cookie names are as the implementation plan's section 6 asks |
| N12 | tehas-e2e, M. Install 2.1 or 2.2, upgrade to the 2.3 rc, sign in, open each page, the door, a press. After N11 | green at the rc attempt |

About 7,500 lines written, about 2,500 of them in N3a and N3b, mostly
ported; about 12,000 deleted from industry at N10. These are estimates from
the implementation plan's sections 1.3 and 12.6, not measured.

N3a and N3b take 31 of the 41 handlers of `routes.rs`. The other 10 are N6's
(the 7 `Auth*`), N8's (`PostMessage`, `MessageAnswer`) and N1's (`Health`).

### Every open issue

| Issue | What happens | Why |
| --- | --- | --- |
| #1 | stays; its end is now the program | the programme's epic |
| #2, #14 A11, #15 A12 | #14 and #15 closed, then #2 | done in substance: alpha.1 and alpha.2 are tagged |
| #16, #17 B1, #18 B2 | #17 and #18 closed; #16 stays | done in substance; B6 to B12 remain |
| #22 B6, #23 B7, #24 B8, #25 B9 | stay | the program starts from B6; B8's hop gains N11 |
| #26 B10 | changes: the freeze of the code interface dropped, if decision 8 | its only user is industry at an exact tag |
| #27 B11, #28 B12 | stay | std5 conformance and the 2.3 set's rc and final |
| #29 | stays, with one pair (5.1) | the flags epic |
| #30 F1 | changes: records `ui-program` in industry; hands the program no flags | the pair is industry's |
| #32 F3 | stays | Obeya's own flags, for R6 and R9 |
| #33 F4, #34 F5 | stay; check the one pair, and `door-screens` against it | the purge and the release-set checks |
| #35, #39, #52, #55, #58 | closed when their last open child closes; their done children stay done | their open tasks are replaced |
| #42 R4, #54 U1b, #57 U2b, #60 U3b | closed, replaced by N3a and N3b, N4, N5, N6a and N6b, and N10; their comments move with them | skipped (5.1) |
| #43, #45 R8 | #45 becomes N7; #43 closes with it; `api/door.schema.json` and `door = "1.0"` stay industry's | the door is mounted in the program |
| #46, #47 R5, #48 R6, #49 R7 | unchanged | frame sessions stay industry's (3.4) |
| #50, #51 R9 | changes: `door-screens` ships with `ui-program`, not with `ui-door`, which N0 removes | Obeya's screens need the door, which arrives with the program |
| #61 | holds N0 to N12; its body's "2.5 or 3.0" becomes 2.3 | the program's epic |
| #62 U4 | becomes N9 and N10 | |
| #63 to #67, K1 to K4 | unchanged | the kit is apart from the program |

## 6. Risks

1. Two processes where there was one: more memory, one more thing to fail.
   With the socket down the pages are drawn plain, never blank.
2. A restart of either signs everyone out, as today, now with two causes.
3. Streams cross two hops; the door's limits and its 15 s comment apply to
   both.
4. The workshop or the program's socket unit has the port: the workshop must
   release it before systemd starts that unit.
5. The fake drifts from industry's answers; N9's recording check holds them
   together.
6. One minor, all or nothing, with about 12,000 lines purged in it (5.1).
7. tehas-flags has no package (`docs/architecture.md` lines 12 to 14).
   Without F1 the pair cannot be recorded in industry.

## 7. Decisions for the owner and tehas-pm7

1. Q13, 2.3 or 3.0 (a new unit and user, made by industry itself, nothing asked of the admin): recommended 2.3.
2. One pair, `ui-program` replaces `tehas-industry:web-server`, in industry's record; Interface's five features removed: recommended.
3. All or nothing in one minor; if not ready, that release stays at B6: recommended.
4. Skip R4, U1b, U2b and U3b, with the ticket changes of section 5: recommended.
5. Frame sessions stay industry's, and #47 to #49 do not change: recommended.
6. The order of 5.2: N0, N1, N2a, N4, N6a and N8 now on `v2.3`; industry's tasks after RipHub's beta.1: recommended.
7. Going back below 2.3: a line in the release text, not a 2.2 patch: recommended.
8. Drop the promise that Interface's code interface freezes at beta.1 (B10, AGENTS.md line 74): recommended.
9. tehas-flags: make `tehas-app/tehas-flags`, public, tagged `v0.1.0`, for F1: the owner's; asked twice, not answered.
10. Reword AGENTS.md, the README, the interface plan and std5 A7 to "a program", after decision 2: the lead.
11. R9's `door-screens` loses its pair `ui-door` and ships with `ui-program`, in Obeya's release of the same set: tehas-pm7, with Obeya's project manager; recommended.
12. The program ships inside industry's signed tarball, with no key of its own (4.3): tehas-pm7, as it adds no owner step; recommended.
13. Two sockets made by systemd, `ui.sock` for the program and `mill.sock` for the millwright (2.1): tehas-pm7; recommended.

## 8. Not verified

- How 2.2 lends a person's credential for writes (DS1). The handle must be
  checked against it once DS1 is public.
- The line counts. They are estimates.
