// The chat islands' models, checked in Node with no document: each is pure,
// (data, props, now) -> model. Run by tests/it/islands.rs, or with:
// node --test crates/pages/tests/chat_models.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";

import { barView } from "../assets/industry-chat-bar.model.js";
import { epicState, issueUrl, moveFor, pullUrl, queueView, stateOf, takes, tokens, waitUrl } from "../assets/industry-chat-queue.model.js";
import { ACTS, BOX_MAX, NOT_ANSWERED, draftsOf, draftsText, hashOf, isPosted, isReader, lineView, lostText, presenceView, saidOf, saidOfChoice, saidOfRow, shutWhy, target, thinkingAfter, triesAfter, triesOf, tryOf, withCopy } from "../assets/industry-chat-talk.model.js";

const item = (issue, title, state) => ({ issue, title, state });
const queue = (order) => ({
  order: order || { priority: [], epics: [1], loose: [9, 10] },
  view: {
    epics: { 1: { epic: 1, title: "Maps", parts: [item(2, "Draw the map", "CanStart"), item(3, "Tiles", "NeedsApproval")] } },
    loose: { 9: item(9, "Fix the header", "CanStart"), 10: item(10, "Bump a client", { Waits: [9] }) },
  },
  next: [2],
  paused: null,
});
const web = { name: "acme-web", repo: "acme/acme-web", origin: "https://acme-web.example.org", tickets: "https://industry.example.org/f/acme-web/t/" };

test("the bar has a tab per factory and the open one's dashboard", () => {
  const m = barView([{ name: "a", waiting: true }, { name: "b" }], "b", "example.org", "jules", "a");
  assert.deepEqual(m.tabs, [
    { name: "a", on: false, waiting: true, come: true },
    { name: "b", on: true, waiting: false, come: false },
  ]);
  assert.equal(m.landing, "//industry.example.org/");
  assert.deepEqual(m.dashboard, { href: "//b.example.org/", text: "b dashboard ↗" });
  assert.equal(m.login, "jules");
  const bare = barView([], null, "", "");
  assert.equal(bare.landing, null);
  assert.deepEqual(bare.dashboard, { href: null, text: "" });
});

test("a queue sorts its rows into the lists", () => {
  const q = queue({ priority: [{ issue: 10 }], epics: [1], loose: [9, 10, 11] });
  q.view.loose[11] = item(11, "Rotate the keys", "Running");
  const m = queueView(q, { 11: { input: 1200, output: 300 } }, web);
  assert.equal(m.ready, true);
  assert.deepEqual(m.now.map((r) => r.n), [11]);
  assert.equal(m.now[0].tokens.text, "1,500 tokens · 1,200 in, 300 out");
  assert.deepEqual(m.prio.map((r) => [r.kind, r.n, r.from]), [["issue", 10, "prio"]]);
  assert.deepEqual(m.epics.map((r) => r.n), [1]);
  assert.deepEqual(m.epics[0].parts.map((r) => [r.n, r.from]), [[2, "part"], [3, "part"]]);
  assert.equal(m.epics[0].meta, "2 open parts · next #2");
  // Pinned and running issues leave Bugs and chores.
  assert.deepEqual(m.loose.map((r) => r.n), [9]);
  assert.equal(m.loose[0].href, "https://industry.example.org/f/acme-web/t/9");
  // Every row is named by what it is and where it sits, so a new queue
  // keeps the row.
  assert.equal(new Set([...m.prio, ...m.epics, ...m.loose].map((r) => r.key)).size, 3);
  assert.equal(
    m.next.map((r) => r.text).join(""),
    "Next up when a slot frees: #2 (part of epic #1)",
  );
});

test("a list never reads what the view does not hold as its own", () => {
  // An order may name anything, and a view is a plain object: a name
  // every object answers to, an order alone or a key set through the
  // prototype, must not become a row or stop the page.
  const q = queue({ priority: [{ issue: "__proto__" }, { epic: "toString" }], epics: ["__proto__"], loose: ["__proto__", "toString"] });
  const m = queueView(q, {}, web);
  assert.deepEqual(m.now, []);
  assert.deepEqual(m.prio, []);
  assert.deepEqual(m.epics, []);
  assert.deepEqual(m.loose, []);
  // What the view holds as its own reads normally, the key spelled like
  // a member of Object.prototype or not.
  Object.defineProperty(q.view.loose, "__proto__", {
    value: { issue: 12, title: "Kept", state: "CanStart" },
    enumerable: true,
    writable: true,
    configurable: true,
  });
  const withOwn = queueView({ ...q, order: { priority: [], epics: [], loose: ["__proto__"] } }, {}, web);
  assert.deepEqual(withOwn.loose.map((r) => [r.n, r.title]), [["__proto__", "Kept"]]);
});

