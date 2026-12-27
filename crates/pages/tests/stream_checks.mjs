// What every page does with its stream (assets/page-stream.render.js), checked
// in a browser by the test page of each: the same checks for the chat, a ticket
// and the token panel, by a clock that the test moves.

// The window's timers from 100 ms on wait for `advance`; the shorter ones run
// as they are. Each due timer runs at its own moment, and what it asked for is
// answered before the next.
export function testClock() {
  const real = { set: window.setTimeout, clear: window.clearTimeout, every: window.setInterval };
  const due = new Map();
  let now = 0;
  let ids = 1e9;
  const later = (fn, ms) => {
    due.set(++ids, { at: now + ms, fn });
    return ids;
  };
  window.setTimeout = (fn, ms = 0, ...rest) => (ms < 100 ? real.set.call(window, fn, ms, ...rest) : later(() => fn(...rest), ms));
  window.clearTimeout = (id) => (due.delete(id) ? undefined : real.clear.call(window, id));
  window.setInterval = (fn, ms) => {
    const again = () => {
      later(again, ms);
      fn();
    };
    return later(again, ms);
  };
  const settle = async () => {
    for (let i = 0; i < 4; i++) await new Promise((r) => real.set.call(window, r, 0));
  };
  return {
    now: () => now,
    settle,
    async advance(ms) {
      const end = now + ms;
      await settle();
      for (;;) {
        const next = [...due].filter(([, t]) => t.at <= end).sort(([, a], [, b]) => a.at - b.at)[0];
        if (!next) break;
        due.delete(next[0]);
        now = next[1].at;
        next[1].fn();
        await settle();
      }
      now = end;
    },
    restore() {
      Object.assign(window, { setTimeout: real.set, clearTimeout: real.clear, setInterval: real.every });
    },
  };
}

const MINUTE = 60000;
const problem = (status, title) => new Response(JSON.stringify({ status, title }), { status, headers: { "Content-Type": "application/problem+json" } });

// The server of a page's stream: `mode` is "open", "down" (no connection), or
// the status and the title of an answer. `asks` has the time of each request.
function streamServer(clock) {
  const enc = new TextEncoder();
  const server = {
    mode: /** @type {"open" | "down" | [number, string]} */ ("open"),
    asks: /** @type {number[]} */ ([]),
    ids: /** @type {(string | undefined)[]} */ ([]),
    out: /** @type {ReadableStreamDefaultController | null} */ (null),
    // Whether a request gets no answer at all.
    hangs: false,
    /** @param {RequestInit} [init] */
    answer(init) {
      server.asks.push(clock.now());
      server.ids.push(/** @type {Record<string, string>} */ (init?.headers || {})["Last-Event-ID"]);
      if (server.hangs) return new Promise((_, no) => init?.signal?.addEventListener("abort", () => no(init.signal?.reason)));
      if (server.mode === "down") return Promise.reject(new TypeError("Failed to fetch"));
      if (server.mode !== "open") return Promise.resolve(problem(...server.mode));
      const body = new ReadableStream({ start: (c) => (server.out = c) });
      return Promise.resolve(new Response(body, { status: 200, headers: { "Content-Type": "text/event-stream" } }));
    },
    send: (text) => server.out?.enqueue(enc.encode(text)),
    breaks: () => server.out?.error(new TypeError("network error")),
    ends: () => server.out?.close(),
  };
  return server;
}

function must(ok, what) {
  if (!ok) throw new Error(what);
}

function hide() {
  Object.defineProperty(document, "hidden", { configurable: true, get: () => true });
  document.dispatchEvent(new Event("visibilitychange"));
}
function show() {
  delete document.hidden;
  document.dispatchEvent(new Event("visibilitychange"));
}

/**
 * The checks, by name. `start` opens the page, whose requests for its stream
 * `answer` answers, and gives the element of the line that says that the page
 * is not up to date, or null; `stop` is called after each check. `stale` is how
 * that line begins once the page was read, `view` the text of the events that
 * fill the page, `out` what the line begins with after a sign-out, `refused` how
 * it ends after a refusal.
 * @param {{ start: (answer: (init?: RequestInit) => Promise<Response>) => Promise<{ line: () => HTMLElement | null }>, stop: () => void, stale: string, view: string, out?: string, refused?: string }} page
 * @returns {Record<string, () => Promise<void>>}
 */
