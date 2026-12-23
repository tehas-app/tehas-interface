// Property tests for the ticket page's model (R13): which text the logbook's
// box may send, and how times read.
// Run by crates/pages/tests/it/islands.rs with the other model tests, or:
//   node --test crates/pages/tests/ticket_props.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";

import { took, unfit } from "../assets/industry-ticket.model.js";
import fc, { check } from "./fast_check.mjs";

test("a comment is sent when it has words and is within the limit, and only then", () => {
  check(
    fc.property(fc.string(), fc.nat({ max: 20 }), (text, max) => {
      const why = unfit(text, max, "Forge");
      assert.equal(why === "", text.trim() !== "" && Array.from(text).length <= max, JSON.stringify(text) + " at most " + max);
    }),
    1000,
  );
});

test("took never says 0 min, and a negative time is under a minute", () => {
  check(
    fc.property(fc.integer({ min: -1_000_000_000, max: 1_000_000_000 }), (seconds) => {
      const words = took(seconds);
      assert.notEqual(words, "0 min");
      if (seconds < 60) assert.equal(words, "under a minute", "a negative gives the under a minute words");
      assert.match(
        words,
        /^(under a minute|[0-9]+ min|[0-9]+ h(?: [0-9]+ min)?|[0-9]+ d(?: [0-9]+ h)?)$/,
        "a length of time reads in words",
      );
    }),
    500,
  );
});