test("an issue at work stays where it is in the queue, and its epic can still be moved", () => {
  for (const state of ["Running", "Planning"]) {
    const q = queue({ priority: [{ epic: 1 }], epics: [2], loose: [9, 10] });
    q.view.epics[1].parts[0].state = state;
    q.view.epics[2] = { epic: 2, title: "Search", parts: [item(4, "Index", state), item(5, "Rank", "CanStart")] };
    q.view.loose[9].state = state;
    const m = queueView(q, {}, web);
    const fixed = (rows) => rows.map((r) => [r.kind, r.n, r.pill.kind, r.fixed]);
    assert.deepEqual(fixed(m.prio), [["epic", 1, "run", false]], state);
    assert.deepEqual(fixed(m.epics), [["epic", 2, "run", false]], state);
    assert.deepEqual(fixed(m.epics[0].parts), [["issue", 4, "run", true], ["issue", 5, "go", false]], state);
  }
});

test("a queue not read yet or paused says so", () => {
  assert.deepEqual(queueView(null, {}, web, "Forge").next, [{ text: "Reading the queue from Forge…" }]);
  const paused = queueView({ paused: "GitHub did not answer." }, {}, web);
  assert.equal(paused.ready, false);
  assert.equal(paused.next[0].text, "The queue is paused: GitHub did not answer.");
  const q = queue();
  q.paused = "The labels do not read.";
  const m = queueView(q, {}, web);
  assert.equal(m.paused, true);
  assert.deepEqual(m.next[0], { text: "The queue is paused: ", b: true, warn: true });
});

test("a held start says why", () => {
  const q = queue();
  q.held = { 10: "it changes src/q.rs too" };
  const said = queueView(q, {}, web).next.map((r) => r.text).join("");
  assert.ok(said.endsWith(" Held out of the start order: #10, as it changes src/q.rs too."), said);
});

test("a pill says the state, and asks link to where someone is needed", () => {
  assert.deepEqual(stateOf("Running"), { text: "running", kind: "run" });
  assert.equal(stateOf({ Waits: [9, 12] }).text, "waits on #9, #12");
  assert.equal(stateOf({ Unnamed: "Edited" }).kind, "wait");
  assert.equal(stateOf({ Unnamed: "Nonsense" }).text, "held, no blocker named");
  // The hint is words from the table or nothing: a reason named after a
  // member every plain object has gets none.
  assert.equal(stateOf({ Unnamed: "__proto__" }).hint, undefined);
  assert.equal(typeof stateOf({ Unnamed: "Unreadable" }).hint, "string");
  assert.equal(epicState({ epic: 1, parts: [item(4, "x", "Planning")] }).text, "blueprint #4");
  assert.equal(epicState({ epic: 1, parts: [] }).text, "no open parts");
  assert.deepEqual(stateOf("Held"), { text: "held", kind: "quiet" });
  assert.deepEqual(stateOf("InReview"), { text: "in review", kind: "quiet" });
  assert.equal(epicState({ epic: 1, parts: [item(4, "x", "Held"), item(5, "y", "InReview")] }).text, "in review");
  assert.equal(epicState({ epic: 1, parts: [item(4, "x", "Held")] }).text, "held");
  const q = queue();
  q.view.loose[9].state = { Stuck: 73 };
  const pill = queueView(q, {}, web).loose.find((r) => r.n === 9).pill;
  assert.deepEqual(pill, {
    text: "stuck, PR #73 ↗",
    kind: "ask",
    hint: "The cycle stopped and this pull request needs someone",
    href: "https://github.com/acme/acme-web/pull/73",
  });
});

