// Property tests for what a factory holds (R13): factory-holds.model.js over the
// answers fast-check draws. Run by crates/pages/tests/it/islands.rs with the other
// model tests, or with:
//   node --test crates/pages/tests/factory_holds_props.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";

import { holdsOf } from "../assets/factory-holds.model.js";
import fc, { check } from "./fast_check.mjs";

const issue = fc.integer({ min: 1, max: 999999999 });
const why = fc.oneof(fc.constantFrom("parked", "account", "of-tomorrow", ""), fc.string());
const text = fc.oneof(fc.constantFrom("", " ", "…", "Two people changed it."), fc.string());
const clear = fc.oneof(fc.constantFrom("", "write a new comment", "`tehas phase lift 12`", "find out\u2026"), fc.string());
const row = fc.record({ issue, why, text, clear, cut: fc.constant(true) }, { requiredKeys: ["issue", "why", "text", "clear"] });
const rows = fc.array(row, { minLength: 1, maxLength: 12 });

test("each row is shown, in the order given, with its own words", () => {
  check(
    fc.property(rows, (held) => {
      const shown = holdsOf({ held, age: 5 });
      const drawn = (/** @type {string} */ s) => s.replace(/[\s\u115f\u1160\u2800\u3164\uffa0]+/g, " ").trim();
      const plain = (r) => [r.issue, drawn(r.why), drawn(r.text), drawn(r.clear), r.cut === true];
      assert.deepEqual(shown?.rows.map(plain), held.map(plain));
      assert.equal(shown?.said, "");
    }),
    2000,
  );
});

test("blanks in a row are one, whatever is between them, and the words stay", () => {
  const blank = fc.constantFrom(" ", "\t", "\n", "\u00a0", "\u2003", "\u3000", "\u2800", "\u3164", "\u2028");
  const unseen = fc.constantFrom("", "\u200b", "\u200e", "\u2060", "\u00ad");
  const run = fc.array(fc.tuple(blank, unseen), { minLength: 1, maxLength: 40 }).map((all) => all.flat().join("") + " ");
  check(
    fc.property(run, run, (one, two) => {
      const said = one + "Two" + one + "people" + two + "#13" + two;
      const [shown] = holdsOf({ held: [{ issue: 12, why: said, text: said, clear: said }], age: 5 })?.rows ?? [];
      assert.deepEqual([shown.why, shown.text, shown.clear], Array(3).fill("Two people #13"));
    }),
    2000,
  );
  // What joins two letters, or picks how one is drawn, stays.
  const joined = "\u0645\u06cc\u200c\u062e \u26a0\ufe0f a";
  assert.equal(holdsOf({ held: null, said: joined })?.said, joined);
});

test("a list that was not read says its sentence, and rows left out are counted", () => {
  check(
    fc.property(fc.string({ minLength: 1 }).filter((s) => s.trim() !== ""), fc.array(row, { maxLength: 3 }), fc.nat({ max: 5000 }), (said, held, more) => {
      assert.equal(holdsOf({ held: null, said: "a " + said + " b" })?.said.replace(/\s/g, ""), ("a" + said + "b").replace(/[\s\u115f\u1160\u2800\u3164\uffa0]/g, ""));
      const shown = holdsOf(more ? { held, age: 5, more } : { held, age: 5 });
      if (held.length === 0 && more === 0) assert.equal(shown, null);
      else assert.equal(shown?.more, more);
    }),
    2000,
  );
});

test("an age is told above a minute", () => {
  check(
    fc.property(fc.nat({ max: 700 }), (age) => {
      assert.equal(holdsOf({ held: [{ issue: 1, why: "", text: "a", clear: "b" }], age })?.age, age > 60 ? age : 0);
    }),
    2000,
  );
});

test("what is no answer of the call has no section, and nothing throws", () => {
  check(
    fc.property(fc.anything(), (answer) => {
      const shown = holdsOf(answer);
      const held = answer !== null && typeof answer === "object" ? Reflect.get(answer, "held") : undefined;
      if (held !== null && !Array.isArray(held)) assert.equal(shown, null);
    }),
    2000,
  );
  for (const odd of [undefined, null, "a", 7, [], {}, { title: "No.", status: 403 }, { held: "a" }, { held: null }, { held: [null] }, { held: [{ issue: "7" }] }]) {
    assert.equal(holdsOf(odd), null, JSON.stringify(odd));
  }
  // A list with one row that does not read is not shown as if it were the whole one.
  const one = { issue: 1, why: "parked", text: "a", clear: "b" };
  assert.equal(holdsOf({ held: [one] })?.rows.length, 1);
  assert.equal(holdsOf({ held: [one, null] }), null);
});
