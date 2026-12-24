// The conversation's model: what a line of the stream draws as, what a
// report says waits, who is at the controls, and the links to a line. Pure:
// no DOM and no library, so Node checks it as it is.
import { offWords } from "./page-stream.model.js";

export const WARNING =
  "Someone else is using this chat. If you take control, you'll both be acting on the same factory, which can be confusing.";
export const GITHUB = /^https:\/\/github\.com\/[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+\/(issues|pull)\/[0-9]+$/;
// Lines kept on screen: a long-running chat must not grow the page for ever.
// The server sends a new page no more than this (TAIL_MAX in web.rs).
export const SHOWN_MAX = 10000;
// Lines shown before a linked line, so it is read in its place.
export const CONTEXT = 20;
// A note that says millwright will not answer what it was given
// (session.rs). A restart is not one: the message goes to the next pi.
const NO_ANSWER = /^Millwright (could not|stopped(?! unexpectedly and was restarted))/;
// What a report says waits, and the marker between a row's question and its
// choices. The skill's report rule (system.md) teaches this shape, and the
// chat reads it back out of the lines it already holds: WAITS_HEAD and
// CHOICES in the Rust ask.rs, which is the same reading, not a second one.
export const WAITS_HEAD = "What waits:";
export const CHOICES = "choices:";
// A question or a choice the page will draw, which is what reads() says in
// ask.rs: no markup a reader could mistake for the page, and short enough
// to read off a button.
const MARKUP = /[<>"'`\\]/;
const TEXT_MAX = 160;

// The tab and the line a link names: `#<factory>` or `#<factory>/<seq>`.
export function target(hash) {
  let text = String(hash || "").replace(/^#/, "");
  try {
    text = decodeURIComponent(text);
  } catch (_) {
    return { name: "", seq: null };
  }
  const m = /^(.*?)(?:\/([0-9]{1,15}))?$/.exec(text);
  return { name: m[1], seq: m[2] ? Number(m[2]) : null };
}

export function hashOf(name, seq) {
  return "#" + encodeURIComponent(name) + "/" + seq;
}

// When a line was said: the time today, the day too before today.
export function stampText(at, nowMs) {
  const d = new Date(at * 1000);
  if (isNaN(d.getTime())) return "";
  const today = d.toDateString() === new Date(nowMs).toDateString();
  return today
    ? d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })
    : d.toLocaleString([], { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" });
}

// --- what a report says waits -------------------------------------------
//
// The millwright records what waits in its own memory, and its report says
// the same thing in the lines the chat already holds. The page reads those
// lines and draws a row per wait with a button per choice, so answering is
// a press and not a message typed out. This reads strictly, as ask.rs does:
// a row is a claim that something waits, so text that only looks the part
// is no row, and what is left is drawn as text and never as markup.

// What reads, which is what ask.rs says reads: not empty once trimmed, no
// longer than a button holds, and no markup a reader could mistake for the
// page. The same rule for a question and for a choice, so a row is a row on
// both sides and not one here and another there.
function readsText(text) {
  const t = String(text || "").trim();
  return t.length > 0 && t.length <= TEXT_MAX && !MARKUP.test(t);
}

// The choices of an ask, separated by " | ", as ask.rs's options() reads
// them. A spaced pipe is the separator, so "a | b" splits and `a|b` is one
// character of a choice. A list past what a button answers, a part that
// reads as nothing or one carrying markup is the ask recorded wrongly, so
// it gets no choices at all rather than a list with a hole in it.
function choiceList(text) {
  const raw = String(text || "");
  if (!raw.trim()) return [];
  const parts = raw.split(" | ").map((s) => s.trim());
  return parts.length <= 4 && parts.every(readsText) ? parts : [];
}

// One waits-line: "- #1260 <url> <question> choices: <choices>". The issue
// and its page come first, so a row always names what it waits on. `null`
// when the line is not one the skill teaches.
export function parseWaits(line) {
  const trimmed = String(line || "").trim();
  if (trimmed[0] !== "-" && trimmed[0] !== "*") return null;
  const body = trimmed.slice(1).trimStart();
  const sp = body.indexOf(" ");
  if (sp < 0) return null;
  const number = body.slice(0, sp);
  if (!/^#[0-9]+$/.test(number) || Number(number.slice(1)) < 1) return null;
  const issue = Number(number.slice(1));
  const rest = body.slice(sp + 1).trim();
  const space = rest.indexOf(" ");
  const url = space < 0 ? rest : rest.slice(0, space);
  const tail = space < 0 ? "" : rest.slice(space + 1).trim();
  // The row's own page, checked before it is kept: GITHUB is the plain
  // page of an issue or a pull request and nothing else.
  if (!GITHUB.test(url)) return null;
  if (!url.endsWith("/" + issue)) return null;
  const marker = tail.indexOf(CHOICES);
  if (marker < 0) return null;
  const question = tail.slice(0, marker).trim();
  const options = choiceList(tail.slice(marker + CHOICES.length));
  // The question must read; the choices may not, which costs the buttons
  // and not the row. That something waits is what must never be hidden.
  if (!readsText(question)) return null;
  const href = url.match(/^https:\/\/github\.com\/(.*)$/)[1];
  return { issue, question, options, link: href };
}

// The waits of a report, in the order they are written. A wait named twice
// is one wait, so the first line of an issue is the one kept.
export function waitsOf(text) {
  const seen = new Set();
  const rows = [];
  for (const line of String(text || "").split("\n")) {
    const at = line.indexOf(WAITS_HEAD);
    if (at >= 0) {
      const row = parseWaits(line.slice(at + WAITS_HEAD.length));
      if (row && !seen.has(row.issue) && rows.length < 50) {
        seen.add(row.issue);
        rows.push(row);
      }
      continue;
    }
    const row = parseWaits(line);
    if (row && !seen.has(row.issue) && rows.length < 50) {
      seen.add(row.issue);
      rows.push(row);
    }
  }
  return rows;
}

// What a button sends: the question it settles and the choice, as one
// message from the administrator. The millwright answers its own ask when
// it reads this back, which is what keeps a row honest: a wait that comes
// back every hour was never settled.
export function answerText(issue, choice) {
  return "For #" + issue + ": " + choice.trim();
}

// --- lines ----------------------------------------------------------------

// A working line is stored when the turn ends, so it says what was
// done, not what is being done.
export function workedText(text) {
  const m = /^Reading (#[0-9]+)$/.exec(text);
  return m ? "Millwright read " + m[1] : "Millwright worked";
}

/** Said under a program's message that a restart of the workshop left without an answer. */
export const NOT_ANSWERED =
  "Not answered: the workshop started again. A part may be done: look below first.";

/**
 * What line `seq` of the stream draws as, or null for a kind the page does
 * not show. What millwright, the administrator or a sender wrote is
 * Markdown, and the server sends it rendered as `html` (line.rs); the page
 * puts that in place and never renders the text itself. `adapter` is the
 * name a link to a ticket's own page says. `state` is what the server says of
 * a program's message; one the page does not know changes nothing.
 * @returns {null | { key: string, seq: number, id: string, cls: string, who: string | null, html: string | null, text: string | null, left: string | null, links: { href: string, text: string }[], stamp: { href: string, text: string } | null }}
 */
export function lineView(seq, line, html, current, nowMs, adapter, state) {
  const text = String(line.text || "");
  const row = (cls, who, md) => ({
    key: "l" + seq,
    seq,
    id: "l" + seq,
    cls,
    who,
    html: md ? (typeof html === "string" ? html : "") : null,
    text: md ? null : text,
    left: null,
    links: [],
    stamp: md ? { href: hashOf(current, seq), text: stampText(Number(line.at), nowMs) || "link" } : null,
  });
  switch (line.kind) {
    case "millwright":
      return row("msg mw", "Millwright", true);
    case "question": {
      const r = row("msg mw ask", "Millwright · needs you", true);
      r.links = (line.links || [])
        .filter((u) => typeof u === "string" && GITHUB.test(u))
        .map((u) => ({ href: u, text: "Open #" + u.split("/").pop() + " on " + adapter + " ↗" }));
      return r;
    }
    case "admin":
      return row("msg me", null, true);
    // A program with a key: on the other side from the administrator, and
    // named, so it is never read as theirs.
    case "sender": {
      const r = row("msg sender", String(line.from || "A sender") + " · a program, not the administrator", true);
      if (state === "not-answered") r.left = NOT_ANSWERED;
      return r;
    }
    case "factory":
    case "folded":
    case "note":
      return row("note " + line.kind, null, false);
    case "working": {
      const r = row("note worked", null, false);
      r.text = workedText(text);
      return r;
    }
    default:
      return null;
  }
}

/** A note the page says itself, the `n`th: not a line of the stream. */
export function localNote(n, text) {
  return { key: "n" + n, seq: 0, id: null, cls: "note local", who: null, html: null, text, left: null, links: [], stamp: null };
}

/**
 * What there is to say of the tabs: whether some may still come, whether it is
 * known that there is none, and the one the address named that came after another
 * was opened, until a tab is pressed. `over` says that the list was refused since the
 * sign-in has ended, so nothing more comes.
 * @typedef {{ asking: boolean, none: boolean, come: string | null, over: boolean }} Tabs
 */

/** What the page says of the tabs, under the log, or "". @param {Tabs} tabs */
export function tabsText({ asking, none, come, over }) {
  const said = [];
  if (come !== null) said.push("The chat of " + come + " is here now. Press its tab to open it.");
  if (asking && !over) said.push("Industry is still finding out which factories you may read. What is missing comes by itself.");
  if (none) said.push("There is no chat here that you may read.");
  return said.join(" ");
}

/** Said under the log while nothing has come yet and it takes long. */
export const READING = "The chat is being read.";
/** Said there first of a chat that was read. */
const STALE = "This chat is not up to date.";
/** Said when a chat that was read is long in coming again. */
export const LATE = offWords(STALE, "late", null);
/** Said there to a visitor, before the way to the sign-in. */
export const SIGN_IN = "To read the chat here, sign in first.";

/** Said there once the sign-in has ended, as a link to the chat. */
export const SIGN_IN_AGAIN = "Sign in again to go on.";

/** Whether the page's sign-in has ended. */
export const signedOut = (ended, error) => ended && error?.status === 401;

/**
 * Why the chat is not read just now, and what becomes of it: the page asks
 * again by itself, or no longer (`ended`). `read` says that it was read before,
 * `kept` that a new page has again what was in the box.
 */
export function lostText(ended, error, read, kept) {
  const copy = "If you have begun a message, copy it";
  if (signedOut(ended, error)) return SIGN_IN_AGAIN + (kept ? "" : " " + copy + " first.");
  return offWords(read ? STALE : "This chat cannot be read now.", ended ? "ended" : "waits", error, kept ? "" : copy);
}

/**
 * What the page says of the open chat, and where one signs in again, or null: of
 * the chat itself, or else of the list of factories, once that is refused.
 * @param {{ lost: string | null, again: string | null, keeps: boolean, current: string | null, tabs: Tabs }} state
 */
export function lostView({ lost, again, keeps, current, tabs }) {
  if (lost !== null || !tabs.over) return { lost, again };
  return { lost: lostText(true, { status: 401 }, true, keeps), again: "/chat/" + encodeURIComponent(current ?? "") };
}

/** Whether millwright is thinking after a line of `kind`, from `was`. */
export function thinkingAfter(line, was) {
  if (line.kind === "admin") return true;
  if (["millwright", "question", "working"].includes(line.kind)) return false;
  if (line.kind === "note" && NO_ANSWER.test(String(line.text || ""))) return false;
  return was;
}

/** The waits a line says, when it is a report. */
export function lineWaits(line) {
  return line.kind === "millwright" || line.kind === "question" ? waitsOf(String(line.text || "")) : [];
}

// --- who is at the controls ---------------------------------------------

export function isReader(presence) {
  return presence.holder !== null && presence.holder !== undefined && presence.holder !== presence.you;
}

/** What the conversation's head and box say about who is at the controls. */
export function presenceView(presence, current) {
  const reader = isReader(presence);
  const n = presence.here || 0;
  const here = n === 1 ? "1 person here" : n + " people here";
  let who;
  if (!presence.holder) who = "no one has control";
  else if (presence.holder === presence.you) who = "you have control";
  else who = presence.holder + " has control";
  const placeholder = reader
    ? "Reading only: " + presence.holder + " has control"
    : current
      ? "Message millwright about " + current
      : "";
  return { reader, text: here + " · " + who, placeholder };
}

/**
 * What a press of the chat is called when it goes wrong: `not` says that it was
 * not done, `whether` what is not known, and `look` where to look first.
 * @typedef {{ not: string, whether: string, look: string }} Act
 */
/** @type {{ say: Act, choice: Act, move: Act, control: Act }} */
export const ACTS = {
  say: {
    not: "The message was not sent.",
    whether: "It is not known whether the message was sent.",
    look: "Look in the chat before you send it again.",
  },
  choice: {
    not: "The choice was not sent.",
    whether: "It is not known whether the choice was sent.",
    look: "Look in the chat before you choose again. If it no longer waits here, write your choice in the box.",
  },
  move: {
    not: "The queue did not change.",
    whether: "It is not known whether the queue changed.",
    look: "Look at the queue before you move it again.",
  },
  control: {
    not: "Control could not be taken.",
    whether: "It is not known whether you have control.",
    look: "Look who has it before you press again.",
  },
};

const LOOK = / Look before you press again\.$/;
// What a sentence says of itself, so that nothing is said twice or against it.
// What could not be read or asked is no word on the press.
const SAYS_NOT = /\b(?:nothing (?:was|is)|not (?:sent|posted|done))\b/i;
const LOAD = /\bload the page again\b/i;
const SAYS_UNKNOWN = /\bnot known (?:whether|how much)\b|\bis (?:kept|done)\b/i;

/** The answer's title (#2093) as a sentence, or "". */
function titleOf(answer) {
  const title = typeof answer.title === "string" ? answer.title.trim() : "";
  if (!title) return "";
  return title[0].toUpperCase() + title.slice(1) + (/[.!?]$/.test(title) ? "" : ".");
}

/**
 * What the page says of a press that did not go well, by its answer
 * (industry-chat.wire.js): that nothing was done only where that is known.
 * @param {Act} act
 * @param {{ status: number, refused: boolean, answer: { title?: string, holder?: string } }} post
 */
export function saidOf(act, { status, refused, answer }) {
  const title = titleOf(answer);
  if (status === 423) return (title || (answer.holder || "Someone else") + " has control of this chat.") + " " + act.not;
  if (refused) return SAYS_NOT.test(title) ? title : title + " " + act.not;
  if (/look before you press again/i.test(title) && !LOOK.test(title)) return title;
  const why = title.replace(LOOK, "");
  // An answer that says it went well, but not in the words of this page's
  // server: another page's, as when the sign-in has ended.
  const first = why || (status === 200 ? "The answer was not this page's own, as when your sign-in has ended." : "The server answered " + status + ".");
  return first + " " + (SAYS_UNKNOWN.test(first) ? "" : act.whether + " ") + act.look;
}

/**
 * What it says when the row of a choice was not taken away: the choice goes
 * after that, so it was not sent, whatever became of the row.
 */
export function saidOfRow({ status, refused, answer }) {
  if (status === 423 || refused) {
    const why = status === 404 ? { title: "This no longer waits here." } : answer;
    return saidOf(ACTS.choice, { status, refused, answer: why });
  }
  const title = titleOf(answer);
  // Where only a new page helps, nobody is told to press here again.
  if (LOAD.test(title)) return title;
  const why = !title || SAYS_UNKNOWN.test(title) ? "" : title + " ";
  return why + ACTS.choice.not + " Press it again if it still waits.";
}

/**
 * What it says when the row was taken and the message with the choice then
 * failed: there may be no button left to press.
 */
export function saidOfChoice(post) {
  const said = saidOf(ACTS.choice, post);
  if (!post.refused || post.status === 423 || LOAD.test(said)) return said;
  return said + " If it no longer waits here, write your choice in the box.";
}

/** `text`, and what to do first when it asks for a new page, which has nothing of a message that was `begun` in the box and is not kept. */
export function withCopy(text, begun) {
  return begun && LOAD.test(text) ? text + " Copy your message first." : text;
}

/**
 * Why nothing can be pressed in the chat now, or "": a visitor's page, a chat
 * that cannot be read, or somebody else at the controls.
 * @param {{ signIn: string | null, down: boolean, presence: { holder?: string | null, you?: string | null } }} state
 */
export function shutWhy({ signIn, down, presence }) {
  if (signIn !== null) return "Sign in first to do this.";
  if (down) return "Nothing can be sent while the chat cannot be read.";
  return isReader(presence) ? "Reading only: " + presence.holder + " has control" : "";
}

/**
 * The text in the box that was pressed and is not known to be posted, in one
 * factory's chat: its key, the last line of the chat before the press, and whether
 * the chat has shown its words since (`seen`).
 * @typedef {{ factory: string, text: string, key: string, after: number, seen?: boolean }} Try
 */

/** The try of `text` in `tries` whose words the chat has not shown, or a new one. @param {Try[]} tries @returns {Try} */
export function tryOf(tries, factory, text, key, after) {
  return tries.find((t) => t.factory === factory && t.text === text && !t.seen) || { factory, text, key, after };
}

/** `tries` after the press of `one`: with it while its fate is not known. @param {Try[]} tries @param {Try} one */
export function triesAfter(tries, one, open) {
  const others = tries.filter((t) => t.factory !== one.factory || t.text !== one.text);
  return open ? [...others, one] : others;
}

/**
 * The tries that stand while the box of `factory` holds `text`. A key is for the words as
 * they were left in the box: once they were changed or taken out, the same words
 * are a new message, and with the old key it would never be posted.
 * @param {Try[]} tries @param {string | null} factory @param {string} text
 */
export function triesOf(tries, factory, text) {
  return tries.filter((t) => t.factory !== factory || t.text === text.trim());
}

/**
 * Whether the open chat `factory` shows the words of `one`: a line after its
 * press, from the page's person `login`, in the same words. It may be the line of
 * another press of theirs, so it ends the key and no more.
 * @param {Try} one @param {{ seq: number, text: string, from: string }[]} said
 */
export function isPosted(one, factory, said, login) {
  const mine = (from) => login !== "" && from.toLowerCase() === login.toLowerCase();
  return one.factory === factory && said.some((l) => l.seq > one.after && l.text.trim() === one.text && mine(l.from));
}

// --- what a browser tab keeps of the box -------------------------------------

/** The most characters the box takes, and a tab keeps of one. */
export const BOX_MAX = 4000;

/**
 * What the tab keeps for the person of `account`: the words of each factory's box
 * that are not sent, each with the key of its press when it is not known what became
 * of that one. "" where there are none.
 * @param {string} account @param {Map<string, string>} words @param {Try[]} tries
 */
export function draftsText(account, words, tries) {
  const kept = [...words].filter(([, text]) => text.trim() !== "");
  if (kept.length === 0) return "";
  const keyOf = (factory, text) => (text.length > BOX_MAX ? undefined : tries.find((t) => t.factory === factory && t.text === text.trim())?.key);
  return JSON.stringify({ account, words: kept.map(([factory, text]) => [factory, text.slice(0, BOX_MAX), keyOf(factory, text) ?? ""]) });
}

/**
 * The same read back for `account`: nothing when it is of another one, or no
 * draft. The words go with their old key, also once the chat shows them: they are
 * the words of that press and not a new message, until they are changed.
 * @param {unknown} stored @param {string} account
 * @returns {{ words: Map<string, string>, tries: Try[] }}
 */
export function draftsOf(stored, account) {
  const none = { words: new Map(), tries: [] };
  const v = /** @type {{ account?: unknown, words?: unknown } | null} */ (stored);
  if (!account || v?.account !== account || !Array.isArray(v.words)) return none;
  const rows = v.words.filter((r) => Array.isArray(r) && r.length === 3 && r.every((x) => typeof x === "string"));
  return {
    words: new Map(rows.map(([factory, text]) => [factory, text.slice(0, BOX_MAX)])),
    tries: rows.filter(([, , key]) => key).map(([factory, text, key]) => ({ factory, text: text.trim(), key, after: Infinity })),
  };
}
