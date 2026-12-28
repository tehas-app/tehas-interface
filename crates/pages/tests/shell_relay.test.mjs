// The shell's relay of a framed annex view, checked in Node with no
// document: a stand-in fetch for the landing site's relay route, a
// stand-in element for <tehas-plugin-view>, and the relay contract of the
// factory's host/docs/frontend.md ("The annex relay"). Run by
// tests/it/islands.rs, or with:
// node --test crates/pages/tests/shell_relay.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";

import { RELOAD_EVENT, checkedPath, endOf, install, relayOf, sseReader } from "../assets/shell-relay.wire.js";

// A stand-in for the landing site: each call is kept, and `answer` gives
// the Response for it.
function fakeFetch(answer) {
  const calls = [];
  const fetch = async (url, opts = {}) => {
    const call = { url, method: opts.method, headers: { ...(opts.headers || {}) }, body: opts.body, credentials: opts.credentials, signal: opts.signal, redirect: opts.redirect };
    calls.push(call);
    return answer(call);
  };
  return { fetch, calls };
}

const json = (status, body, headers = {}) =>
  new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json", ...headers } });
const said = (status, why) =>
  new Response(JSON.stringify({ title: why, status }), { status, headers: { "content-type": "application/problem+json", "x-industry-relay": why } });

// A stream answer whose body the test writes, chunk by chunk.
function streamed(status = 200, headers = { "content-type": "text/event-stream" }) {
  let ctl;
  const body = new ReadableStream({ start: (c) => (ctl = c) });
  const enc = new TextEncoder();
  return {
    response: new Response(body, { status, headers }),
    send: (text) => ctl.enqueue(enc.encode(text)),
    close: () => ctl.close(),
    fail: () => ctl.error(new Error("cut")),
  };
}

const tick = () => new Promise((r) => setTimeout(r, 0));

function sink() {
  const events = [];
  const ends = [];
  return { events, ends, event: (name, data) => events.push([name, data]), end: (why) => ends.push(why) };
}

test("a request goes to the annex's relay route with no credential of its own, and its answer is the status and body", async () => {
  const f = fakeFetch(() => json(200, { board: [1, 2] }));
  const relay = relayOf("obeya", f.fetch);
  const reply = await relay.request({ method: "GET", path: "f/acme-web/board?since=3", framed: "2.0.0" });
  assert.deepEqual(reply, { status: 200, body: { board: [1, 2] } });
  assert.equal(f.calls.length, 1);
  const c = f.calls[0];
  assert.equal(c.url, "/relay/obeya/f/acme-web/board?since=3");
  assert.equal(c.method, "GET");
  assert.equal(c.credentials, "same-origin");
  assert.equal(c.redirect, "error");
  // The relay's own header goes on every call: a page of another site
  // cannot send it without a preflight, and a plain http browser sends no
  // Sec-Fetch-Site or Origin on a read.
  assert.deepEqual(c.headers, { accept: "application/json", "x-industry-relay": "call", "x-industry-framed": "2.0.0" });
  assert.equal(c.body, undefined);
});

test("each call names the factory its view was opened for, and none where it was opened for none", async () => {
  const f = fakeFetch(() => json(200, {}));
  const make = (attrs) => ({ getAttribute: (n) => attrs[n] ?? null, relay: null });
  const views = [make({ "data-annex": "obeya", part: "acme" }), make({ "data-annex": "obeya" }), make({ "data-annex": "obeya", part: "" })];
  await install({ querySelectorAll: () => views }, { fetch: f.fetch, defined: async () => {} });
  for (const view of views) {
    await view.relay.request({ method: "GET", path: "x", framed: null });
    await view.relay.request({ method: "POST", path: "x", framed: null });
    view.relay.subscribe({ path: "x", framed: null }, sink());
    await tick();
  }
  const named = f.calls.map((c) => c.headers["x-industry-factory"]);
  assert.deepEqual(named, ["acme", "acme", "acme", ...Array(6).fill(undefined)]);
});

