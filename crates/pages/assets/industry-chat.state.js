// The chat page's state, one page store the islands share: the factories
// and the open tab, the conversation, the queue, who is at the controls,
// what waits and what is being dragged. The open tab's event stream
// (page-stream.render.js, followed from here for the page controller, chat.js)
// lands in it through the `event` action, and the controller writes what
// it reads; the islands read it and write only through the actions.
//
// The log is kept in pages of PAGE lines, so a line costs the same however
// many came before it: a new line touches the last page, and the bound
// takes lines from the first.

import { pageStore, release, shared } from "../../../vendor/tehas/host/fun/kit/state.js";
import { LATE, READING, SHOWN_MAX, SIGN_IN, lineView, lineWaits, localNote, lostText, signedOut, thinkingAfter, withCopy } from "./industry-chat-talk.model.js";
import { follow as followStream } from "./page-stream.render.js";

const PAGE = 100;
const SAID_MAX = 50;

/**
 * What the chat page gives its islands to work with: the page's
 * environment, the one the controller builds from the browser (chat.js),
 * and the viewer id as the header the workshop reads. `root` is the
 * element the page is laid out in; `session` and `local` are storages that
 * keep nothing when blocked (chat.js, `chatStorage`); `every`, `later` and
 * `frame` are the browser's timers; `fetch` is its fetch, so a read sends
 * the cookie as the browser sends it.
 * @typedef {{
 *   root: HTMLElement,
 *   fetch: typeof fetch,
 *   session: { getItem(k: string): string | null, setItem(k: string, v: string): void },
 *   local: { getItem(k: string): string | null, setItem(k: string, v: string): void },
 *   location: Location,
 *   confirm: (message: string) => boolean,
 *   every: (fn: () => void, ms: number) => number,
 *   later: (fn: () => void, ms: number) => number,
 *   clipboard: { writeText(text: string): Promise<void> },
 *   onHash: (fn: () => void) => void,
 *   frame: (fn: () => void) => number,
 * }} Env
 * @typedef {{ env: Env, me: string }} Provided
 */

/**
 * What the islands talk to the server with: the page's environment (its
 * fetch for reads, storage, location, confirm, timers and clipboard) and
 * the viewer id. The controller provides it once per page.
 * @param {Provided} value
 */
export function provide(value) {
  release("chat:env");
  shared("chat:env", () => value);
}

/** @returns {Provided} */
export function useEnv() {
  return shared("chat:env", () => {
    throw new Error("the chat's environment is not provided");
  });
}

/** The viewer id as the header the workshop reads (industry-chat.wire.js). */
export const viewerHeaders = () => ({ "X-Viewer": useEnv().me });

const empty = () => ({
  log: { pages: [], next: 0, count: 0 },
  lastSeq: 0,
  wanted: null,
  marked: { seq: null, n: 0 },
  thinking: false,
  q: null,
  activity: {},
  presence: { here: 0, holder: null, you: null },
  waits: [],
  notes: 0,
  // How many of them say what became of a press, which the reader must see.
  told: 0,
  // Why what is shown is not the whole chat, or null; and where one signs in
  // to read it, or null.
  lost: null,
  // Whether the chat was read since it was opened.
  read: false,
  signIn: null,
  // Where who was signed in signs in again, or null.
  again: null,
  // The administrators' last messages in this chat, by whom each is.
  said: [],
  // Whether the chat cannot be read now, so nothing can be pressed: an answer
  // could not be seen.
  down: false,
});

// Whether a message that a new page would not have is begun in the box, in any tab,
// and whether the box or its
// log was touched, as the talk's island knows.
let begun = () => false;
let touched = () => false;

/** @param {{ begun: () => boolean, touched: () => boolean }} box */
export function boxIs(box) {
  ({ begun, touched } = box);
}

/** Whether the person has touched the box: then the page opens no tab by itself. */
export const boxTouched = () => touched();

function append(d, row) {
  const log = d.log;
  let last = log.pages[log.pages.length - 1];
  if (!last || last.rows.length >= PAGE) {
    log.pages.push({ key: log.next, rows: [] });
    log.next += 1;
    last = log.pages[log.pages.length - 1];
  }
  last.rows.push(row);
  log.count += 1;
  while (log.count > SHOWN_MAX && log.pages.length) {
    const first = log.pages[0];
    first.rows.splice(0, 1);
    log.count -= 1;
    if (!first.rows.length) log.pages.splice(0, 1);
  }
}

