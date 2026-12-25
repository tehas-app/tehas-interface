// The chat page: a tab per factory, its conversation on the left and its
// queue on the right. Everything shown comes from the server: the lines and
// the queue over one event stream per open tab, and a drag or a message is
// sent and then drawn from the server's answer, never from a guess.
//
// This is the page's controller. It lays out the page's three islands (the
// bar with the tabs, the conversation and the queue), reads the factories,
// follows the open tab's stream and the address bar, and writes what comes
// into the page store (industry-chat.state.js). The islands draw the store
// in Solid and post what a person does; text from GitHub or pi is bound as
// text there, so a title or a reply that holds markup is shown as that text.

import { Kit } from "./kit.js";
import "./industry-chat-bar.js";
import "./industry-chat-queue.js";
import "./industry-chat-talk.js";
import { resetPage } from "../../../vendor/tehas/host/fun/kit/state.js";
import { boxTouched, follow, provide, shows, useChat } from "./industry-chat.state.js";
import * as Talk from "./industry-chat-talk.model.js";
import { events, readFactories, readWaits, viewerId } from "./industry-chat.wire.js";
import { pageLogin } from "./page-press.wire.js";
import { SOON, passes, pause, spread } from "./page-stream.model.js";

export const Chat = (() => {
  const { el } = Kit;
  // How soon the list is read again while it may miss a tab.
  const STILL_ASKING = 5000;
  const ISLANDS = ["industry-chat-bar", "industry-chat-talk", "industry-chat-queue"];

  // Resolves when every island in `root` has drawn.
  function mounted(root) {
    const drawn = () => ISLANDS.every((name) => root.querySelector(name + "[data-tehas-mounted]"));
    if (drawn()) return Promise.resolve();
    return new Promise((resolve) => {
      const watch = new MutationObserver(() => {
        if (!drawn()) return;
        watch.disconnect();
        resolve(undefined);
      });
      watch.observe(root, { subtree: true, attributes: true, attributeFilter: ["data-tehas-mounted"] });
    });
  }

  // An island's element, laid out as its children (kit.css) until it draws.
  function island(name, attrs) {
    const e = document.createElement(name);
    e.setAttribute("data-tehas-island", "contents");
    for (const [k, v] of Object.entries(attrs)) if (v) e.setAttribute(k, v);
    return e;
  }

  function start(env) {
    const root = env.root;
    const host = env.location.host;
    // chat.<domain>: the other names are under the same domain.
    const domain = host.split(".").slice(1).join(".");
    const me = viewerId(env.session);
    // Who is signed in, as the server wrote it into the page.
    const login = pageLogin();

    // The page's state starts anew with each start.
    resetPage();
    provide({ env, me });
    const chat = useChat();
    const { state, actions } = chat;

    const bar = island("industry-chat-bar", { domain, login });
    root.replaceChildren(
      el(
        "header",
        { class: "topbar" },
        el(
          "div",
          { class: "mark", title: (domain || host).replace(/:[0-9]+$/, "") },
          el("img", { src: "/favicon.svg", alt: "", width: 26, height: 26 }),
          el("img", { class: "wordmark", src: "/tehas-logotype.svg", alt: "tehas", width: 92, height: 26 }),
          el("small", { text: "industry" }),
        ),
        bar,
      ),
      el(
        "main",
        { class: "layout" },
        island("industry-chat-talk", {}),
        island("industry-chat-queue", {}),
      ),
    );

    // Opens tab `name`, at line `seq` when one is given. A tab the person
    // opens adds an address to the history (`push`); an open the address
    // itself asked for (the first one at boot, back or forward, a pasted
    // link) only rewrites the address it is on, so back leaves in one step
    // and forward is kept.
    function open(name, seq, push) {
      try {
        env.local.setItem("tab", name);
      } catch (_) {
        // The last tab is a convenience; without storage the first one opens.
      }
      // The tab is an address the shell owns (spec 5's table, #2285's
      // trail): the path names the open factory, so an address copied or
      // reloaded comes back to this tab and not to the first one.
      try {
        const hash = seq ? Talk.hashOf(name, seq) : "";
        const to = "/chat/" + encodeURIComponent(name) + hash;
        if (push) window.history.pushState(null, "", to);
        else window.history.replaceState(null, "", to);
      } catch (_) {
        // A host that takes no path keeps the tab open all the same.
      }
      actions.opened(name, seq);
      actions.tabs({ come: null });
      // A linked line is read from a little before it, however old it is.
      const from = seq ? "&after=" + Math.max(0, seq - Talk.CONTEXT - 1) : "&tail=" + Talk.SHOWN_MAX;
      follow(events(me, name, from), streamCame);
    }

    // A tab pressed in the bar.
    root.addEventListener("industry-chat-bar:open", (e) => {
      const { name } = /** @type {CustomEvent} */ (e).detail;
      // The line that the address named with it.
      const seq = name === state.tabs.come ? wanted.find((t) => t.name === name)?.seq : undefined;
      choose(name, seq, true);
    });

    // A tab the person opens: after that the page opens none by itself.
    function choose(name, seq, push) {
      instead = null;
      open(name, seq, push);
    }

    // A choice whose message failed: the talk island asks what waits again,
    // and the page reads it, so the island reads nothing from the server.
    root.addEventListener("industry-chat-talk:stale", async () => {
      const keep = state.current;
      const rows = await readWaits(env, me, keep);
      if (rows && keep === state.current) actions.waits(rows);
    });

    // Whether industry has still to say for the first time all that the person
    // may read. The page's own line says it where the server wrote one.
    let asking = true;

    // The tabs there are, and their names.
    let listed = [];
    let names = [];
    // The tabs the address names, best first, and the tab that was opened in
    // their place when none of them was there.
    let wanted = [];
    let instead = null;

    // The list as it was read. What was listed stays while industry is finding
    // out again: a tab does not go for the length of a question.
    function tabs({ list, open }) {
      const had = open ? listed.filter((f) => !list.some((g) => g.name === f.name)) : [];
      listed = [...list, ...had];
      if (had.length > 0) listed.sort((a, b) => (a.name < b.name ? -1 : 1));
      names = listed.map((f) => f.name);
      actions.factories(listed);
      asking = asking && open;
      const none = state.current === null && listed.length === 0;
      const said = open && document.querySelector(".shell-few") !== null;
      actions.tabs({ asking: (asking || (none && open)) && !said, none: none && !open });
    }

    // One look at a time is under way beside the regular ones: soon at first,
    // while industry is still finding out.
    let looks = 0;
    let looking = false;
    const soon = () => looks < 6;
    function lookSoon() {
      if (looking || !soon()) return;
      looking = true;
      looks += 1;
      env.later(() => {
        looking = false;
        refreshDots();
      }, STILL_ASKING);
    }

    const wantedNow = () => wanted.find((t) => names.includes(t.name));

    // The tab the address named has come after another was opened. It opens by
    // itself only while the person has not touched the box; else its tab is marked,
    // and is theirs to press.
    function wantedCame() {
      const tab = instead === null ? undefined : wantedNow();
      if (!tab) return;
      instead = null;
      if (boxTouched()) actions.tabs({ come: tab.name });
      else open(tab.name, tab.seq);
    }

    // The sign-in has ended: a list that is refused so is asked for no more, and the
    // page says so. A stream that opens after it was asked for (`opens`) shows that
    // the page's person is signed in again, and the list goes on.
    let over = false;
    let opens = 0;
    function streamCame() {
      opens += 1;
      if (!over) return;
      over = false;
      looks = 0;
      actions.tabs({ over });
      refreshDots();
    }

    async function refreshDots() {
      if (over) return;
      const before = opens;
      try {
        const keep = state.current;
        const read = await readFactories(env, me);
        if (keep === state.current) {
          tabs(read);
          wantedCame();
        }
        if (read.open) lookSoon();
      } catch (e) {
        // The dots wait for the next read.
        if (/** @type {{ status?: number }} */ (e).status !== 401) return;
        if (opens !== before) return refreshDots();
        over = true;
        actions.tabs({ over });
      }
    }

    // The factories at the start, asked for until the server has an answer. The
    // page says meanwhile why it is empty. Null is a refusal, which it says too.
    async function firstFactories() {
      let heard = false;
      let failures = 0;
      const share = spread(Math.random());
      env.later(() => heard || actions.slow(), SOON);
      for (;;) {
        try {
          const read = await readFactories(env, me);
          heard = true;
          actions.heard("open", null);
          return read;
        } catch (e) {
          heard = true;
          // No status is no answer.
          const { status = 0 } = /** @type {{ status?: number }} */ (e);
          const refused = status > 0 && !passes(status);
          // The list is for who is signed in.
          if (status === 401 && !login) {
            // With the line a link names, which only the address bar has.
            const here = (env.location.pathname || "/chat") + (env.location.hash || "");
            actions.unsigned("/auth/signin?back=" + encodeURIComponent(here));
          } else actions.heard(refused ? "ended" : "waits", e);
          if (refused) return null;
          failures += 1;
          await new Promise((next) => env.later(() => next(undefined), pause(failures, share)));
        }
      }
    }

    const ready = (async () => {
      const drawn = mounted(root);
      await begin();
      await drawn;
    })();

    // Opens the first tab. Where there is none yet the page says why, and looks
    // again by itself: soon while industry is still finding out what the person
    // may read, and later in case that changes.
    async function begin() {
      const read = await firstFactories();
      if (read === null) {
        // Nothing comes by itself any more.
        actions.tabs({ asking: false, none: false });
        return;
      }
      tabs(read);
      if (read.list.length === 0) {
        const next = read.open && soon() ? STILL_ASKING : 30000;
        looks += 1;
        env.later(begin, next);
        return;
      }
      if (read.open) lookSoon();
      let kept = null;
      try {
        kept = env.local.getItem("tab");
      } catch (_) {
        kept = null;
      }
      // The address first: a path under /chat/ names the tab to open
      // (the shell's own spelling for a tab, spec 5's table).
      wanted = [Talk.target(env.location.hash), { name: tabOfPath(env.location.pathname) }];
      const tab = wantedNow();
      if (tab) open(tab.name, tab.seq);
      else {
        instead = names.includes(kept) ? kept : names[0];
        open(instead);
      }
      env.every(refreshDots, 30000);
      // The address owns the tab the other way too: back and forward walk
      // the tabs the bar pushed (spec 5's table, #2285's trail).
      window.addEventListener("popstate", () => {
        const name = tabOfPath(env.location.pathname);
        if (!names.includes(name)) return;
        instead = null;
        if (name !== state.current) choose(name);
      });
      // A link to a line of this page, followed or pasted in the address bar.
      env.onHash(() => {
        const t = Talk.target(env.location.hash);
        if (!names.includes(t.name)) return;
        instead = null;
        if (t.name === state.current && t.seq !== null && shows(state, t.seq)) {
          actions.mark(t.seq);
          return;
        }
        if (t.name !== state.current || t.seq !== null) choose(t.name, t.seq);
      });
    }

    return { ready };
  }

  // The tab a /chat/<name> path names, or "" when it names none. A
  // malformed escape (/chat/%) names no tab rather than stopping the page.
  function tabOfPath(pathname) {
    const m = /^\/chat\/([^/?]+)/.exec((pathname || "").replace(/^\/w(?=\/|$)/, ""));
    if (!m) return "";
    try {
      return decodeURIComponent(m[1]);
    } catch (_) {
      return "";
    }
  }

  const { WARNING, SHOWN_MAX, WAITS_HEAD, CHOICES, parseWaits, waitsOf, answerText } = Talk;
  return { start, WARNING, SHOWN_MAX, WAITS_HEAD, CHOICES, parseWaits, waitsOf, answerText };
})();