test("a write goes as a POST that names its method, with its body as JSON", async () => {
  const f = fakeFetch(() => json(201, { id: 7 }));
  const relay = relayOf("obeya", f.fetch);
  for (const method of ["POST", "PUT", "PATCH", "DELETE"]) {
    const reply = await relay.request({ method, path: "f/1/drafts", body: { title: "A" }, framed: null });
    assert.deepEqual(reply, { status: 201, body: { id: 7 } });
  }
  assert.deepEqual(
    f.calls.map((c) => [c.method, c.headers["x-industry-method"], c.headers["content-type"], c.body]),
    [
      ["POST", "POST", "application/json", '{"title":"A"}'],
      ["POST", "PUT", "application/json", '{"title":"A"}'],
      ["POST", "PATCH", "application/json", '{"title":"A"}'],
      ["POST", "DELETE", "application/json", '{"title":"A"}'],
    ],
  );
  // A null framed version sends no header for it.
  assert.ok(f.calls.every((c) => !("x-industry-framed" in c.headers)));
  // A write with no body sends none.
  await relay.request({ method: "DELETE", path: "f/1/drafts/2", framed: null });
  const last = f.calls.at(-1);
  assert.equal(last.body, undefined);
  assert.equal(last.headers["content-type"], undefined);
});

test("a body goes as JSON writes it, up to the server's sixteen mebibytes, and a larger one is not sent", async () => {
  const f = fakeFetch(() => json(200, {}));
  const words = [];
  const relay = relayOf("obeya", f.fetch, (w) => words.push(w));
  // A text cut in the middle of an emoji.
  await relay.request({ method: "POST", path: "x", body: "ok \ud83d", framed: null });
  assert.equal(f.calls[0].body, '"ok \\ud83d"');
  // By its bytes and not its letters: two each, and the two quotes.
  const most = 16 * 1024 * 1024;
  for (const [body, why] of [["é".repeat(most / 2 - 1), undefined], ["é".repeat(most / 2), "refused"]]) {
    const before = f.calls.length;
    const got = await relay.request({ method: "POST", path: "x", body, framed: null });
    assert.equal(got.why, why);
    assert.equal(f.calls.length - before, why ? 0 : 1);
  }
  assert.ok(words.every((w) => w === ""));
});

test("the annex's own refusal is a response; an answer that is not JSON is its text, and an empty one null", async () => {
  let next = () => json(403, { title: "Not yours." });
  const relay = relayOf("obeya", fakeFetch((c) => next(c)).fetch);
  assert.deepEqual(await relay.request({ method: "GET", path: "x", framed: null }), { status: 403, body: { title: "Not yours." } });
  next = () => new Response("plain words", { status: 200, headers: { "content-type": "text/plain" } });
  assert.deepEqual(await relay.request({ method: "GET", path: "x", framed: null }), { status: 200, body: "plain words" });
  next = () => new Response(null, { status: 204 });
  assert.deepEqual(await relay.request({ method: "GET", path: "x", framed: null }), { status: 204, body: null });
});

test("the relay's own outcomes end the call by their word: refused, down, reload, failed", async () => {
  for (const why of ["refused", "down", "reload", "failed"]) {
    const relay = relayOf("obeya", fakeFetch(() => said(why === "reload" ? 409 : 502, why)).fetch);
    assert.deepEqual(await relay.request({ method: "GET", path: "f/1/board", framed: "2.0.0" }), { why });
  }
  // A word outside the end's grammar is failed, never passed on.
  const odd = relayOf("obeya", fakeFetch(() => said(502, "Not A Word")).fetch);
  assert.deepEqual(await odd.request({ method: "GET", path: "x", framed: null }), { why: "failed" });
  // A fetch that throws is the annex not reachable.
  const thrown = relayOf("obeya", async () => {
    throw new TypeError("network");
  });
  assert.deepEqual(await thrown.request({ method: "GET", path: "x", framed: null }), { why: "down" });
});

