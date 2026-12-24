# The Interface as its own program, beside the Factory and the Industry

Status: draft
Date: 2026-12-15. Issue #62.
Changed 2026-12-23 (#106), in 2.4 and 2.6: what `hello` and `usage` carry, the person on 11, the query of 15, and how `signed-out` and a 503 are read. Also the bodies of 25 to 29, in 2.4 and 3.2; the end of a session and the sign-in under way, in 3.1 and 3.2; and what `hello`'s origins are held to, in 2.6. The same day, in 2.4, 2.6, 3.1 and 3.2: the limits of 25 to 29, the address 25 answers, what the answer of 28 does, the end of a handle in industry, and the browser's cookies. And in 2.2, 2.4 and 2.6 (#151): how old the answers of 3 and 6 are, what failed since, and the line of seconds beside 3. In 2.1, 2.3, 2.4, 2.6 and 3.5 (#141): the relay of a framed view's calls, 33.
Changed 2026-12-23: 2.7 is new, the program's own limits. 2.4 has `proxies` in `hello`.
Changed 2026-12-24, in 1, 2.3, 2.5 and 3.4: the calls of annexes and senders are refused at the people's address, and `/host/*` alone is passed on.

**Goal:** a design for the owner and tehas-pm7 to decide on. The Interface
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
No port, no setting, no secret: the paths are compiled in.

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
| `ui.sock`, made by systemd in a folder of root's: owner `millwright`, group `interface`, mode 0660 | the program alone | the uid of the user `interface` | endpoints 1 to 33 below |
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
  `live --json`. Beside the fields of `usage --json` stands one more, the
  last line of `live --json` (2.4).
- Everything else is a type of `crates/model`, `Serialize` and
  `Deserialize`. Industry depends on the Interface and fills them, as `ui.rs`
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
`x-industry-press` and `x-industry-factory`; the rest belong to the callers.

**The page's person** goes no further than the program. A press goes with the
session the browser has at that moment, which is another person's after a
change in another tab. So each press of a page names in `x-industry-login` whom
the page was drawn for (tehas-app/tehas-interface#149). The program compares it
with the session's login, whatever the letters' case, once, for every request
that is no read, before anything is done for it:

- When they differ it answers 409, in the words of industry's own check, which
  the page shows. Nothing is asked of industry.
- A press without the header is taken as before, and so is one with no session,
  which the gate answers. The header is no sign-in and gives no right.
- `/auth/` is left alone, and what is under `/annex/` is refused before (2.5).
  Under `/relay/` the 409 carries `x-industry-relay: refused`, so a
  framed view hears that its press was refused and no more; the page around it
  shows the sentence.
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
| 1 | `GET hello` | | the start: versions, listener, each site's host and whole origin (the factories' own sites too), the factories with a chat, those with milestones, the code host's label and web host; optional, as `proxies`: the addresses the people's proxy connects from, read and kept, not used yet | new |
| 2 | `GET status` | | landing, factory page, panels | public |
| 3 | `GET usage` | | landing, `usage.json`; how old it is and what failed since, as below; the last line of 4 in `live_line` | public |
| 4 | `GET live` (stream, `?factory=`) | | `/live`, `factory/{f}/live` | public |
| 5 | `GET known` | | every page's bar; ticket setups; every factory in `factories`, and in `repos` those whose repository is known (3.3) | new |
| 6 | `GET activity` | | landing; how old it is and what failed since, as below | new |
| 7 | `GET achievements` | | landing, factory page | new |
| 8 | `GET line` | | landing's line panel | new |
| 9 | `GET factories` | P | chat's `factories` | new |
| 10 | `GET f/{f}/milestones` | P | milestones page and JSON | new |
| 11 | `GET f/{f}/releases` | P | releases page and JSON | new |
| 12 | `GET f/{f}/ticket/{n}` | P | `ticket_json` | new |
| 13 | `GET f/{f}/ticket/{n}/events` (stream) | P | `ticket_events` | new |
| 14 | `GET f/{f}/lines?since=` | P | chat's `lines` | new |
| 15 | `GET f/{f}/events` (stream, `?after=` or `?tail=`) | P, W | chat's `events`, presence | new |
| 16 | `GET f/{f}/queue` | P | chat's `queue` | new |
| 17 | `GET f/{f}/waits` | P | chat's `waits` | new |
| 18 | `POST f/{f}/milestones` | P | a milestone press | new |
| 19 | | | unused: the ticket's chat has left the pages | |
| 20 | `POST f/{f}/ticket/{n}/act` | P | `ticket_act` | new |
| 21 | `POST f/{f}/say` | P, W | the operator's word | new |
| 22 | `POST f/{f}/waits` | P, W | a wait pressed | new |
| 23 | `POST f/{f}/queue` | P, W | a move by a person | new |
| 24 | `POST f/{f}/control` | P, W | control taken | new |
| 25 | `POST people/link` `{"site","state"}` | | sign-in: the provider's address, `{"url"}`, https and on the web host of `hello` | new |
| 26 | `POST people/exchange` `{"site","code"}` | | sign-in: the person, for a code, `{"login","handle","ends_at"}` and no other field; `ends_at` is when the sign-in ends at the provider, in seconds since 1970, or `null` | new |
| 27 | `GET people/reads/{f}` | P, or nobody | whether this person, or anybody, may read the repository, `{"reads":"yes"\|"no"\|"unsure"}` and no other field | new |
| 28 | `DELETE people` | P | sign-out, 204, also for a handle industry no longer has | new |
| 29 | `POST people/frame` `{"origin","challenge"}` | P | `/auth/frame`: a one-use code for an annex's page, `{"code"}`; the challenge is a SHA-256 in base64url with no padding, 43 characters | new |
| 30 | `GET annexes` | | names, origins, served, pins, the factories each is on for; which those are, and that the field is always written, `Annex::factories` in the model says; and what its own view list puts in the menu, `Annex::menu`, and the page it has for people, `Annex::page`, both of which an older industry leaves out | new |
| 31 | `POST door/sign` | P | the door's `x-industry-door` for one request | new |
| 32 | `ANY public/...` | | industry's public routes (2.5) | public |
| 33 | `GET, POST, PUT, PATCH, DELETE relay/{annex}/{path}` (a stream with `Accept: text/event-stream`) | P | one call of a framed annex view (3.5) | new |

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

- The program waits 10 seconds for an answer, and on 26 it waits 100. It sends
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

**33 endpoints.** 4 answer what is public already: 2, 3, 4 and the family
at 32. 29 are new: 13 reads (2 of them streams, 13 and 15), 7 writes, 5 for
people, 3 for annexes, their views and the door, and 1 to start. Obeya's 28 routes are not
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
same whatever name, factory or key was sent. Its sentence
says that these calls are not answered here and that the proxy in front has to send
them to industry. So whoever has set up a program by hand finds out what is wrong,
and a stranger learns nothing of this installation. A 404 of the plain kind would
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
program that strangers can reach).

