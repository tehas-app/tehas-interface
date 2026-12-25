// The one way a page follows a stream (tehas-app/tehas-interface#108): the
// kit's stream (kit/stream.js), with the waits, the ends and the words of
// page-stream.model.js. While the server does not answer, the page asks again,
// after longer and longer waits; a refusal ends it. The page is told what the
// stream does and says it. It draws nothing itself, and is a render file only
// because it holds a root of the kit's Solid.
//
// Each time it asks, it names the page's person, as a press does: the session is
// the browser's of that moment, which is another person's after a change in another
// tab. The server opens no stream for a page of somebody else, and the page is
// loaded anew.
import { createEffect, createRoot, getOwner, onCleanup } from "../../../vendor/tehas/host/fun/kit/vendor/solid.js";
import { stream } from "../../../vendor/tehas/host/fun/kit/stream.js";
import { AGAIN, FIRST, HIDDEN, HIDDEN_AFTER, LONGEST, SOON, ends, isAnothers, spread } from "./page-stream.model.js";
import { named, pageLogin, toAnother, toItsOwn } from "./page-press.wire.js";

/**
 * What a page hears of its stream: "open"; "late", a try that takes long;
 * "waits", one that failed, with the kit's error, and is made again; "ended", a
 * refusal, with the error; "last", the server's last word on the stream, with
 * its text. The stream is asked for no more after the last two.
 * @typedef {"open" | "late" | "waits" | "ended" | "last"} Heard
 * @typedef {NonNullable<NonNullable<Parameters<typeof stream>[1]>["on"]>} On
 * @typedef {Parameters<On>[0]} StreamEvent
 */

// What an EventSource sends.
const EVENTS = { Accept: "text/event-stream", "Cache-Control": "no-cache" };

/**
 * Follows the stream at `src` until `stop`, or until the root it is called in
 * goes. `on` gets each event, `heard` what the stream does. `later` is the
 * page's timer for what takes long, and `anew` loads the page.
 * @param {string} src
 * @param {{ on: (e: StreamEvent) => void, heard: (now: Heard, why: unknown) => void, later?: (fn: () => void, ms: number) => unknown, anew?: () => void }} page
 * @returns {{ stop: () => void }}
 */
export function follow(src, { on, heard, later = (fn, ms) => setTimeout(fn, ms), anew = () => location.reload() }) {
  const share = spread(Math.random());
  const wait = Math.round(FIRST * share);
  // The connection now: its stream, and the disposer of its root.
  let live = /** @type {ReturnType<typeof stream> | null} */ (null);
  let drop = () => {};
  let over = false;
  let failures = 0;
  // Whether the page was told something else than that the stream is late or
  // open since it opened.
  let told = false;
  // The next try of a hidden page.
  let resting = 0;
  // The last event's id, which a new connection after such a rest names, as the
  // kit does after its own waits.
  let last = "";

  const options = {
    headers: () => ({ ...EVENTS, ...named(), ...(last && { "Last-Event-ID": last }) }),
    end: (status, type) => ends(status, type, pageLogin() === ""),
    retry: wait,
    max: Math.round(LONGEST * share),
    ended: wait,
    broken: /** @type {const} */ ("end"),
    // A hidden page asks again too, so that a hidden tab stays counted as here;
    // `rest` makes its waits long.
    hidden: /** @type {const} */ ("live"),
    on: (/** @type {StreamEvent} */ e) => {
      if (over) return;
      if (e.id) last = e.id;
      if (e.type !== "failed" || e.data?.last !== true) return on(e);
      stop();
      heard("last", String(e.data.error || ""));
    },
  };

  function open() {
    clearTimeout(resting);
    resting = 0;
    createRoot((dispose) => {
      drop = dispose;
      const mine = (live = stream(src, options));
      createEffect(
        () => ({ now: mine.state(), error: mine.error() }),
        ({ now, error }) => {
          if (live === mine) is(now, error);
        },
      );
    });
  }

  function close() {
    const dispose = drop;
    live = null;
    drop = () => {};
    dispose();
  }

  /** @param {ReturnType<ReturnType<typeof stream>["state"]>} now @param {unknown} error */
  function is(now, error) {
    if (now === "connecting") return lateIn(AGAIN);
    if (now === "open") toItsOwn(src);
    if (now === "closed") {
      stop();
      if (isAnothers(error)) toAnother(src, anew);
      return heard("ended", error);
    }
    failures = now === "open" ? 0 : failures + 1;
    told = now !== "open";
    heard(now === "open" ? "open" : "waits", error);
    if (now === "error" && document.hidden && failures >= HIDDEN_AFTER) rest();
  }

  // Says in `ms` that the stream is late, if it still is not open and nothing
  // was said of why.
  function lateIn(ms) {
    const mine = live;
    later(() => {
      if (mine && live === mine && mine.state() === "connecting" && !told) heard("late", null);
    }, ms);
  }

  // A page that nobody looks at leaves a server alone that does not answer.
  function rest() {
    close();
    resting = setTimeout(open, HIDDEN * share);
  }

  // Shown again, it asks at once.
  function shown() {
    if (over || document.hidden) return;
    if (resting) open();
    else if (live?.state() === "error") live.reconnect();
  }

  function stop() {
    if (over) return;
    over = true;
    clearTimeout(resting);
    document.removeEventListener("visibilitychange", shown);
    close();
  }

  if (getOwner()) onCleanup(stop);
  document.addEventListener("visibilitychange", shown);
  open();
  lateIn(SOON);
  return { stop };
}
