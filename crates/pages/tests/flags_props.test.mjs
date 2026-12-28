// Property tests for the pages' flags (R13): flags.pure.js over the names of
// features.pure.js and over attributes fast-check draws. Run by
// crates/pages/tests/it/islands.rs with the other model tests, or with:
//   node --test crates/pages/tests/flags_props.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";

import { FEATURE, REGISTRY } from "../assets/features.pure.js";
import { isOn } from "../assets/flags.pure.js";
import fc, { check } from "./fast_check.mjs";

const NAMES = Object.values(FEATURE);
// The five features N0 removed from the record (tehas-app/tehas-interface#103).
// They are no features now: a flag naming one is off, and every property
// below reads the same for a name that has no flag, which is all names
// while no feature is unfinished.
const GONE = ["ui-door", "ui-files", "ui-router", "ui-signin", "ui-views"];
const feature = fc.constantFrom(...NAMES, ...GONE);
const flagsOf = (on) => NAMES.map((name) => `${name}=${on.has(name) ? "on" : "off"}`).join(",");
const on = fc.subarray(NAMES).map((names) => new Set(names));
// Small numbers, where two versions often meet, and those up to the largest
// industry reads.
const U32_MAX = 4294967295;
const part = fc.oneof(fc.nat({ max: 12 }), fc.integer({ min: U32_MAX - 2, max: U32_MAX }), fc.integer({ min: 0, max: U32_MAX }));
// Names as industry's crates/wire/build.rs takes them, odd ones too.
const api = fc.constantFrom("obeya", "view-list", "a2ui", "gateway", "2fa", "a--b", "-");
const apis = fc.uniqueArray(fc.tuple(api, part, part), { selector: ([name]) => name, maxLength: 4 });
const apisOf = (list) => list.map(([name, major, minor]) => `${name}=${major}.${minor}`).join(",");

test("the constants name the registry's unfinished features, and no other", () => {
  const unfinished = REGISTRY.filter((f) => ["building", "experimental"].includes(f.state));
  assert.deepEqual(NAMES, unfinished.map((f) => f.name));
});

test("a feature that needs no API is on exactly when its flag is", () => {
  check(
    fc.property(on, feature, fc.option(apis.map(apisOf), { nil: undefined }), (set, name, served) => {
      assert.equal(isOn({ flags: flagsOf(set), apis: served }, name), set.has(name));
    }),
    500,
  );
});

test("a feature that needs an API is on only when that API is served too", () => {
  check(
    fc.property(on, feature, apis, api, part, part, (set, name, list, need, major, minor) => {
      const fits = list.some(([a, ma, mi]) => a === need && ma === major && mi >= minor);
      const data = { flags: flagsOf(set), apis: apisOf(list) };
      assert.equal(isOn(data, name, `${need}=${major}.${minor}`), set.has(name) && fits);
    }),
    500,
  );
});

test("a version with a number above a u32 neither answers nor is answered", () => {
  const all = flagsOf(new Set(NAMES));
  const above = fc.bigInt({ min: BigInt(U32_MAX) + 1n, max: 2n ** 80n });
  check(
    fc.property(feature, above, above, part, (name, one, other, small) => {
      for (const [served, needs] of [
        [`2.${one}`, `2.${other}`],
        [`2.${one}`, `2.${one}`],
        [`2.${one}`, `2.${small}`],
        [`2.${small}`, `2.${one}`],
        [`${one}.0`, `${one}.0`],
      ]) {
        assert.equal(isOn({ flags: all, apis: `obeya=${served}` }, name, `obeya=${needs}`), false, `${served} for ${needs}`);
      }
    }),
    500,
  );
});

test("a missing attribute is off", () => {
  const all = flagsOf(new Set(NAMES));
  for (const data of [undefined, null, {}, { flags: "" }, { apis: "obeya=2.0" }]) {
    for (const name of NAMES) assert.equal(isOn(data, name), false);
  }
  for (const served of [undefined, ""]) {
    for (const name of NAMES) assert.equal(isOn({ flags: all, apis: served }, name, "obeya=2.0"), false);
  }
});

// One pair that does not read, put somewhere among pairs that do.
const broken = fc.oneof(
  fc.constantFrom("", "ui-door", "=on", "ui-door=", "ui-door=ON", "ui-door=true", " ui-door=on", "ui-door=on ", "UI=on", "ui-door=on\n", "ui_x=on", "a=on=on"),
  fc.string().filter((s) => !s.split(",").every((p) => /^[a-z0-9-]+=(on|off)$/.test(p))),
);
const brokenApi = fc.constantFrom("", "obeya", "obeya=", "obeya=2", "obeya=2.0.1", "obeya=02.0", "obeya=2.x", "obeya=v2.0", "obeya =2.0", "Obeya=2.0", "ob_eya=2.0", "obeya=2.4294967296", "obeya=4294967296.0", "obeya=2.9007199254740992");
const putIn = (list, at, item) => [...list.slice(0, at), item, ...list.slice(at)].join(",");

test("an attribute that does not read is off for every feature", () => {
  const good = flagsOf(new Set(NAMES)).split(",");
  check(
    fc.property(broken, fc.nat({ max: good.length }), feature, (bad, at, name) => {
      assert.equal(isOn({ flags: putIn(good, at, bad) }, name), false);
    }),
    500,
  );
  check(
    fc.property(brokenApi, fc.nat({ max: 1 }), feature, (bad, at, name) => {
      assert.equal(isOn({ flags: good.join(","), apis: putIn(["gateway=2.0"], at, bad) }, name, "gateway=2.0"), false);
    }),
    500,
  );
});

// The feature asked about is on in every list here, so only the pair that
// does not read can turn it off.
test("one flag whose value is neither on nor off turns every feature off", () => {
  const good = "a-feature=on";
  assert.equal(isOn({ flags: good }, "a-feature"), true);
  for (const value of ["", "ON", "true", "1", "on ", "offf"]) {
    for (const flags of [`${good},other=${value}`, `other=${value},${good}`]) {
      assert.equal(isOn({ flags }, "a-feature"), false, JSON.stringify(flags));
    }
  }
});

test("a name given twice is off, whichever way it is said", () => {
  check(
    fc.property(feature, fc.constantFrom("on", "off"), (name, again) => {
      assert.equal(isOn({ flags: `${name}=on,${name}=${again}` }, name), false);
    }),
    500,
  );
});

test("a need that does not read is never answered", () => {
  const data = { flags: flagsOf(new Set(NAMES)), apis: "obeya=2.0" };
  check(
    fc.property(feature, fc.oneof(brokenApi, fc.constant("obeya=2.0,obeya=2.0")), (name, needs) => {
      assert.equal(isOn(data, name, needs), false);
    }),
    500,
  );
});