test("a path the relay must refuse after one decode never reaches the network", async () => {
  const f = fakeFetch(() => json(200, {}));
  const relay = relayOf("obeya", f.fetch);
  for (const path of [
    "",
    "/f/1",
    "//other.example/x",
    "../x",
    "f/../x",
    "f/..;a/x",
    "f/./x",
    "f/%2e%2e/x",
    "f/%2E/x",
    "f/.%2e/x",
    "f\\x",
    "f/%5cx",
    "f:x",
    "f/%3ax",
    "https://evil.example/x",
    "f/%00x",
    "f/%0ax",
    "f/x\u0007",
    "f/%c2%85x",
    "f/%zz",
    "f/%e0%80",
  ]) {
    assert.deepEqual(await relay.request({ method: "GET", path, framed: null }), { why: "refused" }, path);
    const s = sink();
    relay.subscribe({ path, framed: null }, s);
    await tick();
    assert.deepEqual(s.ends, ["refused"], path);
  }
  assert.equal(f.calls.length, 0);
  // A colon or an encoded slash in the query is the query's.
  for (const path of ["f/1/board?at=10:30", "f/1/board?p=a%2Fb", "f/1/x.json"]) {
    assert.equal(checkedPath(path), path);
  }
  // A framed version outside its grammar, a method the relay does not
  // send and a body that is not JSON data are refused alike.
  assert.deepEqual(await relay.request({ method: "GET", path: "x", framed: "../1" }), { why: "refused" });
  assert.deepEqual(await relay.request({ method: "TRACE", path: "x", framed: null }), { why: "refused" });
  assert.deepEqual(await relay.request({ method: "POST", path: "x", body: 1n, framed: null }), { why: "refused" });
  // So is a body that JSON writes as nothing, and a read that has a body.
  assert.deepEqual(await relay.request({ method: "POST", path: "x", body: undefined, framed: null }), { why: "refused" });
  assert.deepEqual(await relay.request({ method: "GET", path: "x", body: { a: 1 }, framed: null }), { why: "refused" });
  assert.equal(f.calls.length, 0);
});

test("the path check holds for every string: what it takes decodes once to a plain relative path", () => {
  // A pinned, seeded generator over the characters that matter, so the
  // run is the same on every machine. Departure from R13
  // (docs/architecture.md): 4000 cases on every run, no larger release run.
  let seed = 2586;
  const rnd = (n) => {
    seed = (seed * 1103515245 + 12345) % 2147483648;
    return seed % n;
  };
  const parts = ["a", "Z", "0", "/", ".", "..", "%2e", "%2E", "%2f", "%5c", "%3a", "%00", "%0a", "%7f", "%c2%85", "%25", ":", "\\", "?", ";", "-", "_", "~", "%41", "é", " ", "#"];
  for (let i = 0; i < 4000; i++) {
    let p = "";
    const n = 1 + rnd(9);
    for (let j = 0; j < n; j++) p += parts[rnd(parts.length)];
    const got = checkedPath(p);
    if (got === null) continue;
    assert.equal(got, p);
    const q = p.indexOf("?");
    const head = q < 0 ? p : p.slice(0, q);
    const decoded = decodeURIComponent(head);
    assert.ok(!decoded.startsWith("/"), p);
    assert.ok(!/[\\:]/.test(decoded), p);
    assert.ok(!/[\u0000-\u001f\u007f-\u009f]/.test(decodeURIComponent(p)), p);
    for (const seg of decoded.split("/")) {
      const name = seg.split(";")[0];
      assert.ok(name !== "." && name !== "..", p);
    }
  }
});

