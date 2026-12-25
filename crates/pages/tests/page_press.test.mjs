// The one way a press leaves a page (assets/page-press.wire.js), and the framed
// view's press, which leaves by it too, checked in Node: a stand-in document, a
// server that compares the page's person with the session's as the program and
// industry do, and an annex behind it. Run by tests/it/islands.rs, or with:
// node --test crates/pages/tests/page_press.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";

const SENTENCE = (who) => "You are signed in as " + who + " now, so nothing was posted. Load the page again to go on as " + who + ".";

// A page drawn for `login`: what the scripts ask of it.
function drawnFor(login, run) {
  const bar = { dataset: login === null ? {} : { login } };
  const marked = run === undefined ? null : { dataset: { run } };
  const line = { hidden: true, textContent: "" };
  const element = { getAttribute: (k) => (k === "data-annex" ? "green" : null), relay: null };
  globalThis.document = {
    querySelector: (sel) => (sel === ".shell-said" ? line : sel === "[data-run]" ? marked : sel === "[data-login]" && login !== null ? bar : null),
    querySelectorAll: () => [element],
    addEventListener: () => {},
  };
  return { line, element };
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
      relay["x-industry-other-person"] = "true";
      return new Response(JSON.stringify({ title: SENTENCE(who), status: 409 }), { status: 409, headers: relay });
    }
    done.push((init.method ?? "GET") + " " + url);
    return new Response("{}", { status: 200 });
  };
  return { done, named };
}

const { press, send, pageLogin } = await import("../assets/page-press.wire.js");

test("press and send name the page's person beside the caller's headers, with a read too", async () => {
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
    { "x-industry-login": "person-1" },
    { accept: "x", "x-industry-login": "person-1" },
  ]);
  assert.equal(s.done.length, 5);
});

test("a press and a read name the account too where the page knows its number", async () => {
  drawnFor("person-1");
  const look = globalThis.document.querySelector;
  globalThis.document.querySelector = (q) => (q === "[data-account]" ? { dataset: { account: "4711" } } : look(q));
  server("person-1");
  const seen = [];
  const inner = globalThis.fetch;
  globalThis.fetch = (url, init) => (seen.push({ ...init?.headers }), inner(url, init));
  await press("/a");
  await send("/c", { method: "POST" });
  await send("/d");
  const named = { "x-industry-login": "person-1", "x-industry-account": "4711" };
  assert.deepEqual(seen, [named, named, named]);
});

