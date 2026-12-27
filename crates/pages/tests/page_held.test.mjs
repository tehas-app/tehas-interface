// A page that the browser held for back and forward shows nothing and is loaded
// anew; one that comes or goes in the common way is left alone. A page that is shown
// or gets the focus asks whose it is now. Run by tests/it/islands.rs, or with:
// node --test crates/pages/tests/page_held.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";

const heard = {};
let loads = 0;
const root = { hidden: false };
const kept = new Map();
globalThis.sessionStorage = { getItem: (k) => kept.get(k) ?? null, setItem: (k, v) => kept.set(k, v), removeItem: (k) => kept.delete(k) };
const drawn = { "[data-login]": { dataset: { login: "person-1" } }, "[data-account]": { dataset: { account: "4711" } } };
globalThis.window = { addEventListener: (name, fn) => (heard[name] = fn) };
let shown = null;
const made = () => ({ setAttribute() {}, append(...parts) { this.said = parts.map((p) => p.textContent ?? p).join(""); } });
globalThis.document = { hidden: false, documentElement: root, createElement: made, body: { replaceChildren: (p) => (shown = p.said) }, querySelector: (q) => drawn[q] ?? null, addEventListener: (name, fn) => (heard[name] = fn) };
globalThis.location = { pathname: "/room", search: "", reload: () => (loads += 1) };
// This page is one that the question at the focus loaded anew.
const who = JSON.stringify({ "x-industry-login": "person-1", "x-industry-account": "4711" });
kept.set("industry-page:anew", JSON.stringify({ by: "/favicon.svg", who }));
// It has opened after loads that counted.
kept.set("industry-page:again", "2 1");
const atFirst = [];
globalThis.fetch = async (url, init) => (atFirst.push([url, init.headers]), new Response(""));
// The page's clock, which a test moves on by itself.
let at = 0;
performance.now = () => at;
const passes = () => (at += 5000);
await import("../assets/page-held.js");
// The server's 409 for somebody else, and one that only looks like it.
const OTHER = { "x-industry-other-person": "true" };
const says = (status, headers = status === 409 ? OTHER : {}) => new Response("", { status, headers });

test("a page that the question loaded anew asks at once whether it is right now", () => {
  assert.deepEqual(atFirst, [["/favicon.svg", JSON.parse(who)]]);
  assert.equal(kept.size, 0);
});

test("a held page is hidden and loaded anew", () => {
  loads = 0;
  heard.pageshow({ persisted: false });
  heard.pagehide({ persisted: false });
  assert.deepEqual([root.hidden, loads], [false, 0]);
  heard.pagehide({ persisted: true });
  assert.deepEqual([root.hidden, loads], [true, 0]);
  heard.pageshow({ persisted: true });
  assert.deepEqual([root.hidden, loads], [true, 1]);
});

test("an open page asks whose it is when it is shown, and is loaded anew for another", async () => {
  const waits = [];
  const real = globalThis.setTimeout;
  globalThis.setTimeout = (fn, ms) => waits.push([fn, ms]);
  try {
    for (const way of ["focus", "visibilitychange"]) {
      for (const [status, want, again] of [[200, 0, 0], [404, 0, 0], [409, 1, 0], [503, 0, 1], [null, 0, 1]]) {
        const asked = [];
        loads = 0;
        kept.clear();
        waits.length = 0;
        globalThis.fetch = async (url, init) => {
          asked.push([url, init.headers, init.cache]);
          if (status === null) throw new TypeError("Failed to fetch");
          return says(status);
        };
        passes();
        await heard[way]();
        const named = { "x-industry-login": "person-1", "x-industry-account": "4711" };
        assert.deepEqual(asked, [["/favicon.svg", named, "no-store"]]);
        assert.deepEqual([loads, waits.length], [want, again], way + " " + status);
        if (again) await waits[0][0]();
        assert.equal(asked.length, 1 + again);
      }
    }
    // Hidden, it asks nothing. Shown while it asks, it asks once more.
    let asked = 0;
    let answer = () => {};
    globalThis.fetch = () => ((asked += 1), new Promise((r) => (answer = () => r(new Response("")))));
    document.hidden = true;
    await heard.visibilitychange();
    assert.equal(asked, 0);
    document.hidden = false;
    passes();
    const first = heard.focus();
    heard.visibilitychange();
    assert.equal(asked, 1);
    answer();
    await new Promise((r) => real(r, 5));
    assert.equal(asked, 2);
    answer();
    await first;
    assert.equal(asked, 2);
  } finally {
    globalThis.setTimeout = real;
  }
});

test("a 409 without the server's own word loads nothing", async () => {
  loads = 0;
  for (const headers of [{}, { "x-industry-relay": "refused" }, { "x-industry-other-person": "" }]) {
    let asked = 0;
    globalThis.fetch = async () => ((asked += 1), says(409, headers));
    await heard["industry-page:whose"]();
    assert.deepEqual([asked, loads, shown], [1, 0, null]);
  }
});

test("a stream's refusal and the focus together make one question, and one load", async () => {
  loads = 0;
  kept.clear();
  let asked = 0;
  let answer = () => {};
  globalThis.fetch = () => ((asked += 1), new Promise((r) => (answer = () => r(says(409)))));
  const first = heard["industry-page:whose"]();
  heard.focus();
  heard.visibilitychange();
  answer();
  await first;
  await new Promise((r) => setTimeout(r, 5));
  assert.deepEqual([asked, loads], [1, 1]);
});

