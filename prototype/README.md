# The industry's prototype

`index.html` is the industry's prototype, as coding standard std4 rule R15
asks: step 1 brings it up to the build. It shows today's industry pages as
the build draws them (the landing page, sign-in, the chat, a ticket, a
factory, its milestones and its releases) under Obeya's
shell: its tokens, base, top bar, foot and addresses. The views' styles are
the build's own files, inlined as they are.

The room is Obeya's. Where a page leads into it, the prototype shows a stub
that links to Obeya's prototype
(<https://github.com/tehas-app/tehas-annex-obeya/blob/main/prototype/index.html>).

## Open it

Open `index.html` in a browser, or serve this folder with any static
server. Each view has an address after the `#`, such as
`index.html#/factory/acme-web/milestones`. A sample world is chosen with
`?sample=<name>`: `default`, `signed-out`, `empty-chat`, `unread`,
`part-350` (a second part's menu view at 350, #2227), `not-a-reader` (a
person who may not read acme-api's repository), `other-person` (somebody
else signed in after the page was drawn), `not-answered` (a program's
message that a restart left without an answer) or `obeyas-room` (Obeya's
room opens for acme-web).

## The oracle

```
cd prototype/oracle && npm ci && npm test
```

runs the scenarios in `oracle/scenarios.js` on the prototype, headless, in
jsdom. `npm run test:built` runs them on the pages that the program serves,
and `npm run test:both` on both, where a scenario that ends differently on
the two fails. It needs cargo and no browser. The program is started on a free
port over a made-up industry (`crates/program/examples/oracle`) that answers
with the prototype's sample world, and the pages run the scripts that it
serves. A run takes about half a minute, the build aside, and any number may
run side by side.

What the pages do not have yet is a scenario named with `designed(name,
reason, fn)`: it runs on the prototype alone, and the run says the reason.

When a run is red, cure the page. For a change of design, change the prototype
and the pages together. The gate runs both (`scripts/verify.sh`), and is red too
when fewer scenarios ran on both than the number written there, or the run does
not say how many. Raise that number with each new scenario. `oracle/enforcement`
says that a red run fails the gate.

`oracle/kit/` is the oracle kit, vendored byte for byte from
tehas-standard's `tools/oracle` at
[a main commit](https://github.com/tehas-app/tehas-standard/tree/b7a2243a5cf1e71e0737d651f4a3a91aadbefd61/tools/oracle)
(the kit has no tag yet), and `oracle/kit.sha256` is its hash list, taken
with it. The repository is not on `.tehas/` yet, so the copy is made by
hand; after the move (#2047), `dot_tehas.py sync` takes the kit and pins it. Each run checks the kit against that list first and refuses
a kit file that differs. The workshop's tests run the same check
(`crates/workshop/tests/it/prototype_kit.rs`), so a hand edit fails the gate
too. Take a new kit and its list together; do not edit either here.