test("a subscribe opens the annex's stream and passes each event, then one end", async () => {
  const s0 = streamed();
  const f = fakeFetch(() => s0.response);
  const relay = relayOf("obeya", f.fetch);
  const s = sink();
  const stop = relay.subscribe({ path: "f/1/live", framed: "2.0.0" }, s);
  assert.equal(typeof stop, "function");
  await tick();
  const c = f.calls[0];
  assert.equal(c.url, "/relay/obeya/f/1/live");
  assert.equal(c.method, "GET");
  assert.equal(c.credentials, "same-origin");
  assert.deepEqual(c.headers, { accept: "text/event-stream", "x-industry-relay": "call", "x-industry-framed": "2.0.0" });
  s0.send("event: board\ndata: {\"n\":1}\n\n: keep\n\nda");
  s0.send("ta: two\ndata: lines\n\nevent: x.y\r\ndata:\r\n\r\n");
  s0.close();
  for (let i = 0; i < 10; i++) await tick();
  assert.deepEqual(s.events, [
    ["board", '{"n":1}'],
    ["message", "two\nlines"],
    ["x.y", ""],
  ]);
  assert.deepEqual(s.ends, ["lost"]);
});

test("a subscribe ends by the relay's word, by the annex's refusal, and down when it cannot be reached", async () => {
  const cases = [
    [() => said(409, "reload"), "reload"],
    [() => said(401, "refused"), "refused"],
    [() => said(502, "down"), "down"],
    [() => json(403, { title: "no" }), "refused"],
    [() => json(404, { title: "no" }), "refused"],
    [() => json(503, { title: "no" }), "down"],
    [() => json(200, { not: "a stream" }), "failed"],
    // A success that is not 200, or a redirect, is no stream either.
    [() => new Response(null, { status: 204 }), "failed"],
    [() => json(299, {}), "failed"],
    [() => new Response(null, { status: 304 }), "failed"],
    [async () => {
      throw new TypeError("network");
    }, "down"],
  ];
  for (const [answer, why] of cases) {
    const s = sink();
    relayOf("obeya", fakeFetch(answer).fetch).subscribe({ path: "f/1/live", framed: null }, s);
    for (let i = 0; i < 5; i++) await tick();
    assert.deepEqual(s.ends, [why], why);
    assert.deepEqual(s.events, []);
  }
  assert.equal(endOf(401), "refused");
  assert.equal(endOf(500), "down");
  assert.equal(endOf(204), "failed");
  assert.equal(endOf(302), "failed");
});

test("a stream that breaks is lost; a stop aborts the fetch and ends nothing more", async () => {
  const s1 = streamed();
  const broke = sink();
  relayOf("obeya", fakeFetch(() => s1.response).fetch).subscribe({ path: "f/1/live", framed: null }, broke);
  await tick();
  s1.send("data: one\n\n");
  s1.fail();
  for (let i = 0; i < 10; i++) await tick();
  assert.deepEqual(broke.events, [["message", "one"]]);
  assert.deepEqual(broke.ends, ["lost"]);

  const s2 = streamed();
  const f = fakeFetch(() => s2.response);
  const kept = sink();
  const stop = relayOf("obeya", f.fetch).subscribe({ path: "f/1/live", framed: null }, kept);
  await tick();
  stop();
  assert.equal(f.calls[0].signal.aborted, true);
  s2.send("data: late\n\n");
  for (let i = 0; i < 10; i++) await tick();
  assert.deepEqual(kept.events, []);
  assert.deepEqual(kept.ends, []);
});

test("the event reader keeps names, ids and comments to the stream's rules", () => {
  const got = [];
  const read = sseReader((name, data) => got.push([name, data]));
  read("id: 4\nevent: a\ndata: x\n");
  read("\nretry: 10\n\nevent: only-a-name\n\ndata: y\n\n");
  assert.deepEqual(got, [
    ["a", "x"],
    ["message", "y"],
  ]);
});

