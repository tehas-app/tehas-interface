// The page of what is still being checked loads itself again a few times, only while
// it is looked at, and then rests. Run by tests/it/islands.rs, or with:
// node --test crates/pages/tests/page_again.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const SCRIPT = readFileSync(new URL("../assets/page-again.js", import.meta.url), "utf8");
const KEY = "industry-page:again";
const TRIES = "What your account may do is still being checked. This page tries again by itself.";
const RESTS = "What your account may do is still being checked. This page has stopped trying by itself. Reload it to try again.";

let kept = new Map();
let at = 0;
let wall = 1000000;
let timers = [];
let loads = 0;
let page;
let runs = 0;
const passes = (ms) => {
  at += ms;
  wall += ms;
  for (const one of timers.filter((t) => t.due <= at)) {
    timers = timers.filter((t) => t !== one);
    one.fn();
  }
};
Date.now = () => wall;
performance.now = () => at;
let kind = "navigate";
performance.getEntriesByType = () => [{ type: kind }];
globalThis.setTimeout = (fn, ms) => (timers.push({ fn, due: at + ms }), timers.at(-1));
globalThis.clearTimeout = (one) => (timers = timers.filter((t) => t !== one));
const tab = { getItem: (k) => kept.get(k) ?? null, setItem: (k, v) => kept.set(k, v), removeItem: (k) => kept.delete(k) };
globalThis.location = { reload: () => (loads += 1) };

/** A load of the page. @returns what it shows */
async function comes({ hidden = false, tells = true, storage = tab, by = "navigate" } = {}) {
  timers = [];
  loads = 0;
  kind = by;
  const heard = {};
  page = { textContent: "as it came", heard };
  if (storage) globalThis.sessionStorage = storage;
  else Object.defineProperty(globalThis, "sessionStorage", { configurable: true, get() { throw new DOMException("no", "SecurityError"); } });
  globalThis.navigation = { addEventListener: (name, fn) => (heard[name] = fn) };
  globalThis.window = tells ? { navigation } : {};
  globalThis.document = { hidden, querySelector: () => page, addEventListener: (name, fn) => (heard[name] = fn) };
  // Each load runs the script anew, which a module by one address does not.
  await import("data:text/javascript," + encodeURIComponent(SCRIPT + "// " + (runs += 1)));
  if (!storage) Object.defineProperty(globalThis, "sessionStorage", { configurable: true, writable: true, value: tab });
  return page;
}
function shown(hidden) {
  document.hidden = hidden;
  page.heard.visibilitychange();
}
const chance = (n) => (Math.random = () => n);

test("it loads itself after a pause that grows, four times, and rests", async () => {
  for (const by of [0, 0.999]) {
    kept.clear();
    chance(by);
    for (const pause of [3000, 6000, 12000, 24000]) {
      assert.equal((await comes()).textContent, TRIES);
      assert.equal(kept.size, 0);
      const wait = pause * (1 + by / 2);
      passes(wait - 1);
      assert.equal(loads, 0, `${pause}`);
      passes(1);
      assert.equal(loads, 1, `${pause}`);
      passes(100000);
      assert.equal(loads, 1, "one load for each page");
      wall -= 100000;
    }
    assert.equal((await comes()).textContent, RESTS);
    passes(1000000);
    assert.deepEqual([loads, timers.length, kept.size], [0, 0, 0]);
  }
});

test("what the tab keeps is one number and its time", async () => {
  kept.clear();
  chance(0);
  await comes();
  passes(3000);
  assert.deepEqual([...kept.keys()], [KEY]);
  assert.equal(kept.get(KEY), `1 ${wall}`);
});

test("a load by the person begins anew", async () => {
  kept.clear();
  chance(0);
  for (const pause of [3000, 6000, 12000, 24000]) {
    await comes();
    passes(pause);
  }
  assert.equal((await comes()).textContent, RESTS);
  assert.equal((await comes({ by: "reload" })).textContent, TRIES);
  passes(3000);
  assert.equal(loads, 1);
});

