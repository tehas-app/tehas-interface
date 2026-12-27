// The milestones page script, checked in Node against a stand-in document
// and server, as kit_page.js checks the kit. The one question it holds: a
// failed answer always says why the page is empty, in the answer's own
// words. Run by tests/it/islands.rs, or with:
// node --test crates/pages/tests/milestones_page.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";

// A stand-in element: text, class, kids, and the few queries the page makes.
function node() {
  const n = {
    className: "",
    textContent: "",
    hidden: true, // the note starts hidden, as it does in milestones.html
    attrs: {},
    kids: [],
    toggled: [],
    heard: {},
    setAttribute(k, v) {
      this.attrs[k] = v;
    },
    removeAttribute(k) {
      delete this.attrs[k];
    },
    addEventListener(name, heard) {
      this.heard[name] = heard;
    },
    append(...k) {
      this.kids.push(...k);
    },
    replaceChildren(...k) {
      this.kids = [...k];
    },
    querySelector() {
      return node();
    },
    get children() {
      return this.kids;
    },
  };
  n.classList = {
    toggle(name, on) {
      n.toggled.push(name + "=" + on);
    },
  };
  return n;
}

let cases = 0;

// Load the page fresh (its script runs on load), answer its one read with
// `answer`, and give back the note the page says its reasons in. `more` holds
// elements a case wants to read, by the query the page finds each with.
async function opened(answer, more = {}) {
  cases += 1;
  const note = node();
  const main = node();
  main.dataset = { factory: "acme-web", tickets: "", frame: "" };
  const parts = { "main.milestones": main, "#ms-target": node(), ...more };
  globalThis.document = {
    body: { dataset: { adapter: "Forge" } },
    querySelector: (sel) => (sel === "[data-login]" ? { dataset: { login: "person-1" } } : (parts[sel] ?? node())),
    getElementById: (id) => (id === "ms-note" ? note : node()),
    createElement: () => node(),
    createTextNode: (text) => ({ text }),
  };
  globalThis.fetch = async () => ({ json: async () => answer });
  globalThis.setInterval = () => 0;
  await import(new URL("../assets/milestones.js?case=" + cases, import.meta.url).href);
  // The load is async and unawaited by the script; let it settle.
  await new Promise((r) => setTimeout(r, 0));
  return note;
}

test("a refusal is said by its title (#2839)", async () => {
  const note = await opened({
    type: "urn:tehas:industry:sign-in",
    title: "sign in first",
    status: 401,
  });
  assert.equal(note.hidden, false, "the page says nothing");
  assert.equal(note.textContent, "sign in first");
  assert.deepEqual(note.toggled, ["bad=true"]);
});

test("a refusal with no title is said by its status", async () => {
  const note = await opened({ type: "urn:tehas:industry:not-found", status: 404 });
  assert.equal(note.textContent, "The server answered 404.");
});

test("the older error field is still said", async () => {
  const note = await opened({ error: "GitHub has not been read yet" });
  assert.equal(note.hidden, false, "the page says nothing");
  assert.equal(note.textContent, "GitHub has not been read yet");
});

// A good view with nothing in it, and the fields of `more` in place.
function view(more = {}) {
  return {
    repo: "acme/tehas",
    target: null,
    pending: null,
    latest: "2.1.0",
    hand: false,
    own_releases: false,
    buttons: {},
    patch_holds: [],
    current: null,
    next: null,
    later: [],
    backlog: null,
    epics: [],
    ...more,
  };
}

// Every element under `n`, in the order drawn.
function under(n) {
  return (n.kids || []).flatMap((k) => [k, ...under(k)]);
}

test("a good view still draws, and the note stays hidden", async () => {
  const note = await opened({ view: view() });
  assert.equal(note.hidden, true, "a good view said something");
});

test("milestones kept by hand are said to be on the adapter, by its label", async () => {
  const pad = node();
  await opened({ view: view({ hand: true }) }, { "#ms-later .pad": pad });
  const said = under(pad).map((n) => n.textContent);
  assert.ok(said.includes("A person keeps these milestones by hand, on Forge."), said.join("|"));
});