test("install hands each framed annex view a relay and nothing else: no session, no key, no cookie", async () => {
  const f = fakeFetch(() => json(200, { ok: true }));
  // Stand-ins for the elements as the page holds them, with the
  // attributes the shell sets.
  const make = (attrs) => ({
    attrs,
    getAttribute: (n) => (n in attrs ? attrs[n] : null),
    relay: null,
  });
  const room = make({ name: "room", src: "https://obeya-view.example.org/plugin/room/dist/view/index.html", "data-annex": "obeya", view: "room", theme: "beesknees26", locale: "en" });
  const bad = make({ name: "x", src: "https://x", "data-annex": "Not An Annex" });
  const none = make({ name: "y", src: "https://y" });
  const doc = { querySelectorAll: (sel) => (sel === "tehas-plugin-view" ? [room, bad, none] : []) };
  await install(doc, { fetch: f.fetch, defined: async () => {} });
  assert.equal(bad.relay, null);
  assert.equal(none.relay, null);
  assert.deepEqual(Object.keys(room.relay).sort(), ["request", "subscribe"]);
  assert.ok(Object.values(room.relay).every((v) => typeof v === "function"));
  // What the page gives the element holds no credential, and neither do
  // the attributes it set.
  const handed = JSON.stringify({ attrs: room.attrs, relay: Object.keys(room.relay) });
  for (const secret of ["session", "key", "cookie", "token", "authorization"]) {
    assert.ok(!handed.toLowerCase().includes(secret), secret);
  }
  await room.relay.request({ method: "GET", path: "f/1/board", framed: null });
  const sent = f.calls[0];
  assert.equal(sent.url, "/relay/obeya/f/1/board");
  // The browser sends the person's cookie on its own, same origin only;
  // the relay names no credential of its own.
  assert.equal(sent.credentials, "same-origin");
  for (const h of Object.keys(sent.headers)) {
    assert.ok(!/session|key|cookie|authorization/i.test(h), h);
  }
  assert.equal(sent.headers["x-industry-relay"], "call");
});

// A stand-in for a page with one framed view of `annex` at `src`: the
// element's reload press as tehas v2.1.0 makes it (a cancelable event that
// bubbles to the page; uncancelled, the frame is built again at the `src`
// the element has), and a page load that draws the `src` the server names
// now.
function pageWith(annex, src, servedNow) {
  const listeners = [];
  const el = {
    attrs: { "data-annex": annex, src },
    getAttribute: (n) => el.attrs[n] ?? null,
    relay: null,
    framed: [src],
  };
  const doc = {
    querySelectorAll: (sel) => (sel === "tehas-plugin-view" ? [el] : []),
    addEventListener: (type, fn) => listeners.push([type, fn]),
  };
  const loads = [];
  const reload = () => {
    loads.push(servedNow);
    el.attrs.src = servedNow;
    el.framed.push(servedNow);
  };
  const press = () => {
    let cancelled = false;
    const e = { type: RELOAD_EVENT, target: el, preventDefault: () => (cancelled = true) };
    for (const [type, fn] of listeners) if (type === RELOAD_EVENT) fn(e);
    if (!cancelled) el.framed.push(el.attrs.src);
    return cancelled;
  };
  return { el, doc, loads, reload, press };
}

test("a reload press reaches the version served now, not the one the view was framed from", async () => {
  const old = "https://obeya-view.example.org/_v/0123456789abcdef/plugin/room/dist/view/index.html";
  const now = "https://obeya-view.example.org/_v/fedcba9876543210/plugin/room/dist/view/index.html";
  // Without the relay's hand, the element frames the old version again.
  const bare = pageWith("obeya", old, now);
  assert.equal(bare.press(), false);
  assert.deepEqual(bare.el.framed, [old, old]);
  // With it, the press loads the page again, which frames the new version.
  const p = pageWith("obeya", old, now);
  const f = fakeFetch(() => json(200, {}));
  await install(p.doc, { fetch: f.fetch, defined: async () => {}, reload: p.reload });
  assert.equal(p.press(), true);
  assert.deepEqual(p.loads, [now]);
  assert.deepEqual(p.el.framed, [old, now]);
  assert.equal(f.calls.length, 0);
});

