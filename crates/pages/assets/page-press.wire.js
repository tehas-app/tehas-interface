// The one way a press leaves a page (tehas-app/tehas-interface#149). A page
// names once whom it was drawn for, in `data-login` and, where it is known, the
// number of their account in `data-account`: on the shell's bar, or on the page's
// own root where it has no bar. A press goes with the session the
// browser has at that moment, which is another person's after a change in
// another tab. So every press names the page's person in a header, and the
// server that holds the session refuses with a 409 when it is not who is signed
// in now. The header gives no right to anything.
//
// A browser may send a press again by itself when the connection ends before the
// answer. So a page of the Interface's program, which has the mark of the
// program's run in `data-run`, gives each press an id in a second header. The
// program knows a press that comes twice by it and does it once.
//
// Every request of a page's script goes through `press`, `send` or `ask`, or is a
// stream (page-stream.render.js), and each names the person; tests/it/presses.rs
// holds that none goes past them.
import { cover } from "./page-cover.render.js";
import { PressError, press as kitPress } from "../../../vendor/tehas/host/fun/kit/press.js";

export { PressError };

export const LOGIN_HEADER = "x-industry-login";
export const ACCOUNT_HEADER = "x-industry-account";
export const PRESS_HEADER = "x-industry-press";
// The server's own word, `true`, on each 409 by which it says that somebody else than
// the page's person is signed in now. No other 409 has it.
export const OTHER_PERSON_HEADER = "x-industry-other-person";

// How long a page waits for the answer to a press, its body included. The
// program gives a body more time to arrive, so on a slow line it is the page that
// gives up. A connection may also end with no sign to the browser. Either way the
// press is one of which nothing is known, and the page says so.
export const PRESS_MS = 160000;

/** Whom the page was drawn for, or "" for nobody. @returns {string} */
export function pageLogin() {
  if (typeof document === "undefined") return "";
  const part = /** @type {HTMLElement | null} */ (document.querySelector("[data-login]"));
  return part?.dataset?.login ?? "";
}

/** The number of the account the page was drawn for, or "" where the page has none. @returns {string} */
export function pageAccount() {
  if (typeof document === "undefined") return "";
  const part = /** @type {HTMLElement | null} */ (document.querySelector("[data-account]"));
  return part?.dataset?.account ?? "";
}

/** A new id for one press, or no header on a page with no mark. @returns {Record<string, string>} */
function numbered() {
  if (typeof document === "undefined") return {};
  const run = /** @type {HTMLElement | null} */ (document.querySelector("[data-run]"))?.dataset?.run;
  if (!run) return {};
  const id = Array.from(crypto.getRandomValues(new Uint8Array(16)), (b) => b.toString(16).padStart(2, "0")).join("");
  return { [PRESS_HEADER]: run + "-" + id };
}

/** The headers that name the page's person, or none for a page drawn for nobody. A stream has them too (page-stream.render.js). @returns {Record<string, string>} */
export function named() {
  if (covered) return covered;
  const login = pageLogin();
  const account = pageAccount();
  return { ...(login && { [LOGIN_HEADER]: login }), ...(account && { [ACCOUNT_HEADER]: account }) };
}

// Where a page that loads itself anew says why, for the page that comes: what it had
// asked, and whom it named. That page takes it out as it begins, so a doubled or a
// restored tab has none of it.
const ANEW = "industry-page:anew";

/** The load that made this page, or null where it was no such load, or it was answered well since. @type {{ by: string, who: string } | null} */
let before = taken();

function taken() {
  try {
    const mark = sessionStorage.getItem(ANEW);
    sessionStorage.removeItem(ANEW);
    return mark ? JSON.parse(mark) : null;
  } catch {
    return null;
  }
}

/** What the page before this one had asked, or null. */
export function loadedFor() {
  return before?.by ?? null;
}

/** @param {string} url */
const byOf = (url) => url.split("?")[0];

/** Whom the page named, once it shows the sentence alone. @type {Record<string, string> | null} */
let covered = null;

/**
 * The page's own `url` was refused since somebody else is signed in now. The page is
 * loaded anew by `load`, before anything of the other person is drawn into it. Where
 * it was loaded for that just now and names the same person still, another load does
 * not help: it shows one sentence, with nothing else of the page, and rests.
 * @param {string} url @param {() => void} [load]
 */
function toAnother(url, load = () => location.reload()) {
  const who = JSON.stringify(named());
  if (covered || who === "{}") return;
  try {
    if (before?.who !== who) {
      sessionStorage.setItem(ANEW, JSON.stringify({ by: byOf(url), who }));
      return load();
    }
  } catch {
    // The tab keeps nothing, so nothing would end the loads.
  }
  covered = named();
  cover(location.pathname + location.search);
}

/** `url` was answered for the page's own person. @param {string} url */
function toItsOwn(url) {
  if (before?.by === byOf(url)) before = null;
}

// The event of the window that has the page ask whose it is (page-held.js).
export const WHOSE = "industry-page:whose";

/** Whether that was so before the page could hear it. */
export let whoseAsked = false;

/** Has the page ask whose it is now, for one that cannot tell by an answer of its own. */
export function askWhose() {
  whoseAsked = true;
  window.dispatchEvent(new Event(WHOSE));
}

/**
 * The one way a page's script reads, in the name of the page's person. A 409 with
 * OTHER_PERSON_HEADER says that somebody else is signed in now.
 * @param {string} url
 * @param {RequestInit & { headers?: Record<string, string> }} [init]
 * @param {{ fetch?: typeof globalThis.fetch, load?: () => void }} [how]
 * @returns {Promise<Response>}
 */
export async function ask(url, init = {}, { fetch = globalThis.fetch, load } = {}) {
  // The page rests.
  if (covered) return new Promise(() => {});
  const answer = await fetch(url, { ...init, headers: { ...init.headers, ...named() } });
  if (answer.status === 409 && answer.headers.get(OTHER_PERSON_HEADER) === "true") toAnother(url, load);
  else if (answer.ok) toItsOwn(url);
  return answer;
}

/**
 * The kit's press, in the name of the page's person.
 * @type {typeof kitPress}
 */
export function press(src, options = {}) {
  const { headers } = options;
  const own = typeof headers === "function" ? headers() : headers;
  return kitPress(src, { signal: AbortSignal.timeout(PRESS_MS), ...options, headers: { ...own, ...named(), ...numbered() } });
}

/**
 * A fetch, in the name of the page's person. A read goes by [`ask`].
 * @param {string} url
 * @param {RequestInit & { headers?: Record<string, string> }} [init]
 * @returns {Promise<Response>}
 */
export function send(url, init = {}) {
  const read = ["GET", "HEAD"].includes((init.method ?? "GET").toUpperCase());
  if (read) return ask(url, init);
  return globalThis.fetch(url, { ...init, headers: { ...init.headers, ...named(), ...numbered() } });
}