test("a drop asks first, and says where the milestone is closed by the label", async () => {
  const pad = node();
  const asked = [];
  globalThis.confirm = (text) => {
    asked.push(text);
    return false;
  };
  const empty = { number: 4, title: "2.3", open_issues: 0, closed_issues: 0, epics: [] };
  await opened({ view: view({ later: [empty] }) }, { "#ms-later .pad": pad });
  const drop = under(pad).find((n) => n.textContent === "Drop it");
  assert.ok(drop, "no button to drop an empty milestone");
  const posts = [];
  globalThis.document.querySelectorAll = () => [];
  globalThis.fetch = async (url, init = {}) => {
    if (init.method === "POST") posts.push(init.body);
    return { ok: true, status: 200, json: async () => ({ said: "Dropped." }) };
  };
  drop.heard.click();
  assert.deepEqual(asked, ["Drop 2.3? It is closed on Forge."]);
  assert.deepEqual(posts, [], "it dropped with no yes");
  globalThis.confirm = () => true;
  drop.heard.click();
  assert.deepEqual(posts, [JSON.stringify({ action: "drop", milestone: 4 })]);
});

// A press answered 409, as one is once another person has signed in to the
// browser: its sentence stays, past the read that follows and past a release
// that waits, and so does the milestone the person had picked.
test("a refused press names the page's person, says why and keeps what was picked", async () => {
  const why = "You are signed in as person-2 now, so nothing was posted. Load the page again to go on as person-2.";
  const pad = node();
  const at = (number, title) => ({ number, title, open_issues: 1, closed_issues: 0, epics: [] });
  const shown = view({
    next: at(5, "2.4"),
    later: [at(6, "2.5")],
    epics: [{ number: 12, title: "Maps" }],
    pending: { version: "2.3.0", pull: 7, pressed_by: "person-3" },
  });
  const note = await opened({ view: shown }, { "#ms-epics .pad": pad });
  assert.match(note.textContent, /^Release 2.3.0 waits/);
  const pick = () => under(pad).find((n) => n.className === "ms-pick");
  const button = () => under(pad).find((n) => n.textContent === "Pull in");
  pick().value = "6";
  pick().heard.change();
  globalThis.document.querySelectorAll = () => [button()];
  const posts = [];
  let refuse = true;
  globalThis.fetch = async (url, init = {}) => {
    if (init.method !== "POST") return { json: async () => ({ view: shown }) };
    posts.push({ url, headers: init.headers, body: init.body });
    return refuse ? { ok: false, status: 409, json: async () => ({ title: why, status: 409 }) } : { ok: true, status: 200, json: async () => ({ said: "Moved." }) };
  };
  const pressed = async () => {
    button().heard.click();
    for (let i = 0; i < 5; i++) await new Promise((r) => setTimeout(r, 0));
  };
  await pressed();
  assert.equal(posts.length, 1, "it pressed again by itself");
  assert.equal(posts[0].headers["x-industry-login"], "person-1");
  assert.equal(note.textContent, why);
  assert.equal(pick().value, "6", "the pick is gone");
  refuse = false;
  await pressed();
  assert.equal(posts[1].body, JSON.stringify({ action: "pull", epic: 12, into: { milestone: 6 } }));
  assert.match(note.textContent, /^Release 2.3.0 waits/);
});