test("links go to the ticket page, a pull request and another repository to GitHub", () => {
  assert.equal(issueUrl(web, 9), "https://industry.example.org/f/acme-web/t/9");
  assert.equal(issueUrl({ repo: "acme/acme-web" }, 9), "https://github.com/acme/acme-web/issues/9");
  // A factory with its own site but no ticket page in the shell links to
  // GitHub, never to the factory's old address.
  assert.equal(
    issueUrl({ repo: "acme/acme-web", origin: "https://acme-web.example.org", tickets: null }, 9),
    "https://github.com/acme/acme-web/issues/9",
  );
  assert.equal(issueUrl({ name: "x" }, 9), null);
  assert.equal(pullUrl(web, 4), "https://github.com/acme/acme-web/pull/4");
  assert.equal(waitUrl(web, "acme/acme-web/issues/7"), "https://industry.example.org/f/acme-web/t/7");
  assert.equal(waitUrl(web, "acme/other/issues/7"), "https://github.com/acme/other/issues/7");
  assert.equal(waitUrl(web, "acme/acme-web/pull/7"), "https://github.com/acme/acme-web/pull/7");
});

test("tokens not counted are said in words, never as a zero", () => {
  assert.deepEqual(tokens(null), { known: false, text: "Tokens: not counted yet", title: null });
  assert.equal(tokens({ input: 0, output: 5 }).known, true);
});

test("a list takes what it can hold, and nothing while blocked", () => {
  const q = queue();
  const issue = { kind: "issue", n: 9, from: "loose", fixed: false };
  const epic = { kind: "epic", n: 1, from: "epics", fixed: false };
  assert.equal(takes("prio", issue, q, false), true);
  assert.equal(takes("prio", issue, q, true), false);
  assert.equal(takes("prio", { ...issue, fixed: true }, q, false), false);
  assert.equal(takes("loose", issue, q, false), true);
  assert.equal(takes("loose", { ...issue, n: 2, from: "part" }, q, false), false);
  assert.equal(takes("epics", epic, q, false), true);
  assert.equal(takes("epics", issue, q, false), false);
  assert.equal(takes("prio", null, q, false), false);
  // Bugs and chores read the view by its own keys, as the lists do: a
  // name every plain object answers to on its own never opens a drop,
  // and the list opens for it only when the view holds it as its own.
  assert.equal(takes("loose", { kind: "issue", n: "__proto__", from: "loose", fixed: false }, q, false), false);
  Object.defineProperty(q.view.loose, "__proto__", { value: { issue: 7, title: "P", state: "CanStart" }, enumerable: true, writable: true, configurable: true });
  assert.equal(takes("loose", { kind: "issue", n: "__proto__", from: "loose", fixed: false }, q, false), true);
});

test("a drop makes one move", () => {
  const q = queue({ priority: [{ issue: 10 }], epics: [1], loose: [9, 10] });
  assert.deepEqual(moveFor("prio", { kind: "issue", n: 9, from: "loose" }, null, q), { kind: "pin", pin: { issue: 9 }, at: 1 });
  assert.deepEqual(moveFor("prio", { kind: "epic", n: 1, from: "epics" }, { n: 10, kind: "issue" }, q), {
    kind: "pin",
    pin: { epic: 1 },
    at: 0,
  });
  assert.deepEqual(moveFor("loose", { kind: "issue", n: 10, from: "prio" }, null, q), { kind: "unpin", pin: { issue: 10 } });
  assert.deepEqual(moveFor("loose", { kind: "issue", n: 10, from: "loose" }, { n: 9, kind: "issue" }, q), {
    kind: "loose",
    issue: 10,
    at: 0,
  });
  assert.deepEqual(moveFor("epics", { kind: "epic", n: 1, from: "epics" }, null, q), { kind: "epic", epic: 1, at: 0 });
});

test("each kind of line draws as its own row", () => {
  const at = Date.parse("2026-11-19T12:00:00Z") / 1000;
  const now = at * 1000 + 60000;
  const mw = lineView(4, { kind: "millwright", text: "Hi", at }, "<p>Hi</p>", "acme-web", now);
  assert.equal(mw.cls, "msg mw");
  assert.equal(mw.id, "l4");
  assert.equal(mw.html, "<p>Hi</p>");
  assert.equal(mw.stamp.href, "#acme-web/4");
  assert.ok(mw.stamp.text.length > 0);
  const ask = lineView(5, { kind: "question", text: "?", links: ["javascript:x", "https://github.com/a/b/issues/9"], at }, "", "x", now, "Forge");
  assert.deepEqual(ask.links, [{ href: "https://github.com/a/b/issues/9", text: "Open #9 on Forge ↗" }]);
  assert.equal(lineView(6, { kind: "sender", from: "bot", text: "", at }, "", "x", now).who, "bot · a program, not the administrator");
  // Only a program's message has a state, and one the page does not know is a
  // line without it.
  const stated = (kind, state) => lineView(6, { kind, from: "bot", text: "", at }, "", "x", now, "Forge", state);
  assert.equal(stated("sender", "not-answered").left, NOT_ANSWERED);
  assert.deepEqual([stated("sender", "unheard-of"), stated("sender", 7)], [stated("sender", undefined), stated("sender", undefined)]);
  assert.deepEqual([stated("sender", undefined).left, stated("admin", "not-answered").left], [null, null]);
  const note = lineView(7, { kind: "folded", text: "<b>2 events</b>" }, undefined, "x", now);
  assert.deepEqual([note.cls, note.text, note.html, note.stamp], ["note folded", "<b>2 events</b>", null, null]);
  assert.equal(lineView(8, { kind: "working", text: "Reading #943" }, null, "x", now).text, "Millwright read #943");
  assert.equal(lineView(9, { kind: "unheard-of" }, null, "x", now), null);
});