test("the focus, here or in a frame, asks once in some seconds", async () => {
  const real = [globalThis.setTimeout, globalThis.clearTimeout];
  const waits = new Map();
  let made = 0;
  globalThis.setTimeout = (fn, ms) => (waits.set((made += 1), [fn, ms]), made);
  globalThis.clearTimeout = (id) => waits.delete(id);
  let asked = 0;
  loads = 0;
  kept.clear();
  globalThis.fetch = async () => ((asked += 1), says(200));
  try {
    passes();
    // The focus goes to another window, and to a part of the page.
    for (const active of [null, { localName: "body" }]) {
      document.activeElement = active;
      await heard.blur();
    }
    assert.deepEqual([asked, waits.size], [0, 0]);
    document.activeElement = { localName: "iframe" };
    for (const [first, others] of [["blur", ["focus", "blur", "focus"]], ["focus", ["blur", "focus", "blur"]]]) {
      asked = 0;
      passes();
      await heard[first]();
      assert.deepEqual([asked, waits.size], [1, 0], first);
      // One more is put off, and those after it go with that one.
      let rest = 5000;
      for (const way of others) {
        at += 1000;
        rest -= 1000;
        await heard[way]();
        assert.deepEqual([asked, [...waits.values()].map(([, ms]) => ms)], [1, [rest]], way);
      }
      at += rest;
      const [[id, [fn]]] = waits;
      waits.delete(id);
      await fn();
      assert.deepEqual([asked, waits.size], [2, 0]);
    }
    // One that is put off while the page asks is asked when that was right, and not
    // when it was for somebody else. With a try after a failure it is one.
    for (const [status, left] of [[200, 1], [409, 0], [503, 1]]) {
      passes();
      let answer = () => {};
      globalThis.fetch = () => new Promise((r) => (answer = () => r(says(status))));
      const first = heard.focus();
      heard.blur();
      answer();
      await first;
      assert.equal(waits.size, left, String(status));
      waits.clear();
    }
    assert.equal(loads, 1);
  } finally {
    [globalThis.setTimeout, globalThis.clearTimeout] = real;
    document.activeElement = null;
  }
});

test("while the server is down one try waits, however often the page is looked at", async () => {
  const real = [globalThis.setTimeout, globalThis.clearTimeout];
  const waits = new Map();
  let made = 0;
  let asked = 0;
  globalThis.setTimeout = (fn) => (waits.set((made += 1), fn), made);
  globalThis.clearTimeout = (id) => waits.delete(id);
  try {
    globalThis.fetch = async () => {
      asked += 1;
      if (asked % 2) throw new TypeError("Failed to fetch");
      return new Response("", { status: 503 });
    };
    for (let n = 0; n < 4; n += 1) {
      passes();
      await heard.focus();
      assert.equal(waits.size, 1);
      // Sooner than that it is put off, and still one waits.
      await heard.focus();
      assert.equal(waits.size, 1);
      await heard.visibilitychange();
      assert.equal(waits.size, 1);
      const [[id, fn]] = waits;
      waits.delete(id);
      await fn();
      assert.equal(waits.size, 1);
    }
    assert.equal(asked, 12);
    globalThis.fetch = async () => new Response("");
    passes();
    await heard.focus();
    assert.equal(waits.size, 0);
  } finally {
    [globalThis.setTimeout, globalThis.clearTimeout] = real;
  }
});

test("a page is loaded anew for each true change, and once where a load does not help", async () => {
  const MARK = "industry-page:anew";
  let page = 0;
  // The page that a load brings, for `account`.
  const comes = async (account) => {
    drawn["[data-account]"].dataset.account = account;
    page += 1;
    loads = 0;
    shown = null;
    const w = await import("../assets/page-press.wire.js?load=" + page);
    // The page took the mark out as it began.
    assert.equal(kept.size, 0);
    return w;
  };
  const answers = (status) => (globalThis.fetch = async () => says(status));
  kept.clear();
  answers(409);
  for (const account of ["4711", "4712", "4711", "4712"]) {
    const w = await comes(account);
    await w.ask("/x?a=1");
    assert.deepEqual([loads, shown], [1, null], account);
    assert.deepEqual(JSON.parse(kept.get(MARK)), { by: "/x", who: JSON.stringify({ "x-industry-login": "person-1", "x-industry-account": account }) });
  }
  // The load brought the same person, and the server says the same: one sentence, and
  // nothing is asked any more.
  let w = await comes("4712");
  await w.ask("/other");
  assert.deepEqual([loads, kept.size, shown], [0, 0, "You are signed in to another account now. Load the page again to go on."]);
  globalThis.fetch = () => assert.fail("it asks on");
  void w.ask("/x");
  // A failed try is no good answer, and a good one of something else neither.
  answers(409);
  w = await comes("4711");
  await w.ask("/x");
  w = await comes("4711");
  for (const [url, status] of [["/x", 503], ["/other", 200]]) {
    answers(status);
    await w.ask(url);
  }
  answers(409);
  await w.ask("/x");
  assert.deepEqual([loads, shown !== null], [0, true]);
  // After a good one it is another change.
  w = await comes("4711");
  await w.ask("/x");
  w = await comes("4711");
  answers(200);
  await w.ask("/x");
  answers(409);
  await w.ask("/x");
  assert.deepEqual([loads, shown], [1, null]);
  // A tab that keeps nothing shows the sentence, and a page of nobody goes on.
  const storage = globalThis.sessionStorage;
  kept.clear();
  globalThis.sessionStorage = undefined;
  w = await comes("4711");
  await w.ask("/x");
  assert.deepEqual([loads, shown !== null], [0, true]);
  globalThis.sessionStorage = storage;
  drawn["[data-login]"].dataset.login = "";
  w = await comes("");
  await w.ask("/x");
  assert.deepEqual([loads, shown], [0, null]);
  drawn["[data-login]"].dataset.login = "person-1";
});
