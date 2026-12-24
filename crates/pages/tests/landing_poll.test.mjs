// The landing page script's poll, checked in Node against a stand-in document
// and server: the token panel is swapped in whatever else the answer holds.
// Run by tests/it/islands.rs, or with:
// node --test crates/pages/tests/landing_poll.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";

// A stand-in element, which keeps in `drawn` each markup the script draws in
// it: the one text it is given, as the script sets no other here.
function element() {
  const drawn = [];
  const parts = {
    drawn,
    hidden: true,
    addEventListener() {},
    contains: () => false,
    querySelector: () => null,
    querySelectorAll: () => [],
  };
  return new Proxy(parts, {
    set(on, name, value) {
      if (typeof value === "string") {
        drawn.push(value);
      }
      return Reflect.set(on, name, value);
    },
  });
}

let cases = 0;

// Load the script fresh, answer its polls with `answer`, and let one poll
// pass. Gives back the page's elements and every id the script asked for.
async function polled(answer) {
  cases += 1;
  const parts = { usage: element(), "usage-body": element(), "usage-offline": element() };
  parts["usage-offline"].textContent = "This page cannot reach the server.";
  const asked = [];
  let poll;
  // The live stream is asked for and not answered here (landing.test.html).
  globalThis.setTimeout = () => 0;
  globalThis.window = {};
  globalThis.location = { pathname: "/factory/acme-web" };
  globalThis.document = {
    activeElement: null,
    addEventListener() {},
    querySelector: () => null,
    // The kit's Solid makes one as it loads.
    createElement: () => ({ content: {} }),
    getElementById(id) {
      asked.push(id);
      return parts[id] ?? null;
    },
  };
  globalThis.fetch = async (at) => {
    asked.push(at);
    if (at.endsWith("/live")) return new Promise(() => {});
    return { ok: true, json: async () => answer };
  };
  globalThis.setInterval = (redraw) => {
    poll = redraw;
  };
  await import(new URL("../assets/landing.js?case=" + cases, import.meta.url).href);
  await poll();
  return { parts, asked };
}

for (const [name, answer] of [
  ["with no achievements key", { panel: "the next panel" }],
  ["with the achievements key of an older industry", { panel: "the next panel", achievements: "<p>cards</p>" }],
]) {
  test("a poll swaps the token panel in, " + name, async () => {
    const { parts, asked } = await polled(answer);
    assert.deepEqual(parts["usage-body"].drawn, ["the next panel"]);
    assert.equal(parts["usage-offline"].textContent, "");
    assert.ok(asked.includes("/factory/acme-web/usage.json"));
    assert.ok(asked.includes("/factory/acme-web/live"));
    assert.ok(!asked.includes("achievements"));
  });
}

test("an answer with no panel leaves the last one up and says so", async () => {
  const { parts } = await polled({ achievements: "<p>cards</p>" });
  assert.deepEqual(parts["usage-body"].drawn, []);
  assert.equal(parts["usage-offline"].hidden, false);
  assert.equal(parts["usage-offline"].textContent, "This page cannot reach the server.");
});
