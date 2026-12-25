// A stream that is refused before the script is there by which a page asks whose it is
// (assets/page-held.js): the page asks once that script begins. Run by
// tests/it/islands.rs, or with: node --test crates/pages/tests/page_asked_early.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";

test("a stream refused before the page can hear it has the page ask as soon as it can", async () => {
  const heard = {};
  const asked = [];
  let loads = 0;
  const add = (name, fn) => (heard[name] = fn);
  const page = { "[data-login]": { dataset: { login: "person-1" } } };
  globalThis.sessionStorage = { getItem: () => null, setItem() {}, removeItem() {} };
  globalThis.window = { addEventListener: add, dispatchEvent: (e) => heard[e.type]?.() };
  globalThis.document = { hidden: false, querySelector: (q) => page[q] ?? null, addEventListener: add };
  globalThis.location = { reload: () => (loads += 1) };
  globalThis.fetch = async (url, init) => (asked.push([url, init.headers["x-industry-login"]]), new Response("", { status: 409, headers: { "x-industry-other-person": "true" } }));
  const { askWhose } = await import("../assets/page-press.wire.js");
  askWhose();
  assert.equal(asked.length, 0);
  await import("../assets/page-held.js");
  await new Promise((r) => setTimeout(r, 5));
  assert.deepEqual([asked, loads], [[["/favicon.svg", "person-1"]], 1]);
});