### 2.6 Errors and versions

- Errors are RFC 9457 problems, the one shape industry uses (#2093).
  - 401 with a type whose last part, after `/` or `:`, is `signed-out`: the
    provider no longer takes the person's credential. The program ends the
    sessions of that login on every site, up to the sign-in it asked about, as
    industry's `end_login` does today (`web.rs` lines 2985, 4479, 5362 and
    5815), and industry drops the handle. 27 and 29 answer this for a handle
    industry does not know, too. On 28 it does the same. For a handle industry
    does not know 28 answers 204. The answer speaks of the handle the call was
    made with. The program counts the sign-ins in the order in which their
    answers of 26 reached it, with no clock, and ends those of that login up to
    and with the one of that handle, and none that came after it. Two sign-ins
    of one person that cross can so be numbered the other way round; the bound
    of 3.2 holds for both. The answer counts only while a session with that
    handle still lives. Where that one has ended meanwhile, by a sign-out, by
    its time or by a new sign-in in its place, industry may know the handle no
    more: the answer then ends nothing, and the page that asked is answered as
    for nobody. 28 is asked after the end, so its answer always counts. A page's
    call that names nobody, and one of 32, counts as one with the handle of
    whoever sent the request. Not so 30: any refusal of it means that there are no views. Of two handles of one login
    the later one lives until a call with it, or with a still later one, is
    answered so. A session handed to another site is of the sign-in it came
    from, and so is a hand-off.
  - 403, 404, 409, 423 (the control lock) and 429 pass to the page.
  - The program waits ten seconds for the whole answer of a read (1 to 17, and
    30), and as long for a stream (4, 13 and 15) to begin; 2.4 names the limits
    of 18 to 29, and 3.5 those of 33. What has not come by then is no answer. A stream that has begun
    has no time limit of its own, nor has 32. How many reads go out at once,
    and how long an answer may be, is in 2.7.
  - 503, or no socket: the page is drawn plain, with a line that industry is
    not answering. Sign-in is never blocked by it (UI layer rule 4).
  - On 3 and 6 a 503 of the type `not-read-yet` is an answer: industry is there
    and has no good read yet (2.4). Any other 503 on them is the quiet above.
  - On 9 to 17 a 503 with a JSON object as its body is a refusal, and so is any
    other 5xx that is a problem with a title. Both pass to the page as the ones
    above do.
  - On 25 and 26 a 503 with a title is a refusal like a 4xx (3.2).