test("thinking starts with a message and ends with an answer or a refusal", () => {
  assert.equal(thinkingAfter({ kind: "admin" }, false), true);
  assert.equal(thinkingAfter({ kind: "folded" }, true), true);
  assert.equal(thinkingAfter({ kind: "note", text: "Millwright stopped unexpectedly and was restarted." }, true), true);
  assert.equal(thinkingAfter({ kind: "note", text: "Millwright could not take the last message." }, true), false);
  assert.equal(thinkingAfter({ kind: "millwright" }, true), false);
});

test("who has control decides who may act", () => {
  assert.equal(isReader({ holder: null, you: "a" }), false);
  assert.equal(isReader({ holder: "a", you: "a" }), false);
  assert.equal(isReader({ holder: "b", you: "a" }), true);
  assert.deepEqual(presenceView({ here: 1, holder: "b", you: "a" }, "acme-web"), {
    reader: true,
    text: "1 person here · b has control",
    placeholder: "Reading only: b has control",
  });
  assert.equal(presenceView({ here: 2, holder: null, you: "a" }, "acme-web").placeholder, "Message millwright about acme-web");
});

test("a link names a tab and a line", () => {
  assert.deepEqual(target("#acme-web/150"), { name: "acme-web", seq: 150 });
  assert.deepEqual(target("#acme-web"), { name: "acme-web", seq: null });
  assert.deepEqual(target("#%E0%A4%A"), { name: "", seq: null });
  assert.equal(hashOf("a b", 3), "#a%20b/3");
});

test("a plugin's phase and a state the page does not know show by their names", () => {
  assert.deepEqual(stateOf({ Phase: "tehas:p-audit-review" }), { text: "tehas:p-audit-review", kind: "run" });
  assert.equal(epicState({ epic: 1, parts: [item(4, "x", { Phase: "tehas:p-audit-review" })] }).text, "tehas:p-audit-review #4");
  assert.deepEqual(stateOf("SomethingNew"), { text: "SomethingNew", kind: "quiet" });
  assert.equal(stateOf({ AnotherNew: 3 }).text, "AnotherNew");
  // A phase with no name says nothing: it is shown as a state the page
  // does not know, never as a pill with no word on it. An epic part of
  // that state reads the same way, by its key name, and a named phase
  // on another part still wins.
  assert.deepEqual(stateOf({ Phase: "" }), { text: "Phase", kind: "quiet" });
  assert.deepEqual(epicState({ epic: 1, parts: [item(5, "x", { Phase: "" })] }), { text: "Phase #5", kind: "quiet" });
  assert.equal(epicState({ epic: 1, parts: [item(5, "x", { Phase: "" }), item(6, "y", { Phase: "tehas:p-audit-review" })] }).text, "tehas:p-audit-review #6");
  // The name of an unknown state is the first key that says something.
  assert.deepEqual(stateOf({ "": false }), { text: "unknown", kind: "quiet" });
});