// Storage can be blocked, and then even reading the property throws.
function chatStorage(get) {
  try {
    const s = get();
    if (s) return s;
  } catch (_) {
    // Blocked: a stand-in that keeps nothing, so the page still works.
  }
  return { getItem: () => null, setItem: () => {} };
}

// The clipboard API is there only on https; elsewhere a selected field is
// copied the old way. The field is hidden by its class (chat.css).
function chatClipboard() {
  if (navigator.clipboard) return navigator.clipboard;
  return {
    writeText: async (text) => {
      const field = document.createElement("textarea");
      field.value = text;
      field.setAttribute("readonly", "");
      field.className = "copy-field";
      document.body.append(field);
      field.select();
      const done = document.execCommand("copy");
      field.remove();
      if (!done) throw new Error("not copied");
    },
  };
}

if (typeof document !== "undefined") {
  const app = document.getElementById("app");
  if (app && app.hasAttribute("data-start")) {
    Chat.start({
      root: app,
      fetch: window.fetch.bind(window),
      session: chatStorage(() => window.sessionStorage),
      local: chatStorage(() => window.localStorage),
      location: window.location,
      confirm: window.confirm.bind(window),
      every: window.setInterval.bind(window),
      later: window.setTimeout.bind(window),
      clipboard: chatClipboard(),
      onHash: (fn) => window.addEventListener("hashchange", fn),
      frame: window.requestAnimationFrame.bind(window),
    });
  }
}
