// The ticket page's model, checked in Node with no document. Run by
// tests/it/islands.rs, or with:
// node --test crates/pages/tests/ticket_models.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";

import { doubt, draftOf, openTries, parted, PARTS, refusal, took, unfit, unfitReply, unsure, when, whole } from "../assets/industry-ticket.model.js";

// A press's data reads in the wire module (industry-ticket.wire.js), the
// page's one client. That module loads the kit's press; the test answers
// the two calls a vendored module may make of a document as it loads with
// empty objects before taking the module in. pressBody itself is pure:
// the document never reaches it.
globalThis.document ??= { createTreeWalker: () => ({}), createElement: () => ({}) };
const { newKey, pressBody, stored } = await import("../assets/industry-ticket.wire.js");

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

test("a reply that is empty or too long is refused before the post", () => {
  for (const text of ["", " \n\t "]) assert.equal(unfitReply(text, 5), "There is nothing to reply.");
  assert.equal(unfitReply("123456", 5), "A reply is at most 5 characters.");
  assert.equal(unfitReply("\n 12345 \n", 5), "");
  assert.equal(unfitReply("\u{1f98a}".repeat(5), 5), "");
});

test("only an answer with every part is the page's own", () => {
  const parts = Object.fromEntries(PARTS.map((name) => [name, "<p></p>"]));
  assert.equal(whole({ parts }), true);
  for (const name of PARTS) assert.equal(whole({ parts: { ...parts, [name]: undefined } }), false, name);
  for (const v of [null, undefined, "<html>", 1, {}, { parts: null }, { parts: "x" }]) assert.equal(whole(v), false, JSON.stringify(v));
});

// The sentences are industry's own.
test("an answer that says what became of the press gets no doubt after it", () => {
  for (const told of [
    "The press is done, but the ticket could not be shown again. Load the page again.",
    "The comment is posted, but the ticket could not be shown again.",
    "Your sign-in ended before it was known whether all of this was done. Sign in again, and look at the ticket before you press again.",
    "It is not known whether this was done. Look before you press again.",
    "It is not known yet whether the comment is posted: it is still on its way. Look at the logbook before you add it again.",
    "It is not known how much of this was done. Look at the ticket before you press again.",
  ]) {
    assert.equal(unsure(told), told);
    assert.equal(doubt(told), told);
  }
  assert.equal(unsure("The press is done"), "The press is done.");
  // Only an answer that begins with it says that the press is done.
  assert.match(unsure("Nobody knows if The press is done."), /done\. It is not known whether this was done/);
});

test("a doubt and a refused stream follow the reason as a sentence of their own", () => {
  assert.ok(doubt("sign in first").startsWith("sign in first. Your comment may be on the ticket already"));
  assert.ok(doubt("No answer came.").startsWith("No answer came. Your"));
  assert.equal(unsure("no answer"), "no answer. It is not known whether this was done: look at the ticket before you press again.");
  // "Not known" in the words of another program is no doubt of the press.
  assert.match(unsure("The code host did not answer: name not known."), /not known\. It is not known whether this was done/);
  assert.match(doubt("The code host did not answer: name not known."), /not known\. Your comment may be on the ticket already/);
  assert.match(parted("sign in first", true), /this tab keeps it/);
  assert.match(parted("sign in first", false), /Copy it before you leave/);
});

test("what the tab kept is read back for its own account only, and nothing of the old form", () => {
  const tries = [{ text: "a", key: "k", unsure: true }];
  const none = { text: "", tries: [] };
  const kept = stored(JSON.stringify({ account: "4711", text: "a", tries }));
  assert.deepEqual(draftOf(kept, "4711"), { text: "a", tries });
  assert.deepEqual(draftOf(kept, "4712"), none);
  for (const bad of [null, "", "{", "null", "[]", '{"account":"4711"}', '{"account":"4711","text":1,"tries":[]}', '{"login":"4711","text":"a","tries":[]}']) assert.deepEqual(draftOf(stored(bad), "4711"), none, String(bad));
  assert.deepEqual(draftOf(stored('{"account":"4711","text":"a","tries":[null,{"text":"a"},{"text":"a","key":""}]}'), "4711"), { text: "a", tries: [] });
});

test("a kept reply has the question it was written for, as text or not at all", () => {
  const kept = (more = {}) => draftOf(stored(JSON.stringify({ account: "4711", text: "a", tries: [], ...more })), "4711");
  assert.deepEqual(kept({ to: "31" }), { text: "a", tries: [], to: "31" });
  assert.deepEqual(kept({ to: 31 }), { text: "a", tries: [] });
  assert.deepEqual(kept({}), { text: "a", tries: [] });
});

test("a pressed text is kept with at most one other, one in doubt before one refused", () => {
  const [a, b, c] = [true, false, true].map((unsure, i) => ({ text: "abc"[i], key: "k" + i, unsure }));
  assert.deepEqual(openTries([], a), [a]);
  assert.deepEqual(openTries([a], a), [a]);
  assert.deepEqual(openTries([a, b], c), [a, c]);
  assert.deepEqual(openTries([a, c], b), [c, b]);
  assert.deepEqual(openTries([a, c], a), [c, a]);
});

test("a key is a new word each time, within the workshop's 200 bytes", () => {
  const some = new Set(Array.from({ length: 100 }, newKey));
  assert.equal(some.size, 100);
  for (const key of some) assert.match(key, /^log-[0-9a-f]{32}$/);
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