test("a press that nothing came of is said by its title, and says that it was not done once", () => {
  const no = (title, status = 409) => saidOf(ACTS.say, { status, refused: true, answer: { title } });
  assert.equal(no("only labellers act here"), "Only labellers act here. The message was not sent.");
  for (const said of ["Too many presses are under way. Nothing was done.", "You are person-2 now, so nothing was posted.", "This press cannot be sent.", "The message was not sent. Send it again."]) {
    assert.equal(no(said).match(/\b(nothing was|not sent)\b/gi).length, 1, no(said));
  }
  // What was not read on the way to it is not the press.
  const unread = "GitHub was asked to read the repository: GitHub's answer could not be read.";
  assert.equal(saidOf(ACTS.move, { status: 503, refused: true, answer: { title: unread } }), unread + " The queue did not change.");
  assert.equal(no("GitHub did not answer.", 503), "GitHub did not answer. The message was not sent.");
  assert.equal(no("Viewer 3 has control of this chat.", 423), "Viewer 3 has control of this chat. The message was not sent.");
  const locked = (holder) => saidOf(ACTS.move, { status: 423, refused: false, answer: { holder } });
  assert.equal(locked("Viewer 3"), "Viewer 3 has control of this chat. The queue did not change.");
  assert.equal(locked(undefined), "Someone else has control of this chat. The queue did not change.");
});