test("a reload press of a view that names no annex is left to the element", async () => {
  const src = "https://x.example.org/_v/1/plugin/x/dist/view/index.html";
  for (const annex of [null, "Not An Annex"]) {
    const p = pageWith(annex, src, "https://x.example.org/_v/2/plugin/x/dist/view/index.html");
    await install(p.doc, { fetch: fakeFetch(() => json(200, {})).fetch, defined: async () => {}, reload: p.reload });
    assert.equal(p.press(), false);
    assert.deepEqual(p.loads, []);
  }
});

// A page with two framed views, `a` and `b`, as the page's own script fits it
// out, its line, and a clock that the test moves. `answer` is the server's.
let loads = 0;
async function page(t, answer) {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const keep = [globalThis.document, globalThis.customElements, globalThis.fetch];
  t.after(() => ([globalThis.document, globalThis.customElements, globalThis.fetch] = keep));
  const line = { hidden: true, textContent: "" };
  const views = [1, 2].map(() => ({ getAttribute: (n) => (n === "data-annex" ? "green" : null), relay: null }));
  globalThis.document = {
    querySelector: (s) => (s === ".shell-said" ? line : null),
    querySelectorAll: () => views,
    addEventListener: () => {},
  };
  globalThis.customElements = { whenDefined: async () => {} };
  globalThis.fetch = async (url, init) => answer(url, init);
  loads += 1;
  await import("../assets/shell-relay.wire.js?page=" + loads);
  await settle();
  const [a, b] = views.map((v) => v.relay);
  return { a, b, line, wait: (ms) => t.mock.timers.tick(ms) };
}

const settle = async () => {
  for (let i = 0; i < 10; i++) await new Promise((r) => setImmediate(r));
};
const STALE = "A view on this page gets no more updates, so what it shows may be out of date. Load the page again.";

test("a read has a minute, and a write as long as its body may take", async (t) => {
  const silent = (_, init) => new Promise((_ok, no) => init.signal.addEventListener("abort", () => no(new Error("aborted"))));
  const { a, line, wait } = await page(t, silent);
  for (const [call, ms] of [
    [{ method: "GET", path: "x", framed: null }, 70000],
    [{ method: "POST", path: "x", framed: null }, 70000],
    [{ method: "POST", path: "x", body: { a: 1 }, framed: null }, 690000],
  ]) {
    let reply = null;
    void a.request(call).then((r) => (reply = r));
    await settle();
    wait(ms - 1);
    await settle();
    assert.equal(reply, null, call.method);
    wait(1);
    await settle();
    assert.deepEqual(reply, { why: "down" });
  }
  assert.equal(line.textContent, "No answer came, so it is not known whether this was done.");
});

// A server of streams: `open` has what the test writes to each that began.
function streams() {
  const open = [];
  const answer = () => {
    const s = streamed();
    open.push(s);
    return s.response;
  };
  const watch = async (relay, path) => {
    const s = sink();
    const stop = relay.subscribe({ path, framed: null }, s);
    await settle();
    return { ...s, stop, wire: open.at(-1) };
  };
  return { answer, watch };
}

test("a stream that began and is lost is said on the page after five seconds, until its path is open again", async (t) => {
  const { answer, watch } = streams();
  const { a, line, wait } = await page(t, answer);
  // It breaks, or the server closes it: `lost` both.
  for (const how of ["fail", "close"]) {
    const s = await watch(a, "live");
    assert.ok(line.hidden);
    s.wire[how]();
    await settle();
    assert.deepEqual(s.ends, ["lost"]);
    wait(4999);
    assert.ok(line.hidden);
    wait(1);
    assert.deepEqual([line.textContent, line.hidden], [STALE, false]);
    const again = await watch(a, "live");
    assert.deepEqual([line.textContent, line.hidden], ["", true]);
    again.stop();
  }
});