test("a number that is old, of a time to come or no number is none", async () => {
  chance(0);
  const at = (ms, tries = 4) => `${tries} ${wall + ms}`;
  for (const [mark, words] of [[at(-119999), RESTS], [at(-120000), TRIES], [at(1), TRIES], [at(0, "x"), TRIES], [at(0, 1.5), TRIES], [at(0, -1), TRIES], ["4", TRIES], ["", TRIES]]) {
    kept.set(KEY, mark);
    assert.equal((await comes()).textContent, words, mark);
  }
});

test("a hidden page asks nothing, and one that was due goes when it is shown", async () => {
  kept.clear();
  chance(0);
  await comes({ hidden: true });
  passes(60000);
  assert.deepEqual([loads, timers.length], [0, 0]);
  shown(false);
  assert.equal(loads, 1);
  kept.clear();
  await comes();
  passes(1000);
  shown(true);
  assert.equal(timers.length, 0);
  passes(1000);
  shown(false);
  passes(999);
  assert.equal(loads, 0);
  passes(1);
  assert.equal(loads, 1);
  shown(true);
  shown(false);
  assert.equal(loads, 1);
});

test("a load that is stopped leaves words that say so", async () => {
  chance(0);
  for (const tells of [true, false]) {
    kept.clear();
    await comes({ tells });
    passes(3000);
    assert.deepEqual([loads, page.textContent], [1, TRIES]);
    if (tells) {
      passes(100000);
      assert.equal(page.textContent, TRIES, "a slow answer is no stopped load");
      page.heard.navigateerror();
    } else {
      passes(29999);
      assert.equal(page.textContent, TRIES);
      passes(1);
    }
    assert.equal(page.textContent, RESTS);
    passes(1000000);
    shown(true);
    shown(false);
    assert.deepEqual([loads, page.textContent], [1, RESTS]);
  }
});

test("a tab with too little room for the number is a full one", async () => {
  chance(0);
  const now = wall;
  // The last time that a date can have: no number with its time is longer.
  wall = 8640000000000000 - 100000;
  const longest = `4 ${wall}`.length;
  for (let room = 0; room < longest; room += 1) {
    kept.clear();
    const small = { ...tab, setItem(k, v) {
      if (v.length > room) throw new DOMException("full", "QuotaExceededError");
      kept.set(k, v);
    } };
    assert.equal((await comes({ storage: small })).textContent, TRIES);
    passes(3000);
    assert.equal(loads, 1);
    assert.equal((await comes({ storage: small, by: "reload" })).textContent, RESTS, `room for ${room}`);
    wall -= 3000;
  }
  wall = now;
  globalThis.sessionStorage = tab;
});

test("where the tab is full it tries once", async () => {
  chance(0);
  const full = { ...tab, setItem: () => { throw new DOMException("full", "QuotaExceededError"); } };
  for (const left of [null, "1 " + wall]) {
    kept.clear();
    if (left) kept.set(KEY, left);
    assert.equal((await comes({ storage: full })).textContent, TRIES);
    passes(3000);
    assert.equal(loads, 1);
    assert.equal((await comes({ storage: full, by: "reload" })).textContent, RESTS);
    passes(1000000);
    assert.equal(loads, 0);
  }
  globalThis.sessionStorage = tab;
});

test("where the tab keeps nothing it tries once", async () => {
  chance(0);
  assert.equal((await comes({ storage: null })).textContent, TRIES);
  Object.defineProperty(globalThis, "sessionStorage", { configurable: true, get() { throw new DOMException("no", "SecurityError"); } });
  passes(3000);
  assert.equal(loads, 1);
  Object.defineProperty(globalThis, "sessionStorage", { configurable: true, writable: true, value: tab });
  assert.equal((await comes({ storage: null, by: "reload" })).textContent, RESTS);
  passes(1000000);
  assert.equal(loads, 0);
});