test("the kit's press is given up after its time, or by the caller's own signal", async () => {
  drawnFor("person-1");
  const timeout = AbortSignal.timeout;
  const waits = [];
  AbortSignal.timeout = (ms) => (waits.push(ms), AbortSignal.abort(new Error("late")));
  globalThis.fetch = async (url, init) => {
    init.signal.throwIfAborted();
    return new Response("{}");
  };
  try {
    await assert.rejects(press("/a", { body: "{}" }), /late/);
    assert.deepEqual(waits, [160000]);
    await press("/a", { signal: new AbortController().signal });
  } finally {
    AbortSignal.timeout = timeout;
  }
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

test("each press of a page with the program's mark has an id of its own, and a read has none", async () => {
  drawnFor("person-1", "00ff00ff00ff00ff");
  const ids = [];
  globalThis.fetch = async (url, init = {}) => (ids.push(new Headers(init.headers).get("x-industry-press")), new Response("{}"));
  await press("/a", { body: "{}" });
  await press("/a", { body: "{}" });
  await send("/a", { method: "POST" });
  await send("/a", { method: "DELETE" });
  for (const id of ids) assert.match(id, /^00ff00ff00ff00ff-[0-9a-f]{32}$/);
  assert.equal(new Set(ids).size, 4);
  await send("/a");
  await send("/a", { method: "GET" });
  drawnFor("person-1");
  await press("/a", {});
  drawnFor("person-1", "");
  await send("/a", { method: "POST" });
  assert.deepEqual(ids.slice(4), [null, null, null, null]);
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
  const { line, relay, element } = await framed("person-1");
  const s = server("person-2");
  for (const method of ["POST", "PUT", "PATCH", "DELETE"]) {
    const reply = await relay.request({ method, path: "f/acme/drafts", body: { title: "A" }, framed: null });
    // Word for word: the view learns neither login, nor the sentence.
    assert.deepEqual(reply, { why: "refused" });
  }
  assert.deepEqual(s.named, ["person-1", "person-1", "person-1", "person-1"]);
  assert.deepEqual(s.done, [], "the annex was asked");
  assert.equal(line.textContent, SENTENCE("person-2"));
  assert.equal(line.hidden, false);
  // What the element holds of the page is the relay's two functions.
  assert.deepEqual(Object.keys(element).sort(), ["getAttribute", "relay"]);
  assert.deepEqual(Object.keys(relay).sort(), ["request", "subscribe"]);

  // A read is compared with nobody and leaves the line; the next write that is
  // taken takes it away.
  server("person-1");
  await relay.request({ method: "GET", path: "f/acme/board", framed: null });
  assert.equal(line.hidden, false);
  await relay.request({ method: "POST", path: "f/acme/drafts", framed: null });
  assert.equal(line.hidden, true);
  assert.equal(line.textContent, "");
});

test("a framed view's write in the page's own name, in other letters too, or for nobody goes to the annex", async () => {
  for (const [login, who] of [["person-1", "Person-1"], [null, "person-2"]]) {
    const { line, relay } = await framed(login);
    const s = server(who);
    assert.deepEqual(await relay.request({ method: "POST", path: "f/acme/drafts", framed: null }), { status: 200, body: {} });
    assert.deepEqual(s.done, ["POST /relay/green/f/acme/drafts"]);
    assert.ok(line.hidden && line.textContent === "");
  }
});

test("only the relay's own 409 and a write that may have been done are said on the page", async () => {
  const { line, relay } = await framed("person-1");
  const answers = [
    [409, { "x-industry-relay": "reload" }, '{"title":"Not this version."}', { why: "reload" }],
    // The annex's own conflict is the view's to read.
    [409, {}, '{"title":"Taken."}', { status: 409, body: { title: "Taken." } }],
    [503, { "x-industry-relay": "down" }, '{"title":"Down."}', { why: "down" }],
    [504, {}, '{"title":"The annex\'s own."}', { status: 504, body: { title: "The annex's own." } }],
    [400, { "x-industry-relay": "refused" }, '{"title":"Not plain."}', { why: "refused" }],
  ];
  for (const [status, headers, body, want] of answers) {
    globalThis.fetch = async () => new Response(body, { status, headers });
    assert.deepEqual(await relay.request({ method: "POST", path: "x", framed: null }), want);
    assert.ok(line.hidden && line.textContent === "");
  }
  globalThis.fetch = async () => new Response("no words", { status: 409, headers: { "x-industry-relay": "refused" } });
  assert.deepEqual(await relay.request({ method: "POST", path: "x", framed: null }), { why: "refused" });
  assert.equal(line.textContent, "The press was refused, so nothing was posted.");
  // No answer came, by the server's clock, by the page's own or by a broken
  // network. A read is only asked again, so nothing is said of one.
  const down = { "x-industry-relay": "down" };
  const unknown = "No answer came, so it is not known whether this was done.";
  for (const [answer, want, why = "down"] of [
    [() => new Response('{"title":"Not known."}', { status: 504, headers: down }), "Not known."],
    [() => new Response('{"title":"Not known."}', { status: 502, headers: down }), "Not known."],
    [() => new Response("no words", { status: 504, headers: down }), unknown],
    // The annex had the call, and what it answered does not go on.
    [() => new Response('{"title":"Too large."}', { status: 502, headers: { "x-industry-relay": "failed" } }), "Too large.", "failed"],
    [() => { throw new TypeError("network"); }, unknown],
  ]) {
    // Each on a page of its own, where nothing is said yet.
    for (const method of ["GET", "POST"]) {
      const { line, relay } = await framed("person-1");
      globalThis.fetch = async () => answer();
      assert.deepEqual(await relay.request({ method, path: "x", framed: null }), { why });
      assert.equal(line.textContent, method === "GET" ? "" : want);
    }
  }
});

test("the line on a write that may have been done stays, however a later write ends, of this view or another", async () => {
  const { line, relay } = await framed("person-1");
  const unknown = "No answer came, so it is not known whether this was done.";
  const post = () => relay.request({ method: "POST", path: "x", framed: null });
  globalThis.fetch = async () => { throw new TypeError("network"); };
  await post();
  assert.equal(line.textContent, unknown);
  server("person-1");
  assert.equal((await post()).status, 200);
  assert.equal(line.textContent, unknown);
  // Another sentence stands behind it, and goes with the next write.
  server("person-2");
  await post();
  assert.equal(line.textContent, unknown + " " + SENTENCE("person-2"));
  server("person-1");
  await post();
  assert.ok(line.textContent === unknown && !line.hidden);
});