test("a lost stream whose path the view opens within five seconds is not said, and the time counts anew", async (t) => {
  const { answer, watch } = streams();
  const { a, line, wait } = await page(t, answer);
  const s = await watch(a, "live");
  s.wire.close();
  await settle();
  wait(4000);
  const again = await watch(a, "live");
  wait(60000);
  assert.ok(line.hidden);
  again.wire.close();
  await settle();
  wait(4999);
  assert.ok(line.hidden);
  wait(1);
  assert.equal(line.textContent, STALE);
});

test("a stream that the element ends for an event too large for a view is said on the page", async (t) => {
  let wire;
  const { a, line, wait } = await page(t, () => (wire = streamed()).response);
  const s = sink();
  // As the element does: it takes no such event, and stops the stream.
  const event = (name, data) => (data.length > 5 ? stop() : s.event(name, data));
  const stop = a.subscribe({ path: "live", framed: null }, { ...s, event });
  await settle();
  wire.send("data: small\n\n");
  await settle();
  wait(60000);
  assert.deepEqual([s.events, line.hidden], [[["message", "small"]], true]);
  wire.send("data: larger\n\ndata: more\n\n");
  await settle();
  assert.deepEqual([s.events.length, s.ends], [1, []]);
  wait(5000);
  assert.equal(line.textContent, STALE);
});

test("nothing is said of a stream that the view stops after an event it took", async (t) => {
  const { answer, watch } = streams();
  const { a, line, wait } = await page(t, answer);
  const s = await watch(a, "live");
  s.wire.send("data: one\n\n");
  await settle();
  assert.equal(s.events.length, 1);
  s.stop();
  wait(60000);
  assert.ok(line.hidden);
});

test("a try that opens nothing leaves the time and the words as they are", async (t) => {
  const { answer, watch } = streams();
  let up = true;
  const { a, line, wait } = await page(t, () => (up ? answer() : said(503, "down")));
  const s = await watch(a, "live");
  s.wire.close();
  await settle();
  up = false;
  wait(3000);
  assert.deepEqual((await watch(a, "live")).ends, ["down"]);
  wait(2000);
  assert.equal(line.textContent, STALE);
  await watch(a, "live");
  assert.equal(line.textContent, STALE);
});

test("nothing is said of a stream the view stopped, before or after it began, or of one that never began", async (t) => {
  const { answer, watch } = streams();
  let next = answer;
  const { a, line, wait } = await page(t, () => next());
  const s = await watch(a, "live");
  s.stop();
  await settle();
  assert.deepEqual(s.ends, []);
  // Stopped while its answer is on the way, and that comes all the same.
  let come;
  next = () => new Promise((r) => (come = () => r(answer())));
  const late = a.subscribe({ path: "late", framed: null }, sink());
  await settle();
  late();
  come();
  await settle();
  for (const never of [() => said(503, "down"), () => said(404, "refused"), () => json(200, {}), () => Promise.reject(new TypeError("network"))]) {
    next = never;
    assert.equal((await watch(a, "live")).ends.length, 1);
  }
  wait(60000);
  assert.ok(line.hidden && line.textContent === "");
  // The one that was stopped on its way is not counted as open.
  next = answer;
  const again = await watch(a, "late");
  again.wire.close();
  await settle();
  wait(5000);
  assert.equal(line.textContent, STALE);
});

test("of two streams at once each is counted: by its path, and by its view", async (t) => {
  const { answer, watch } = streams();
  const { a, b, line, wait } = await page(t, answer);
  const one = await watch(a, "one");
  const two = await watch(a, "two");
  const other = await watch(b, "one");
  for (const s of [one, two]) s.wire.close();
  await settle();
  wait(5000);
  assert.equal(line.textContent, STALE, "it is said once");
  await watch(a, "one");
  assert.equal(line.textContent, STALE, "the other path is not open");
  // The other view's stream on that path is not this view's.
  await watch(b, "two");
  assert.equal(line.textContent, STALE);
  await watch(a, "two");
  assert.ok(line.hidden);
  other.wire.close();
  await settle();
  wait(5000);
  assert.equal(line.textContent, STALE, "the first view has this path open, the other has not");
  await watch(b, "one");
  assert.ok(line.hidden);
});