export const useChat = pageStore("chat", {
  state: () => ({
    factories: [],
    current: null,
    dragged: null,
    tabs: { asking: false, none: false, come: null, over: false },
    // Whether a new page in this browser tab has what is written in the box.
    keeps: false,
    ...empty(),
  }),
  actions: (set) => {
    // Why the open chat is asked for no more, or null.
    let ended = /** @type {unknown} */ (null);
    const actions = {
      factories(list) {
        set((d) => {
          d.factories = list;
        });
      },
      // Tab `name` opens, at line `seq` when one is given: nothing of the
      // tab before it stays.
      opened(name, seq) {
        ended = null;
        set((d) => {
          Object.assign(d, empty());
          d.current = name;
          d.wanted = seq || null;
        });
      },
      line(seq, line, html, nowMs, state) {
        set((d) => {
          if (seq <= d.lastSeq) return;
          d.lastSeq = seq;
          if (line.kind === "question" || line.kind === "admin") {
            const f = d.factories.find((x) => x.name === d.current);
            if (f) f.waiting = line.kind === "question";
          }
          d.thinking = thinkingAfter(line, d.thinking);
          if (line.kind === "admin") {
            d.said = [...d.said, { seq, text: String(line.text || ""), from: String(line.from || "") }].slice(-SAID_MAX);
          }
          const row = lineView(seq, line, html, d.current, nowMs, document.body.dataset.adapter, state);
          if (!row) return;
          append(d, row);
          // A report is where what waits is said, so the deck shows at once
          // from the reply that says it. The server holds the same rows and
          // sends them to every window, so this is a repaint, not a second
          // source of truth.
          const rows = lineWaits(line);
          if (rows.length) d.waits = rows;
          if (seq === d.wanted) {
            d.wanted = null;
            d.marked = { seq, n: d.marked.n + 1 };
          }
        });
      },
      // Brings line `seq` into view and marks it.
      mark(seq) {
        set((d) => {
          d.marked = { seq, n: d.marked.n + 1 };
        });
      },
      note(text) {
        set((d) => {
          d.notes += 1;
          append(d, localNote(d.notes, text));
        });
      },
      // What the page says of the tabs there are (`Tabs`), whichever is open.
      /** @param {Partial<import("./industry-chat-talk.model.js").Tabs>} now */
      tabs(now) {
        set((d) => {
          Object.assign(d.tabs, now);
        });
      },
      // Whether what is written in the box is kept. What the page says of it is
      // said anew.
      keeps(on) {
        set((d) => {
          d.keeps = on;
          if (ended) d.lost = lostText(true, ended, d.read, on);
        });
      },
      // What became of a press in tab `at`, which may be left by now. Where a new
      // page has nothing of the box, its words are copied before that.
      tell(at, text) {
        const said = withCopy(text, begun());
        actions.note(at === useChat().state.current ? said : at + ": " + said);
        set((d) => {
          d.told += 1;
        });
      },
      // What the chat's stream does, or the read of the factories before it.
      /** @param {import("./page-stream.render.js").Heard} now @param {unknown} why */
      heard(now, why) {
        if (now === "late") return actions.slow();
        if (now === "last") return actions.cut(String(why) || "The rest of this chat cannot be read.");
        ended = now === "ended" ? why || {} : null;
        const here = useEnv().env.location.pathname || "/chat";
        set((d) => {
          d.down = now !== "open";
          d.lost = now === "open" ? null : lostText(now === "ended", why, d.read, d.keeps);
          d.again = !signedOut(now === "ended", why) ? null : d.current === null ? here : "/chat/" + encodeURIComponent(d.current);
        });
      },
      // The open tab's stream is open.
      read() {
        set((d) => {
          d.read = true;
        });
      },
      slow() {
        set((d) => {
          d.down = true;
          if (!d.lost) d.lost = d.read ? LATE : READING;
        });
      },
      // The page is a visitor's, who signs in at `href` to read the chat.
      unsigned(href) {
        set((d) => {
          d.lost = SIGN_IN;
          d.signIn = href;
        });
      },
      // The server's last words on what it cannot send. The chat before it
      // stands, and a press is still answered.
      cut(words) {
        set((d) => {
          d.lost = words;
          d.down = false;
        });
      },
      queue(q) {
        set((d) => {
          d.q = q;
        });
      },
      activity(issues) {
        set((d) => {
          d.activity = issues && typeof issues === "object" ? issues : {};
        });
      },
      presence(p) {
        set((d) => {
          d.presence = { here: p.here, holder: p.holder, you: p.you };
        });
      },
      // A 423: someone else has the controls.
      locked(at, holder) {
        set((d) => {
          if (d.current !== at) return;
          d.presence.holder = holder || d.presence.holder || "someone else";
        });
      },
      took(at) {
        set((d) => {
          if (d.current !== at) return;
          d.presence.holder = d.presence.you;
        });
      },
      thinking(on) {
        set((d) => {
          d.thinking = on;
        });
      },
      waits(rows) {
        set((d) => {
          d.waits = Array.isArray(rows) ? rows : [];
        });
      },
      drag(item) {
        set((d) => {
          d.dragged = item;
        });
      },
      // One event of the open tab's stream, by its name, its data read as
      // JSON by the kit.
      /** @param {import("./page-stream.render.js").StreamEvent} e */
      event(e) {
        const d = e.data;
        if (e.type === "line") actions.line(Number(d.seq), d.line || {}, d.html, Date.now(), d.state);
        else if (e.type === "queue") actions.queue(d);
        else if (e.type === "activity") actions.activity(d && d.issues);
        else if (e.type === "presence") actions.presence(d);
        else if (e.type === "waits") actions.waits(d);
      },
    };
    return actions;
  },
});

/**
 * Follows the event stream at `src`, its events into the store, and stops
 * following the one before: the events of a tab left behind are dropped. While
 * the chat cannot be read the page says so, and why, so that no empty or old
 * log looks whole. `came` is called each time the stream opens.
 * @param {string} src
 * @param {() => void} came
 */
export function follow(src, came) {
  release("chat:live");
  const { actions } = useChat();
  shared("chat:live", () =>
    followStream(src, {
      on: actions.event,
      heard: (now, why) => {
        if (now === "open") actions.read();
        actions.heard(now, why);
        if (now === "open") came();
      },
      later: useEnv().env.later,
      anew: () => useEnv().env.location.reload(),
    }),
  );
}

/** Whether line `seq` is on the page now. */
export function shows(state, seq) {
  return state.log.pages.some((p) => p.rows.some((r) => r.seq === seq));
}