- A person's press goes one way on every site (`crates/program`, `web/press.rs`;
  the list in 2.4 says what the client knows of it):
  - It is taken when the page's person is the one signed in (2.3), the session
    lives, the `Origin` is this site's own and the body is JSON. 21 to 24 name
    their window too. The body has 30 seconds and its size. Then the session is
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
  - The program keeps an id for five minutes after its answer, 64 of a login and
    4,096 in all, and 32 MiB of answers. When there is no place, the one answered
    longest ago goes. An id whose answer is not kept any more is a 504.
  - Ids are not kept over a restart. A press with the mark of another run makes
    no call and is a 504: it is not known, load the page again, sign in and look.
  - The page waits 160 seconds for the answer to a press, a little longer than the
    program works on one. Then it says that it is not known.
  - A press without an id, as from a page with no mark, is taken as one that is new.
  - The program asks industry nothing before it, so no read holds a press up.
    Whether the person may do it is industry's to say.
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
  the Interface tag and the API version. The program stops with 78 on a
  mismatch, which only a broken install gives. The API is internal and
  changes in any release, with both sides.
- The program does not start on origins in `hello` that do not agree: the
  chat's, each host site's and each factory's own is what the landing site's
  gives by the rule for names, scheme and port included, and an http origin is
  under a suffix of one label. These are what the sign-in goes by.
- Industry keeps all its own checks: the operator, the control lock, the
  sender's key, the reader's right. The program's audience checks come first
  and do not replace them.

### 2.7 The program's own limits

| What | Limit | At the limit |
| --- | --- | --- |
| Reads under way at once (1 to 17, and 30) | 128 | the next one waits for a place, 2 seconds at most, and then counts as not answered |
| Connections of ended reads kept for the next | 32, for 30 seconds | closed; the program looks every 30 seconds, so within a minute |
| The answer of a read | 64 MiB | it counts as an answer that does not read |
| One event of a stream (its id, its name and its data together), and one line of it | 8 MiB | the events before it are handed on, and the stream ends |
| A request's `Host` | one, a name with a port in digits or none | 400, before a site is looked for; `/health` answers all the same |
| The code host's label | 40 characters | a page shows it cut, with `…` |

- **What waits, and how long.** A read waits 2 seconds at most for its place
  and then has its own 10, so 12 at the longest. A stream has its place until
  it begins. These take no place and never wait for one: 25 to 29, 32, and the
  read of `known` that the gate makes when 27 could not be answered. So a press
  or a passed-on call never fails for want of a place. These waits come on top of
  the times named elsewhere in this plan.
- **Why 128.** The landing page makes five reads at once, so 25 such pages go
  out in the first round. Measured in four runs, with a stand-in at the other
  end of `ui.sock` that takes 50 ms for an answer: 400 landing pages asked for
  at the same moment all came whole, the last after 1.2 to 1.6 seconds, and the
  program had at most 386 to 542 files open.
- **A passed-on call has a connection of its own**, closed after its answer.
  The client keeps idle connections for each `Host` apart, so kept ones would
  be of little use to the next call.
- **A long line** costs the same for each of its bytes, in however many pieces
  it comes. One run took 18 ms for 4 MiB in pieces of 8 KiB.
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
  sign-in ends at the provider, or `null`. The program refuses an answer with
  any other field, one that is not `application/json`, and a login that is
  none: letters, digits and single hyphens inside, 39 at most. An end that has
  passed is a failed sign-in.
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
  Nobody waits for the answer. Only `signed-out` changes anything here: it ends
  the login's sessions up to the sign-in of that handle (2.6), and no later
  one. A 28 that is lost is not sent again, and a program that stops sends
  none.
