// Property tests for the page's stream (R13): page-stream.model.js over the
// failures, the answers and the words fast-check draws. Run by
// crates/pages/tests/it/islands.rs with the other model tests, or with:
//   node --test crates/pages/tests/page_stream_props.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";

import { LONGEST, ends, offWords, pause, spread } from "../assets/page-stream.model.js";
import fc, { check } from "./fast_check.mjs";

const random = fc.double({ min: 0, max: 1, noNaN: true });
const status = fc.integer({ min: 200, max: 599 });
const title = fc.oneof(fc.string(), fc.constantFrom("Not now. Try again.", "Please reload.", "sign in first"));
const problem = fc.record({ status, data: fc.oneof(fc.string(), fc.constant(null), fc.record({ title })) });
const HEAD = "This page is not up to date.";

test("no failure makes the next wait shorter, and none is over the page's longest", () => {
  check(
    fc.property(fc.nat({ max: 5000 }), random, (failures, at) => {
      const share = spread(at);
      const wait = pause(failures, share);
      assert.ok(wait > 0 && wait <= Math.round(LONGEST * share) && pause(failures + 1, share) >= wait);
    }),
    2000,
  );
});

test("a server's failure ends no stream, and a refusal of a person ends each", () => {
  check(
    fc.property(status, fc.string(), fc.boolean(), (code, type, visitor) => {
      const over = ends(code, type, visitor);
      if (code >= 500) assert.equal(over, false);
      if (code === 403 || code === 404 || (code === 401 && !visitor)) assert.equal(over, true);
    }),
    2000,
  );
});

test("what is said begins with the page's own sentence, and says that it is tried again or not", () => {
  check(
    fc.property(problem, fc.constantFrom("late", "waits", "ended"), fc.option(fc.constant("Copy it")), (error, now, begun) => {
      const words = offWords(HEAD, now, error, begun);
      assert.ok(words.startsWith(HEAD + " "));
      assert.equal(words.endsWith(" The page keeps trying."), now !== "ended");
    }),
    2000,
  );
});