export function streamChecks({ start, stop, stale, view, out = stale + " You are signed out.", refused = " Load the page again to ask once more." }) {
  // Opens the page with its stream open and its view shown.
  const run = (check) => async () => {
    const clock = testClock();
    const random = Math.random;
    try {
      const server = streamServer(clock);
      const { line } = await start(server.answer);
      const said = () => {
        const at = line();
        return !at || at.hidden || getComputedStyle(at).display === "none" ? "" : (at.textContent || "");
      };
      await clock.settle();
      server.send(view);
      await clock.settle();
      must(server.asks.length === 1, "asked " + server.asks.length + " times at the start");
      must(said() === "", "said of a page that is read: " + said());
      await check({ clock, server, said, line });
    } finally {
      show();
      stop();
      Math.random = random;
      clock.restore();
    }
  };
  const asked = (server) => server.asks.length;
  // The waits between the requests after the first `from`.
  const waits = (server, from) => server.asks.slice(from).map((t, i) => t - server.asks[from + i - 1]);

  return {
    a_server_away_for_20_minutes_is_asked_ever_more_seldom_until_it_is_back: run(async ({ clock, server, said, line }) => {
      server.mode = [502, "The code host does not answer."];
      server.ends();
      await clock.advance(10 * MINUTE);
      must(said() === stale + " The code host does not answer. The page keeps trying.", "after 10 min: " + said());
      const at = /** @type {HTMLElement} */ (line());
      const { left, right } = at.getBoundingClientRect();
      must(at.getAttribute("role") === "status" || at.role === "status", "nobody is told of it");
      must(left >= 0 && right <= window.innerWidth && at.scrollWidth <= at.clientWidth, "the line is wider than the window: " + left + " to " + right);
      server.mode = "down";
      await clock.advance(10 * MINUTE);
      must(said() === stale + " The server could not be reached. The page keeps trying.", "after 20 min: " + said());
      const w = waits(server, 1);
      must(w[0] >= 1400 && w[0] <= 2500, "the first wait: " + w[0]);
      const grown = w.slice(1);
      // The time to read a refusal is taken off a wait, by the real clock.
      must(grown.every((ms, i) => i === 0 || ms >= grown[i - 1] - 100), "a wait is shorter than the one before: " + w);
      must(grown[4] >= 22400 && Math.max(...w) <= 37500, "the waits do not grow, or have no end: " + w);
      server.mode = "open";
      await clock.advance(37500);
      must(said() === "", "still said, though it is back: " + said());
      const n = asked(server);
      server.send(view);
      await clock.advance(20 * MINUTE);
      must(asked(server) === n && said() === "", "an open stream was asked for again: " + said());
    }),

    a_broken_connection_is_said_and_begins_with_short_waits_again: run(async ({ clock, server, said }) => {
      for (const _ of [1, 2]) {
        const n = asked(server);
        server.mode = "down";
        server.breaks();
        await clock.settle();
        must(said().startsWith(stale), "nothing is said: " + said());
        await clock.advance(2 * MINUTE);
        const [first, second] = waits(server, n + 1);
        must(first <= 2500 && second <= 5000, "long waits at first: " + waits(server, n + 1));
        server.mode = "open";
        await clock.advance(37500);
        must(said() === "", "still said: " + said());
      }
    }),

    a_server_that_does_not_answer_at_all_is_said: run(async ({ clock, server, said }) => {
      server.hangs = true;
      server.ends();
      await clock.settle();
      must(said() === "", "said at once after an end: " + said());
      await clock.advance(5000);
      must(said() === stale + " The server has not answered yet. The page keeps trying.", "nothing is said: " + said());
      await clock.advance(10 * MINUTE);
      must(said().startsWith(stale) && asked(server) > 5, "after 10 min: " + said());
      server.hangs = false;
      await clock.advance(70000);
      must(said() === "", "still said: " + said());
      // One after a failure does not take the place of why.
      server.mode = [502, "Not now."];
      server.ends();
      await clock.advance(2500);
      server.hangs = true;
      await clock.advance(20000);
      must(said() === stale + " Not now. The page keeps trying.", "written over: " + said());
    }),

    a_sign_out_meanwhile_ends_it_and_is_said: run(async ({ clock, server, said }) => {
      server.mode = [502, "Not now."];
      server.breaks();
      await clock.advance(20 * MINUTE);
      server.mode = [401, "sign in first"];
      await clock.advance(37500);
      must(said().startsWith(out), "said: " + said());
      const n = asked(server);
      hide();
      show();
      await clock.advance(60 * MINUTE);
      must(asked(server) === n, "asked again after a sign-out");
      must(said().startsWith(out) && !said().includes("keeps trying"), "an hour later: " + said());
    }),

    a_refusal_ends_it_and_is_said: run(async ({ clock, server, said }) => {
      server.mode = [403, "You may not read this."];
      server.ends();
      await clock.advance(2500);
      must(said() === stale + " You may not read this." + refused, said());
      await clock.advance(60 * MINUTE);
      must(asked(server) === 2, "asked again after a 403");
    }),

    what_is_gone_ends_it_and_is_said: run(async ({ clock, server, said }) => {
      server.mode = [404, "There is no such thing."];
      server.ends();
      await clock.advance(2500);
      must(said() === stale + " There is no such thing.", said());
      await clock.advance(60 * MINUTE);
      must(asked(server) === 2, "asked again after a 404");
    }),

    the_server_s_last_word_ends_it_and_is_said: run(async ({ clock, server, said }) => {
      // One without the mark is not the end.
      server.send('event: failed\ndata: {"error":"Not this."}\n\n');
      await clock.settle();
      must(said() === "", "taken for the end: " + said());
      server.send('event: failed\ndata: {"error":"It is too large.","last":true}\n\n');
      await clock.settle();
      const words = said();
      must(words.includes("It is too large.") && !words.includes("keeps trying"), "said: " + words);
      // It was let go, so its end is nothing to the page.
      try {
        server.ends();
      } catch {
        // The page closed it.
      }
      hide();
      show();
      await clock.advance(20 * MINUTE);
      must(asked(server) === 1, "asked again after the last word");
      must(said() === words, "20 minutes later: " + said());
    }),

    no_place_for_its_stream_is_said_until_it_has_one: run(async ({ clock, server, said }) => {
      for (const [status, why] of /** @type {[number, string][]} */ ([[503, "Too many live pages are open just now."], [429, "No more live pages can be open for you just now. Close one."]])) {
        server.mode = [status, why];
        server.ends();
        await clock.advance(10 * MINUTE);
        must(said() === stale + " " + why + " The page keeps trying.", status + ": " + said());
        server.mode = "open";
        await clock.advance(37500);
        must(said() === "", status + ", still said: " + said());
      }
    }),

    a_stream_that_ends_every_15_minutes_is_nothing_to_the_reader: run(async ({ clock, server, said }) => {
      // The program's end of a visitor's stream, here of one that says nothing else.
      for (let n = 1; n <= 12; n++) {
        await clock.advance(15 * MINUTE);
        must(asked(server) === n, "asked " + asked(server) + " times before end " + n);
        server.send("event: again\ndata: {}\n\n");
        await clock.settle();
        server.ends();
        for (const ms of [0, 1000, 1500]) {
          await clock.advance(ms);
          must(said() === "", "said after end " + n + ": " + said());
        }
        must(asked(server) === n + 1, "not asked again after end " + n);
      }
    }),

    a_hidden_tab_asks_seldom_and_at_once_when_it_is_shown: run(async ({ clock, server, said }) => {
      server.send("id: 7\nevent: nothing\ndata: {}\n\n");
      await clock.settle();
      hide();
      server.mode = [502, "Not now."];
      server.breaks();
      await clock.advance(MINUTE);
      const soon = asked(server);
      must(soon >= 4 && soon <= 6, "in the first minute: " + soon);
      await clock.advance(60 * MINUTE);
      const n = asked(server) - soon;
      must(n >= 9 && n <= 17, "in an hour: " + n);
      must(said().startsWith(stale), said());
      const before = asked(server);
      server.mode = "open";
      show();
      await clock.settle();
      must(asked(server) === before + 1 && said() === "", "not asked at once: " + said());
      must(server.ids.at(-1) === "7", "it does not name the last event: " + server.ids.at(-1));
      // Between two short waits too.
      server.mode = "down";
      server.breaks();
      await clock.settle();
      hide();
      show();
      await clock.settle();
      must(asked(server) === before + 2, "not asked at once between two tries");
      server.mode = "open";
      await clock.advance(37500);
      must(said() === "", said());
    }),

    pages_that_lost_their_streams_together_come_back_apart: run(async ({ clock, server }) => {
      server.mode = "down";
      server.breaks();
      await clock.advance(5 * MINUTE);
      const share = waits(server, 1)[0] / 2000;
      must(share >= 0.75 && share <= 1.25, "the first wait: " + share);
      const longest = Math.max(...waits(server, 1));
      must(Math.abs(longest - 30000 * share) <= 100, "the longest has another share: " + longest + ", " + share);
    }),
  };
}