- So a later sign-in can live on a credential that the provider no longer
  takes. It does so for 24 hours after the sign-in at the most (`SESSION_MAX`),
  or until the end that 26 named, when that is earlier. The program holds both
  by its own clock and asks nobody for them, so they hold too when industry is
  never asked or never answers. The hours are those of the computer's clock:
  one that is set back makes them longer by as much. An open live stream ends
  at its next check, five seconds later at the most. Before that such a sign-in
  ends when a call with its handle, or with one of a later sign-in of that
  login, is answered `signed-out`, or after 12 hours without a request.
- The calls with a handle, besides 28, are 9 to 24 for a person, 27, 29 and 31.
  The program makes 27 now: for a factory's page, its numbers and its live
  stream, there at each check, so every five seconds; and for the bar of every
  page, the landing page, the room and the page of an annex's view too, once for
  each factory with a chat (3.3). It makes 29 for `/auth/frame` (3.4). To 27
  industry may answer for five minutes from what it kept: so about five minutes
  for whoever uses one of these. A page whose bar is answered so meets the
  sign-in. The landing page's numbers and its live stream ask nothing for a
  person, and 32 carries no handle. Whoever uses these alone is signed in for
  the whole time, and so is whoever uses the landing page or the room where no
  factory has a chat.
- So industry ends by itself a handle that nobody gives back: that of a 26 whose
  answer was lost, of a 28 that was lost, and of a program that stopped. No
  session of the program's lives longer than 24 hours after its 26.

