// The ticket page's model, checked in Node with no document. Run by
// tests/it/islands.rs, or with:
// node --test crates/pages/tests/ticket_models.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";

import { refusal, took, unfit, when } from "../assets/industry-ticket.model.js";

// A press's data reads in the wire module (industry-ticket.wire.js), the
// page's one client. That module loads the kit's press; the test answers
// the two calls a vendored module may make of a document as it loads with
// empty objects before taking the module in. pressBody itself is pure:
// the document never reaches it.
globalThis.document ??= { createTreeWalker: () => ({}), createElement: () => ({}) };
const { pressBody } = await import("../assets/industry-ticket.wire.js");

test("a length of time reads in words", () => {
  assert.equal(took(30), "under a minute");
  assert.equal(took(18 * 60), "18 min");
  assert.equal(took(2 * 3600 + 26 * 60), "2 h 26 min");
  assert.equal(took(3 * 86400 + 4 * 3600), "3 d 4 h");
  assert.equal(took(-5), "under a minute");
});

test("a moment names its day only before today", () => {
  const at = Date.parse("2026-11-19T12:00:00") / 1000;
  assert.ok(!/Nov/.test(when(at, at * 1000 + 60000)));
  assert.ok(/Nov/.test(when(at, at * 1000 + 3 * 86400000)));
  assert.equal(when("soon", 0), "");
});

test("a comment that is empty or too long is refused before the post", () => {
  assert.equal(unfit("", 5, "Forge"), "There is nothing to add to the logbook.");
  assert.equal(unfit(" \n ", 5, "Forge"), "There is nothing to add to the logbook.");
  assert.equal(unfit("12345", 5, "Forge"), "");
  assert.equal(unfit("123456", 5, "Forge"), "That is too long for one comment on Forge.");
  // A character is one however many units the browser keeps it in.
  assert.equal(unfit("\u{1f98a}".repeat(5), 5, "Forge"), "");
});

test("a press's data reads as its body, and one that does not is refused", () => {
  assert.deepEqual(pressBody('{"kind":"plan"}'), { body: { kind: "plan" } });
  assert.deepEqual(pressBody("null"), { body: null });
  assert.equal(pressBody("plan"), null);
  assert.equal(pressBody(""), null);
  assert.equal(pressBody('{"kind":}'), null);
});

test("a refused stream is said in the server's words, its problem's title, else by its status", () => {
  assert.equal(refusal(401, { title: "Sign in with GitHub first." }), "Sign in with GitHub first.");
  assert.equal(refusal(404, { title: "No ticket #9 here.", status: 404 }), "No ticket #9 here.");
  assert.equal(refusal(502, { title: "" }), "");
  assert.equal(refusal(502, "Bad gateway"), "The server answered 502.");
  assert.equal(refusal(400, { title: 7 }), "The server answered 400.");
  // The old member alone is not read (#2093).
  assert.equal(refusal(409, { error: "Gone." }), "The server answered 409.");
  assert.equal(refusal(503, null), "The server answered 503.");
  assert.equal(refusal(503, ""), "The server answered 503.");
  assert.equal(refusal(500), "The server answered 500.");
});
