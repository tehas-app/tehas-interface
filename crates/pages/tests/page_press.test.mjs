// The one way a press leaves a page (assets/page-press.wire.js), and the framed
// view's press, which leaves by it too, checked in Node: a stand-in document, a
// server that compares the page's person with the session's as the program and
// industry do, and an annex behind it. Run by tests/it/islands.rs, or with:
// node --test crates/pages/tests/page_press.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";

const SENTENCE = (who) => "You are signed in as " + who + " now, so nothing was posted. Load the page again to go on as " + who + ".";

// A page drawn for `login`: what the scripts ask of it, and what they put on it.
function drawnFor(login) {
  const lines = [];
  const bar = { dataset: login === null ? {} : { login }, after: (e) => lines.push(e) };
  const element = { getAttribute: (k) => (k === "data-annex" ? "green" : null), relay: null };
  globalThis.document = {
    body: { prepend: (e) => lines.push(e) },
    querySelector: (sel) => {
      if (sel === "[data-login]") return login === null ? null : bar;
      if (sel === ".shell-bar") return bar;
      return sel === ".shell-said" ? (lines[0] ?? null) : null;
    },
    querySelectorAll: () => [element],
    addEventListener: () => {},
    createElement: () => ({ hidden: false, textContent: "", setAttribute() {} }),
  };
  return { lines, element };
}

// The server with the session of `who`: what it did, and each request's named
// person. Its 409 is the relay's own under /relay/.
function server(who) {
  const done = [];
  const named = [];
  globalThis.fetch = async (url, init = {}) => {
    const login = new Headers(init.headers).get("x-industry-login");
    named.push(login);
    if ((init.method ?? "GET") !== "GET" && login !== null && login.toLowerCase() !== who.toLowerCase()) {
      const relay = url.startsWith("/relay/") ? { "x-industry-relay": "refused" } : {};
      return new Response(JSON.stringify({ title: SENTENCE(who), status: 409 }), { status: 409, headers: relay });
    }
    done.push((init.method ?? "GET") + " " + url);
    return new Response("{}", { status: 200 });
  };
  return { done, named };
}

const { press, send, pageLogin } = await import("../assets/page-press.wire.js");

test("press and send name the page's person beside the caller's headers, and a read names nobody", async () => {
  drawnFor("person-1");
  const s = server("person-1");
  const seen = [];
  const inner = globalThis.fetch;
  globalThis.fetch = (url, init) => (seen.push({ ...init.headers }), inner(url, init));
  assert.equal(pageLogin(), "person-1");
  await press("/a", { headers: { "X-Viewer": "w1" }, body: "{}" });
  await press("/b", { headers: () => ({ "X-Viewer": "w2" }) });
  await send("/c", { method: "POST", headers: { "Content-Type": "application/json" } });
  await send("/d");
  await send("/e", { method: "GET", headers: { accept: "x" } });
  assert.deepEqual(seen, [
    { "X-Viewer": "w1", "x-industry-login": "person-1" },
    { "X-Viewer": "w2", "x-industry-login": "person-1" },
    { "Content-Type": "application/json", "x-industry-login": "person-1" },
    {},
    { accept: "x" },
  ]);
  assert.equal(s.done.length, 5);
});

test("a page drawn for nobody names nobody", async () => {
  for (const login of [null, ""]) {
    drawnFor(login);
    const s = server("person-2");
    await press("/a", {});
    await send("/b", { method: "DELETE" });
    assert.deepEqual(s.named, [null, null]);
    assert.equal(s.done.length, 2);
  }
});

let loads = 0;
// The relay as a page loads it: its script runs by itself.
async function framed(login) {
  const page = drawnFor(login);
  globalThis.customElements = { whenDefined: async () => {} };
  loads += 1;
  await import("../assets/shell-relay.wire.js?load=" + loads);
  delete globalThis.customElements;
  await new Promise((r) => setTimeout(r, 0));
  return { ...page, relay: page.element.relay };
}

test("a framed view's write for another person reaches no annex; the view hears refused and the page says why", async () => {
  const { lines, relay, element } = await framed("person-1");
  const s = server("person-2");
  for (const method of ["POST", "PUT", "PATCH", "DELETE"]) {
    const reply = await relay.request({ method, path: "f/acme/drafts", body: { title: "A" }, framed: null });
    // Word for word: the view learns neither login, nor the sentence.
    assert.deepEqual(reply, { why: "refused" });
  }
  assert.deepEqual(s.named, ["person-1", "person-1", "person-1", "person-1"]);
  assert.deepEqual(s.done, [], "the annex was asked");
  assert.equal(lines.length, 1);
  assert.equal(lines[0].textContent, SENTENCE("person-2"));
  assert.equal(lines[0].hidden, false);
  // What the element holds of the page is the relay's two functions.
  assert.deepEqual(Object.keys(element).sort(), ["getAttribute", "relay"]);
  assert.deepEqual(Object.keys(relay).sort(), ["request", "subscribe"]);

  // A read is compared with nobody and leaves the line; the next write that is
  // taken takes it away.
  server("person-1");
  await relay.request({ method: "GET", path: "f/acme/board", framed: null });
  assert.equal(lines[0].hidden, false);
  await relay.request({ method: "POST", path: "f/acme/drafts", framed: null });
  assert.equal(lines[0].hidden, true);
  assert.equal(lines[0].textContent, "");
});

test("a framed view's write in the page's own name, in any case, or for nobody goes to the annex", async () => {
  for (const [login, who] of [["person-1", "Person-1"], [null, "person-2"]]) {
    const { lines, relay } = await framed(login);
    const s = server(who);
    assert.deepEqual(await relay.request({ method: "POST", path: "f/acme/drafts", framed: null }), { status: 200, body: {} });
    assert.deepEqual(s.done, ["POST /relay/green/f/acme/drafts"]);
    assert.equal(lines.length, 0);
  }
});

test("only the relay's own 409 is said on the page, and one without words has the page's", async () => {
  const { lines, relay } = await framed("person-1");
  const answers = [
    // The annex's own conflict is the view's to read.
    [409, {}, '{"title":"Taken."}', { status: 409, body: { title: "Taken." } }],
    [502, { "x-industry-relay": "down" }, '{"title":"Down."}', { why: "down" }],
    [400, { "x-industry-relay": "refused" }, '{"title":"Not plain."}', { why: "refused" }],
  ];
  for (const [status, headers, body, want] of answers) {
    globalThis.fetch = async () => new Response(body, { status, headers });
    assert.deepEqual(await relay.request({ method: "POST", path: "x", framed: null }), want);
    assert.equal(lines.length, 0);
  }
  globalThis.fetch = async () => new Response("no words", { status: 409, headers: { "x-industry-relay": "refused" } });
  assert.deepEqual(await relay.request({ method: "POST", path: "x", framed: null }), { why: "refused" });
  assert.equal(lines[0].textContent, "The press was refused, so nothing was posted.");
});
