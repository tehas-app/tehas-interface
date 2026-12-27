// The waits, the ends and the words of a page's stream, checked in Node.
// Run by tests/it/islands.rs, or with:
// node --test crates/pages/tests/page_stream.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";

import { ends, mayBeAnothers, offWords, passes, pause, spread } from "../assets/page-stream.model.js";

const EVENTS = "text/event-stream";
const HEAD = "This page is not up to date.";
const answer = (status, title) => ({ status, data: title === undefined ? "Not Found" : { title } });

test("each failure in a row waits longer, to an end, and each page its own share", () => {
  assert.deepEqual([1, 2, 3, 4, 5, 6, 60].map((n) => pause(n, 1)), [2000, 4000, 8000, 16000, 30000, 30000, 30000]);
  assert.deepEqual([0, 0.5, 1].map(spread), [0.75, 1, 1.25]);
  assert.deepEqual([pause(1, spread(0)), pause(9, spread(1))], [1500, 37500]);
});

test("a refusal ends a stream, and a server that cannot tell does not", () => {
  for (const status of [400, 401, 403, 404, 410]) assert.equal(ends(status, "application/json", false), true, String(status));
  for (const status of [408, 429, 500, 501, 502, 503, 504]) assert.equal(ends(status, "application/json", false), false, String(status));
  assert.deepEqual([400, 401, 403, 404, 408, 429, 500, 502].filter(passes), [408, 429, 500, 502]);
  // A page drawn for nobody has no sign-in that ended.
  assert.equal(ends(401, "", true), false);
  assert.equal(ends(403, "", true), true);
  assert.equal(ends(200, EVENTS, false), false);
  assert.equal(ends(200, "text/html", false), true);
});

test("only a 409 may be the refusal for somebody else's page", () => {
  assert.equal(mayBeAnothers({ status: 409 }), true);
  for (const error of [null, undefined, new TypeError("x"), {}, { status: 401 }, { status: 403 }]) assert.equal(mayBeAnothers(error), false);
});

test("a stream that is asked for again says why, and that the page does it", () => {
  const says = (error) => offWords(HEAD, "waits", error);
  assert.equal(says(new TypeError("Failed to fetch")), HEAD + " The server could not be reached. The page keeps trying.");
  assert.equal(says(null), HEAD + " The server could not be reached. The page keeps trying.");
  assert.equal(says(answer(502, "It could not be checked. Try again.")), HEAD + " It could not be checked. The page keeps trying.");
  assert.equal(says(answer(502)), HEAD + " The server answered 502. The page keeps trying.");
  assert.equal(says(answer(401, "sign in first")), HEAD + " The server does not show it just now. The page keeps trying.");
  assert.equal(offWords(HEAD, "late", null), HEAD + " The server has not answered yet. The page keeps trying.");
});

test("a stream that has ended says what is so, and to load the page only where that helps", () => {
  const says = (error, begun) => offWords(HEAD, "ended", error, begun);
  assert.equal(says(answer(401, "sign in first")), HEAD + " You are signed out. Load the page again.");
  assert.equal(says(answer(403, "You may not read this")), HEAD + " You may not read this. Load the page again to ask once more.");
  assert.equal(says(answer(403, "You may not read this"), "Copy it"), HEAD + " You may not read this. Load the page again to ask once more. Copy it before that.");
  assert.equal(says(answer(403, "You may not read this"), null), HEAD + " You may not read this.");
  assert.equal(says(answer(403)), HEAD + " You may not read it. Load the page again to ask once more.");
  assert.equal(says(answer(404)), HEAD + " It is not there.");
  assert.equal(says(answer(404, "no such ticket"), "Copy it"), HEAD + " No such ticket.");
  assert.equal(says(answer(401), "Copy it"), HEAD + " You are signed out. Copy it. Then load the page again.");
  assert.equal(says(answer(401), null), HEAD + " You are signed out.");
  // The server may ask for a new page itself.
  assert.equal(says(answer(409, "Please reload."), "Copy it"), HEAD + " Please reload. Copy it before that.");
  assert.equal(says(answer(409, "Please reload.")), HEAD + " Please reload.");
  assert.equal(says(answer(409, "Load the page again to go on.")), HEAD + " Load the page again to go on.");
});