**What a program gone wrong could do:** act only for people signed in now,
through calls industry checks as theirs. It holds no token and no key. The
door's keys stay in industry, which signs each door request for the
handle's own login (endpoint 31: one local call per request, one per
stream). Under that, `ui.sock` admits only the program's uid.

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
(tehas-app/tehas-industry#2943). The program asks 27 once for each `GET` that the
route table says follows a repository, for the person or for nobody, before it
reads anything for the page:

| 27 | Nobody signed in | A signed-in person |
| --- | --- | --- |
| `yes` | the page | the page |
| `no` | the sign-in, as on any other page | 403, `not-a-reader` |
| `unsure`, or no answer | the sign-in | 502, `bad-gateway` |
| `signed-out` | | the login's sessions up to this sign-in end (2.6), then the sign-in |

- A ticket's data and its events want a signed-in person of a public
  repository too. Every press does.
- No answer of a page that follows the repository tells who is not signed in a
  private factory from an unknown name, by its status, its words or its headers.
  A host name may tell it.
- For nobody signed in, 27 answers `yes` for a public repository and `no` for
  everything else: a private one, a name industry knows no repository of, and a
  repository it could not find out about. For a signed-in person it answers
  `unsure` where industry knows no repository or could not find out, and the
  program then reads `known` (5). A name in its
  `factories` and not in its `repos` is a factory whose repository is not known
  just now: that is in doubt, as any `unsure`, so the page is the 502 and an open
  stream ends. Only for a name in neither does the page itself answer: 404 for
  one that is no factory.
- An open stream of a factory ends at its next check when the answer is no
  longer `yes`. The checks are five seconds apart, and a call that is not
  answered in ten seconds counts as `unsure`. For a signed-in person `known` is
  asked after that, with the same limit. So the stream ends 25 seconds at the
  most after industry stops saying `yes`, or 30 when a slow `yes` was under way.
  When that happens while the stream begins it is up to 65 seconds: ten for the
  `yes` of the gate, 30 for the three reads behind it, five to the first check,
  and 20 for what that asks. Industry itself may say `yes` for up to five
  minutes from what it kept. The session is looked at beside these questions and
  waits for none of them.
- The landing page, `/usage.json` and `/live` are of the whole industry and
  follow no repository: they name every factory to whoever is signed in.
- The bar names a signed-in person the factories they may read and no other,
  its links to a view's page included. The page of a view answers for a factory
  the person may not read as for one that does not exist. For this 27 is asked
  once for every factory with a chat, side by side, on each page that has a
  bar, within two seconds for all of them. What is not a yes by then is
  left out, also a name with no repository.
- The menu has the views an annex names in its own list too, among the
  program's own items by number, but none before the first of those, Industry:
  one numbered lower comes right after it, and so does a plugin's view. A list is a stranger's text: one with more than
  64 KiB of words, or with a character that hides, puts nothing in the menu, and
  a view that leads off the site is left out. So is one that has the address of a
  page or the chat of a factory the person may not read, and `{factory}` in an
  address is the first factory the bar names to them.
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
  looks at a session. `signed-out` (2.6) ends the login's sessions and leads to
  the sign-in too.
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
| a method that is not `GET` or `POST` | 404, as on any path nobody knows |
| a call that is not the page's own: without the header, from another site, or a page load | `refused` 403 |
| a header of the relay named twice | `refused` 400 |
| nobody signed in | `refused` 401 |
| an annex that is not served or not pinned; or a factory the view's own page (`/v/<annex>/<view>?factory=`) would not open for | `refused` 404, one answer for all |
| no answer to 30; or 27 is `unsure` or does not answer, where the annex is served and on for the factory | `down` 503: a doubt is no refusal, and the view may ask again |
| the write's method (`x-industry-method`), the path, or the framed version | `refused` 400 |
| a body over 16 MiB, one that does not arrive within 30 seconds, or no JSON | `refused` 413, 400 |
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
- The page waits 100 seconds for a call: the 10 of 27 and 30, the 30 of the body,
  10 to ask again, the 45 of 33, and 5 more. A body that is too large it
  does not send.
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
- The log has the kind of a failure alone: no annex, no person and no path.

**What industry does with 33.** This half comes with 33. Its own words, with the
status of each:

| What | Answer |
| --- | --- |
| no handle | `refused` 401 |
| a handle that is unknown or has ended, before the annex is asked | 401 `signed-out`, with no word |
| a header of the call twice; another method; a path, a query or a version of the wrong shape; a body that is no JSON or does not arrive | `refused` 400 |
| a body over 16 MiB | `refused` 413 |
| an annex that is unknown, not served or not pinned, or whose door is shut; a factory it is not on for, or anything but a plain yes that the person may read it | `refused` 404, one sentence for all |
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
- **Files it reads:** none of the settings and no secret. The annex view
  copies are root's, in a folder of mode 0755, with the copies and their sets
  read only (`workshop.rs` lines 64 to 75). Any user reads them, as
  `Vouched` asks (`crates/views/src/seams.rs` lines 32 to 55).
- **Logs:** stderr to the journal: `incus exec workshop -- journalctl -u
  industry-interface`.
- **Health:** systemd restarts it; `/health` as in 2.5; `workshop create`
  checks that the unit is active.

No new setting and no new secret: the E6 condition (the implementation plan,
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

- the Interface holds the program's code, its unit template and its tests;
- industry's workspace builds the binary from the pinned tag, as every
  program;
- its release workflow signs it with industry's minisign key.

So there is one trust root and one download, and no skew. RipHub's DS8 ships
the plugin the same way. Nothing new is the owner's. The Interface keeps its
source tags, with no binaries (AGENTS.md line 73).

Rejected for 2.x: a release of its own (a new signing key and upload
credentials, which only the owner can make; two artefacts to keep in step).
It can come at 3.0, if the Interface is to run without an industry.

## 5. The work

### 5.1 One pair, not six

The program owns one listener. It cannot serve some pages while industry
serves the rest, without both sides in one release or a forwarding shim. So
there is one feature pair:

- `ui-program` replaces `tehas-industry:web-server`, in **industry's**
  record, as the implementation plan's section 12.4 has it (line 1005). Its
  seam is industry's: `workshop create` writes the unit, and the workshop
  binds the sockets or the port.
- The Interface's five building features (`ui-router`, `ui-files`,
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
  the shell. Those files are the Interface's since B6, so the change comes in
  by the sync (B1's step). Redone after RipHub: the sync, and the route
  snapshots and `pages-frozen.json` the tests copy.
- I-P14 takes credentials out of `ticket_port` and `ticket_acts`, behind
  endpoints 12 and 18 to 20. Redone: those endpoints' types and the fake's
  answers.
- I-P15a and I-P15b rewrite sign-in. Redone: endpoints 25 to 29.

So the Interface-only work goes in this order, least to redo first:

1. **Now:** N0, N1, N2a (the reads RipHub does not touch: 1 to 8, 30, 32),
   N4, N6a, N8.
2. **Next:** N3a and N5, over N6a's sessions and the fake.
3. **After RipHub's beta.1**, when its tree is whole and its interface frozen
   (RipHub plan section 8, stage discipline): N2b, N3b, N6b, and N7, which
   needs endpoint 31 from N2b.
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
| N2b | Interface, M. Endpoints 9 to 29 and 31, with the person, the window and `last-event-id`. After N2a and RipHub's beta.1 | the same |
| N3a | Interface, M. The pages that read endpoints 2 to 8 alone: landing, factory page, room, `usage.json`, the live streams, with each `Handler`'s checks. After N2a, N6a | their cases of the route snapshots and `pages-frozen.json` pass over the fake |
| N3b | Interface, L. The milestones and releases pages, the ticket and chat pages and every write, ported from `web.rs`. A queue move needs a person and a window: no rule takes a request with no person (2.1). After N2b, N3a, N6b | the remaining page cases pass; a queue move with no person is refused |
| N4 | Interface, S. The files: U1a's handlers in the program. After N1 | the asset cases of the route snapshots pass |
| N5 | Interface, M. The views: `Registry` over endpoint 30, `Vouched` over the folder (the comment on #57). After N2a, N6a | U2a's tests pass through the program |
| N6a | Interface, M. Sessions and the gate in the program, with a fake `Exchange`: cookies, hand-offs, `end_login` on `signed-out`. After N1 | U3a's session tests pass through the program |
| N6b | Interface, M. `Exchange` and `Readers` over endpoints 25 to 28; `/auth/frame` over 29. After N2b, N6a | a fake provider signs a person in and out through the fake industry |
| N7 | Interface, M. The door: `Plants` over endpoint 30, signed by endpoint 31, the door documents polled; R8's notes kept (the comments on #45). After N2b, N6a | R2's tests with a fake plant pass through the program, behind a TLS proxy and over HTTP/2 |
| N8 | Interface, S. The pass-through (2.5), with the header rules of 2.3. After N1 | the `/host/*` cases pass through to the fake, and those of senders and annexes are refused |
| N9 | industry, L, behind `ui-program` (recorded with F1). The two sockets and the endpoints in `industry-workshop`, over `App`; the handles; door signing; the frame codes and sessions moved out of `workshop-auth` into industry's own code (3.4); the `.socket` units; the `queue` command onto `mill.sock`. After B6, F1, N2b, RipHub's beta.1 | the Interface's client tests run against the real server; the fake's recordings match it |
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
2. One pair, `ui-program` replaces `tehas-industry:web-server`, in industry's record; the Interface's five features removed: recommended.
3. All or nothing in one minor; if not ready, that release stays at B6: recommended.
4. Skip R4, U1b, U2b and U3b, with the ticket changes of section 5: recommended.
5. Frame sessions stay industry's, and #47 to #49 do not change: recommended.
6. The order of 5.2: N0, N1, N2a, N4, N6a and N8 now on `v2.3`; industry's tasks after RipHub's beta.1: recommended.
7. Going back below 2.3: a line in the release text, not a 2.2 patch: recommended.
8. Drop the promise that the Interface's code interface freezes at beta.1 (B10, AGENTS.md line 74): recommended.
9. tehas-flags: make `tehas-app/tehas-flags`, public, tagged `v0.1.0`, for F1: the owner's; asked twice, not answered.
10. Reword AGENTS.md, the README, the interface plan and std5 A7 to "a program", after decision 2: the lead.
11. R9's `door-screens` loses its pair `ui-door` and ships with `ui-program`, in Obeya's release of the same set: tehas-pm7, with Obeya's project manager; recommended.
12. The program ships inside industry's signed tarball, with no key of its own (4.3): tehas-pm7, as it adds no owner step; recommended.
13. Two sockets made by systemd, `ui.sock` for the program and `mill.sock` for the millwright (2.1): tehas-pm7; recommended.

## 8. Not verified

- How 2.2 lends a person's credential for writes (DS1). The handle must be
  checked against it once DS1 is public.
- The line counts. They are estimates.