test("a view with two streams on one path gets its updates while one of them is open", async (t) => {
  const { answer, watch } = streams();
  const { a, line, wait } = await page(t, answer);
  const first = await watch(a, "live");
  const second = await watch(a, "live");
  first.wire.close();
  await settle();
  wait(60000);
  assert.ok(line.hidden);
  second.wire.close();
  await settle();
  wait(5000);
  assert.equal(line.textContent, STALE);
});

test("the words on a stream and those on writes stand beside each other, and none takes another away", async (t) => {
  const { answer, watch } = streams();
  let post;
  const { a, b, line, wait } = await page(t, (_, init) => (init.method === "GET" ? answer() : post()));
  const write = async (with_) => {
    post = with_;
    await b.request({ method: "POST", path: "x", framed: null });
  };
  const lose = async () => {
    const s = await watch(a, "live");
    s.wire.close();
    await settle();
    wait(5000);
  };
  await lose();
  // A write that is done says "", and leaves the stream's words.
  await write(() => json(200, {}));
  assert.equal(line.textContent, STALE);
  await write(() => said(409, "refused"));
  assert.equal(line.textContent, "refused " + STALE);
  await write(() => json(200, {}));
  assert.equal(line.textContent, STALE);
  await write(() => said(429, "refused"));
  assert.equal(line.textContent, "refused " + STALE);
  await write(() => said(504, "down"));
  assert.equal(line.textContent, "down " + STALE);
  await write(() => json(200, {}));
  assert.equal(line.textContent, "down " + STALE);
  // The stream's words go and come, and the write's stay.
  const again = await watch(a, "live");
  assert.deepEqual([line.textContent, line.hidden], ["down", false]);
  again.stop();
  await lose();
  assert.equal(line.textContent, "down " + STALE);
});

test("a view's read names the person, and only the server's own word is of somebody else", async (t) => {
  let answer;
  const asked = [];
  const { a } = await page(t, async (_, init) => (asked.push(init.headers), answer));
  const plain = globalThis.document.querySelector;
  globalThis.document.querySelector = (s) => (s === "[data-login]" ? { dataset: { login: "person-1" } } : plain(s));
  const keep = [globalThis.location, globalThis.sessionStorage];
  t.after(() => ([globalThis.location, globalThis.sessionStorage] = keep));
  let loaded = 0;
  globalThis.location = { reload: () => (loaded += 1) };
  globalThis.sessionStorage = { getItem: () => null, setItem() {}, removeItem() {} };
  const said = (word, other) => new Response(JSON.stringify({ title: "Taken." }), { status: 409, headers: { ...(word && { "x-industry-relay": word }), ...(other && { "x-industry-other-person": "true" }) } });
  for (const [word, reply, end, loads, other = false] of [
    [null, { status: 409, body: { title: "Taken." } }, "refused", 0],
    ["reload", { why: "reload" }, "reload", 0],
    ["refused", { why: "refused" }, "refused", 0],
    ["refused", { why: "refused" }, "refused", 2, true],
  ]) {
    loaded = 0;
    answer = said(word, other);
    assert.deepEqual(await a.request({ method: "GET", path: "x", framed: null }), reply);
    answer = said(word, other);
    const ends = [];
    a.subscribe({ path: "x", framed: null }, { event() {}, end: (why) => ends.push(why) });
    await settle();
    assert.deepEqual(ends, [end]);
    assert.equal(loaded, loads, String(word));
  }
  assert.ok(asked.length === 8 && asked.every((h) => h["x-industry-login"] === "person-1"));
});