// The page with both releases to press, over a server that answers each press
// with the next of `answers` and each read with what `shown` is then. A press
// that has no answer is an Error.
async function pressing(answers) {
  const [current, next] = [node(), node()];
  const at = (number, title) => ({ number, title, open_issues: 0, closed_issues: 1, epics: [] });
  const page = { shown: view({ current: at(1, "0.10"), next: at(2, "0.11"), buttons: { patch: "0.10.4", minor: "0.11.0" } }) };
  const parts = (pad) => ({ querySelector: (sel) => (sel === ".pad" ? pad : node()) });
  const note = await opened({ view: page.shown });
  const old = globalThis.document.getElementById;
  const byId = { "ms-current": parts(current), "ms-next": parts(next), "ms-note": note };
  globalThis.document.getElementById = (id) => byId[id] ?? old(id);
  globalThis.document.querySelectorAll = () => [];
  globalThis.confirm = () => true;
  const posts = [];
  let read = null;
  globalThis.setInterval = (load) => ((read = load), 0);
  globalThis.fetch = async (url, init = {}) => {
    if (init.method !== "POST") {
      if (page.shown instanceof Error) throw page.shown;
      return { json: async () => ({ view: page.shown }) };
    }
    posts.push(JSON.parse(init.body));
    const answer = answers.shift();
    if (answer instanceof Error) throw answer;
    const { status, body } = answer;
    return { ok: status < 300, status, json: async () => JSON.parse(body) };
  };
  cases += 1;
  await import(new URL("../assets/milestones.js?case=" + cases, import.meta.url).href);
  const settled = async () => {
    for (let i = 0; i < 8; i++) await new Promise((r) => setTimeout(r, 0));
  };
  await settled();
  const click = async (pad, label) => {
    const button = under(pad).find((n) => n.textContent.startsWith(label));
    assert.ok(button, "no button " + label);
    button.heard.click();
    await settled();
  };
  return {
    note,
    page,
    posts,
    patch: () => click(current, "Release a patch"),
    minor: () => click(next, "Release the minor"),
    buttons: () => under(next).map((n) => n.textContent),
    drawn: () => [current, next].flatMap(under).filter((n) => n.className === "btn"),
    settled,
    read: async () => (read(), settled()),
  };
}

// A release can take minutes, and the page reads again each minute. No button
// may be there to press before the answer: not one drawn before the press, nor
// one of a read that was under way at the press or came due after it.
test("nothing can be pressed while a press is under way", async () => {
  const p = await pressing([]);
  const { shown } = p.page;
  const all = () => [...p.drawn(), ...stale];
  const stale = [];
  globalThis.document.querySelectorAll = () => p.drawn();
  const waiting = [];
  let answer;
  let posts = 0;
  globalThis.fetch = (url, init = {}) => {
    if (init.method === "POST") {
      posts += 1;
      return new Promise((done) => (answer = done));
    }
    return new Promise((done) => waiting.push(() => done({ json: async () => ({ view: p.page.shown }) })));
  };
  await p.read();
  assert.equal(waiting.length, 1);
  stale.push(...p.drawn());
  assert.equal(stale.length, 2, "a patch and a minor");
  assert.ok(stale.every((b) => !b.disabled));
  await p.minor();
  assert.equal(posts, 1);
  const grey = async () => {
    assert.ok(all().every((b) => b.disabled === true), "a button is there to press");
    // Pressed all the same, as by a key held down.
    await p.minor();
    await p.patch();
    assert.equal(posts, 1, "a second press went out");
  };
  await grey();
  waiting.shift()();
  await p.settled();
  await grey();
  await p.read();
  assert.equal(waiting.length, 0, "it read during a press");
  await grey();
  // The press's own read draws what there is to press now.
  p.page.shown = { ...shown, buttons: { patch: "0.10.5", minor: "0.11.0" } };
  answer({ ok: true, status: 200, json: async () => ({ ok: true, said: "Done." }) });
  await p.settled();
  await grey();
  waiting.shift()();
  await p.settled();
  assert.ok(p.drawn().every((b) => !b.disabled));
  assert.ok(p.drawn().some((b) => b.textContent.includes("0.10.5")));
  await p.patch();
  assert.equal(posts, 2);
});

test("a read that failed after a press gives the buttons back", async () => {
  const p = await pressing([problem(403, "Not yours."), problem(403, "Not yours.")]);
  globalThis.document.querySelectorAll = () => p.drawn();
  p.page.shown = new TypeError("Failed to fetch");
  for (let n = 1; n < 3; n++) {
    await p.minor();
    assert.equal(p.posts.length, n);
    assert.ok(p.drawn().every((b) => !b.disabled));
  }
});

test("what the server says of a doubt is not said twice", async () => {
  const why = "It is not known whether this was done. Look before you press again.";
  const p = await pressing([problem(504, why)]);
  await p.minor();
  assert.equal(p.note.textContent, why);
});

