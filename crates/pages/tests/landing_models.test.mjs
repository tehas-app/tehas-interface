// The landing page's one reading, checked in Node with no document: the
// wire module holds no request, and its reading is pure.
// Run by tests/it/islands.rs, or with:
// node --test crates/pages/tests/landing_models.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";

const { secondData } = await import("../assets/landing.wire.js");

test("a second's data reads as the page's fields, and one that holds nothing to draw is none", () => {
  const data = { flight: "3 in flight", html: "<svg></svg>" };
  assert.equal(secondData(data), data);
  for (const none of [null, undefined, "", "a line", 3, true]) assert.equal(secondData(none), null);
});