test("a press whose fate is not known never says that it was not done, and says where to look", () => {
  const lost = (act, title, status = 504) => saidOf(act, { status, refused: false, answer: { title } });
  const look = " Look in the chat before you send it again.";
  assert.equal(lost(ACTS.say, "It is not known whether this was done. Look before you press again."), "It is not known whether this was done." + look);
  assert.equal(lost(ACTS.say, "The model is down", 502), "The model is down. It is not known whether the message was sent." + look);
  assert.equal(lost(ACTS.say, undefined, 502), "The server answered 502. It is not known whether the message was sent." + look);
  // The old member alone is not read (#2093), nor a title that is no text.
  assert.equal(saidOf(ACTS.say, { status: 500, refused: false, answer: { error: "Gone.", title: 7 } }), "The server answered 500. It is not known whether the message was sent." + look);
  assert.match(lost(ACTS.say, "", 200), /^The answer was not this page's own.* It is not known whether the message was sent\./);
  assert.equal(lost(ACTS.move, "The move is kept, but the queue could not be shown again.", 502), "The move is kept, but the queue could not be shown again. Look at the queue before you move it again.");
  assert.equal(lost(ACTS.control, "No answer came.", 0), "No answer came. It is not known whether you have control. Look who has it before you press again.");
  const run = "This page is from before a restart, so it is not known whether this was done. Load the page again, sign in, and look before you press again.";
  assert.equal(lost(ACTS.move, run), run);
  // A new page does not have what is in the box.
  assert.equal(withCopy(run, true), run + " Copy your message first.");
  assert.equal(withCopy(run, false), run);
  assert.equal(withCopy("The queue did not change.", true), "The queue did not change.");
});

test("a choice whose row was not taken was not sent, whatever became of the row", () => {
  const row = (status, refused, title) => saidOfRow({ status, refused, answer: { title } });
  assert.equal(row(404, true, "not found"), "This no longer waits here. The choice was not sent.");
  assert.equal(row(409, true, "It asks something else now. Nothing was sent."), "It asks something else now. Nothing was sent.");
  assert.equal(row(423, true, "Viewer 3 has control of this chat."), "Viewer 3 has control of this chat. The choice was not sent.");
  const again = "The choice was not sent. Press it again if it still waits.";
  assert.equal(row(504, false, "It is not known whether this was done. Look before you press again."), again);
  assert.equal(row(0, false, "No answer came."), "No answer came. " + again);
  assert.equal(row(200, false, undefined), again);
  const run = "This page is from before a restart, so it is not known whether this was done. Load the page again, sign in, and look before you press again.";
  assert.equal(row(504, false, run), run);
});

test("a choice whose row was taken names the box, where it can be used", () => {
  const no = (status, refused, title) => saidOfChoice({ status, refused, answer: { title } });
  const box = " If it no longer waits here, write your choice in the box.";
  assert.equal(no(503, true, "The message was not sent. Send it again."), "The message was not sent. Send it again." + box);
  assert.equal(no(504, false, "No answer came."), "No answer came. It is not known whether the choice was sent. Look in the chat before you choose again." + box);
  assert.equal(no(423, true, "Viewer 3 has control of this chat."), "Viewer 3 has control of this chat. The choice was not sent.");
  assert.equal(no(409, true, "Nothing was posted. Load the page again."), "Nothing was posted. Load the page again.");
});

test("nothing is pressed by a visitor, in a chat that cannot be read, or where somebody else has control", () => {
  const free = { holder: null, you: null };
  const why = (signIn, down, presence) => shutWhy({ signIn, down, presence });
  assert.equal(why(null, false, free), "");
  assert.equal(why(null, false, { holder: "Viewer 2", you: "Viewer 2" }), "");
  assert.equal(why(null, false, { holder: "Viewer 1", you: "Viewer 2" }), "Reading only: Viewer 1 has control");
  assert.equal(why(null, true, { holder: "Viewer 1", you: "Viewer 2" }), "Nothing can be sent while the chat cannot be read.");
  assert.equal(why("/auth/signin", true, free), "Sign in first to do this.");
});

test("the box's words keep their key while they stand, each in its own chat", () => {
  const one = tryOf([], "a", "yes", "k1", 4);
  const tries = triesAfter([], one, true);
  const key = (factory, text) => tryOf(tries, factory, text, "k2", 4).key;
  assert.deepEqual([key("a", "yes"), key("b", "yes"), key("a", "no")], ["k1", "k2", "k2"]);
  assert.deepEqual(triesAfter(tries, one, true), [one]);
  assert.deepEqual(triesAfter(tries, one, false), []);
  assert.deepEqual(triesOf(tries, "a", " yes\n"), [one]);
  for (const other of ["", "y", "yes, please"]) assert.deepEqual(triesOf(tries, "a", other), []);
  // The box of another factory says nothing of it.
  assert.deepEqual(triesOf(tries, "b", ""), [one]);
});

test("a tab's drafts are read back for their own account, by factory and with their keys", () => {
  const lost = { factory: "a", text: "yes", key: "k1", after: 4, seen: true };
  const words = new Map([["a", " yes\n"], ["__proto__", "no"], ["c", " \n"], ["d", "y".repeat(BOX_MAX + 5)]]);
  const text = draftsText("4711", words, [lost, { ...lost, factory: "__proto__" }]);
  const { words: back, tries } = draftsOf(JSON.parse(text), "4711");
  assert.deepEqual([...back], [["a", " yes\n"], ["__proto__", "no"], ["d", "y".repeat(BOX_MAX)]]);
  // A key is of its factory: the same words for another have none.
  const both = draftsOf(JSON.parse(draftsText("4711", new Map([["b", "yes"], ["a", "yes"]]), [lost])), "4711");
  assert.deepEqual(both.tries.map((t) => t.factory + t.key), ["ak1"]);
  // The key goes with the words of its press alone, and no line of the chat ends it.
  assert.deepEqual(tries, [{ factory: "a", text: "yes", key: "k1", after: Infinity }]);
  assert.equal(isPosted(tries[0], "a", [{ seq: 9, text: "yes", from: "p" }], "p"), false);
  const nothing = { words: new Map(), tries: [] };
  for (const other of ["4712", "", "person-1"]) assert.deepEqual(draftsOf(JSON.parse(text), other), nothing, other);
  for (const bad of ["null", "[]", "1", "\"a\"", '{"account":"4711"}', '{"login":"4711","words":[["a","b",""]]}', '{"account":"4711","words":[null,["a"],["a",1,""]]}']) {
    assert.deepEqual(draftsOf(JSON.parse(bad), "4711"), nothing, bad);
  }
  assert.equal(draftsText("4711", new Map([["a", ""], ["b", " "]]), [lost]), "");
});

test("an ended sign-in is said with the way back, and what to copy where nothing is kept", () => {
  const no = { status: 401, data: { title: "sign in first" } };
  assert.equal(lostText(true, no, true, true), "Sign in again to go on.");
  assert.equal(lostText(true, no, true, false), "Sign in again to go on. If you have begun a message, copy it first.");
  const odd = { status: 404 + 6, data: { title: "gone" } };
  assert.equal(lostText(true, odd, true, true), "This chat is not up to date. Gone. Load the page again.");
  assert.equal(lostText(true, odd, true, false), "This chat is not up to date. Gone. If you have begun a message, copy it. Then load the page again.");
});

test("only the person's own words after the press end its key", () => {
  const one = tryOf([], "a", "yes", "k1", 4);
  const line = { seq: 5, text: "yes", from: "Person-1" };
  const there = (l, factory = "a", login = "person-1") => isPosted(one, factory, [{ ...line, ...l }], login);
  assert.equal(there({}), true);
  for (const no of [{ seq: 4 }, { text: "yes!" }, { from: "person-2" }, { from: "" }]) assert.equal(there(no), false, JSON.stringify(no));
  assert.equal(there({}, "b"), false);
  assert.equal(there({ from: "" }, "a", ""), false);
});