const LOOK = " It is not known whether this was done: look at the milestones before you press again.";
const problem = (status, title) => ({ status, body: JSON.stringify({ type: "about:blank", title, status }) });

test("a release and a patch name the version their page showed", async () => {
  const said = { status: 200, body: JSON.stringify({ ok: true, said: "Done." }) };
  const p = await pressing([said, said]);
  await p.patch();
  assert.equal(p.note.textContent, "Done.");
  await p.minor();
  assert.deepEqual(p.posts, [
    { action: "patch", version: "0.10.4" },
    { action: "release", version: "0.11.0" },
  ]);
});

test("a version that is no longer the one shown is refused, said and drawn anew", async () => {
  const why = "The next release is 0.12.0 now.";
  const p = await pressing([problem(409, why), { status: 200, body: '{"ok":true,"said":"Done."}' }]);
  p.page.shown = view({ next: { ...p.page.shown.next }, buttons: { minor: "0.12.0" } });
  await p.minor();
  assert.equal(p.note.textContent, why);
  assert.ok(p.buttons().includes("Release the minor (0.12.0)"), p.buttons().join("|"));
  await p.read();
  assert.equal(p.note.textContent, why, "a read took the sentence away");
  await p.minor();
  assert.equal(p.posts[1].version, "0.12.0");
  assert.equal(p.note.textContent, "Done.");
});

test("a press that may have been done says so, and to look first", async () => {
  for (const [answer, words] of [
    [new TypeError("Failed to fetch"), "No answer came."],
    [problem(500, "It broke"), "It broke."],
    [problem(502, "The pull request was not opened."), "The pull request was not opened."],
    [problem(504, "Industry's answer was lost."), "Industry's answer was lost."],
    [{ status: 502, body: "<p>bad gateway</p>" }, "The press failed (502)."],
    [{ status: 503, body: "" }, "The press failed (503)."],
    [{ status: 501, body: "" }, "The press failed (501)."],
    [{ status: 200, body: "<p>Sign in</p>" }, "The answer was not this page's own, as when your sign-in has ended."],
    [{ status: 200, body: "null" }, "The answer was not this page's own, as when your sign-in has ended."],
  ]) {
    const p = await pressing([answer]);
    const { shown } = p.page;
    await p.minor();
    assert.equal(p.note.textContent, words + LOOK);
    assert.equal(p.posts.length, 1, "it pressed again by itself");
    // It stays while the server is quiet, and beside what to look for.
    p.page.shown = new TypeError("Failed to fetch");
    await p.read();
    assert.equal(p.note.textContent, words + LOOK);
    p.page.shown = { ...shown, pending: { version: "0.11.0", pull: 7, pressed_by: "person-1" } };
    for (let i = 0; i < 2; i++) {
      await p.read();
      assert.equal(
        p.note.textContent,
        words + LOOK + " Release 0.11.0 waits on pull request #7, pressed by person-1. Industry tags it once it is merged.",
      );
    }
  }
});

test("a release that waits is told without a name where the page has none", async () => {
  const p = await pressing([]);
  for (const [pressed_by, by] of [["person-1", ", pressed by person-1"], ["", ""]]) {
    p.page.shown = { ...p.page.shown, pending: { version: "0.11.0", pull: 7, pressed_by } };
    await p.read();
    assert.equal(p.note.textContent, "Release 0.11.0 waits on pull request #7" + by + ". Industry tags it once it is merged.");
  }
});

test("a press that did nothing says why and no more", async () => {
  for (const [status, title] of [[400, "Load the page again."], [403, "Not yours."], [429, "Nothing was done."], [501, "the site's pages are not served yet"], [503, "Industry could not be reached. Nothing was done."]]) {
    const p = await pressing([problem(status, title)]);
    await p.patch();
    assert.equal(p.note.textContent, title);
    if (status < 500) continue;
    p.page.shown = { ...p.page.shown, pending: { version: "0.11.0", pull: 7, pressed_by: "person-1" } };
    await p.read();
    assert.equal(p.note.textContent, title, "a read took the sentence away");
  }
});

// The read after a press ends the press whatever comes of it: the buttons are
// there again, and the next press goes out.
test("a read after a press that has no view gives the buttons back", async () => {
  for (const body of ["{}", "null", "[]", '{"view":null}']) {
    const p = await pressing([{ status: 200, body: '{"ok":true,"said":"Done."}' }, problem(403, "Not yours.")]);
    const all = p.drawn();
    globalThis.document.querySelectorAll = () => all;
    const real = globalThis.fetch;
    globalThis.fetch = (url, init = {}) =>
      init.method === "POST" ? real(url, init) : Promise.resolve({ json: async () => JSON.parse(body) });
    await p.minor();
    assert.ok(all.length && all.every((b) => !b.disabled), body);
    assert.equal(p.note.textContent, "Done.", body);
    await p.minor();
    assert.equal(p.posts.length, 2, body);
  }
});

test("a read after a press that never ends is given up", async () => {
  const p = await pressing([problem(403, "Not yours."), problem(403, "Not yours.")]);
  const all = p.drawn();
  globalThis.document.querySelectorAll = () => all;
  const real = globalThis.fetch;
  const timeout = AbortSignal.timeout;
  const waits = [];
  const ends = new AbortController();
  AbortSignal.timeout = (ms) => (waits.push(ms), ends.signal);
  globalThis.fetch = (url, init = {}) => {
    if (init.method === "POST") return real(url, init);
    return new Promise((_, no) => init.signal.addEventListener("abort", () => no(init.signal.reason)));
  };
  try {
    await p.minor();
    assert.ok(all.every((b) => b.disabled));
    assert.deepEqual(waits, [160000, 30000]);
    ends.abort();
    await p.settled();
    assert.ok(all.every((b) => !b.disabled));
    await p.minor();
    assert.equal(p.posts.length, 2);
  } finally {
    AbortSignal.timeout = timeout;
  }
});

// "Not known" in the words of another program is no doubt of the press.
test("only a doubt of the press itself is not said twice", async () => {
  const other = "The code host did not answer: name not known.";
  let p = await pressing([problem(502, other)]);
  await p.minor();
  assert.equal(p.note.textContent, other + LOOK);
  const part = "It is not known how much of this was done. Look first.";
  p = await pressing([problem(502, part)]);
  await p.minor();
  assert.equal(p.note.textContent, part);
});

test("a press is sent as JSON, and its button is busy until the read is over", async () => {
  const p = await pressing([]);
  const button = p.drawn().find((b) => b.textContent.includes("0.11.0"));
  const busy = [];
  button.setAttribute = (k, v) => k === "aria-busy" && busy.push(v);
  button.removeAttribute = (k) => k === "aria-busy" && busy.push(null);
  let kind;
  globalThis.fetch = async (url, init = {}) => {
    if (init.method !== "POST") return { json: async () => ({ view: p.page.shown }) };
    kind = init.headers["Content-Type"];
    assert.deepEqual(busy, ["true"]);
    return { ok: true, status: 200, json: async () => ({ ok: true, said: "Done." }) };
  };
  await p.minor();
  assert.equal(kind, "application/json");
  assert.deepEqual(busy, ["true", null]);
});

test("a press that is never answered is told as not known", async () => {
  const p = await pressing([]);
  const all = p.drawn();
  globalThis.document.querySelectorAll = () => all;
  const timeout = AbortSignal.timeout;
  const ends = new AbortController();
  const waits = [];
  AbortSignal.timeout = (ms) => (waits.push(ms), ms === 160000 ? ends.signal : timeout.call(AbortSignal, ms));
  globalThis.fetch = (url, init = {}) => {
    if (init.method !== "POST") return Promise.resolve({ json: async () => ({ view: p.page.shown }) });
    return new Promise((_, no) => init.signal.addEventListener("abort", () => no(init.signal.reason)));
  };
  try {
    await p.minor();
    assert.deepEqual(waits, [160000]);
    assert.ok(all.every((b) => b.disabled));
    ends.abort();
    await p.settled();
    assert.equal(p.note.textContent, "No answer came." + LOOK);
    assert.ok(all.every((b) => !b.disabled));
  } finally {
    AbortSignal.timeout = timeout;
  }
});
