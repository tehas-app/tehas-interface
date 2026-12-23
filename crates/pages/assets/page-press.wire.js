// The one way a press leaves a page (tehas-app/tehas-interface#149). A page
// names once whom it was drawn for, in `data-login`: on the shell's bar, or on
// the page's own root where it has no bar. A press goes with the session the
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
// Every request of a page's script that is no read goes through `press` or
// `send`, which add the headers; tests/it/presses.rs holds that none goes past
// them.
import { PressError, press as kitPress } from "../../../vendor/tehas/host/fun/kit/press.js";

export { PressError };

export const LOGIN_HEADER = "x-industry-login";
export const PRESS_HEADER = "x-industry-press";

// How long a page waits for the answer to a press: a little longer than the
// program works on one. A connection may end with no sign to the browser, and
// then the press is one of which nothing is known.
export const PRESS_MS = 160000;

/** Whom the page was drawn for, or "" for nobody. @returns {string} */
export function pageLogin() {
  if (typeof document === "undefined") return "";
  const part = /** @type {HTMLElement | null} */ (document.querySelector("[data-login]"));
  return part?.dataset?.login ?? "";
}

/** A new id for one press, or no header on a page with no mark. @returns {Record<string, string>} */
function numbered() {
  if (typeof document === "undefined") return {};
  const run = /** @type {HTMLElement | null} */ (document.querySelector("[data-run]"))?.dataset?.run;
  if (!run) return {};
  const id = Array.from(crypto.getRandomValues(new Uint8Array(16)), (b) => b.toString(16).padStart(2, "0")).join("");
  return { [PRESS_HEADER]: run + "-" + id };
}

/** The header that names the page's person, or none for a page drawn for nobody. @returns {Record<string, string>} */
function named() {
  const login = pageLogin();
  return login ? { [LOGIN_HEADER]: login } : {};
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
 * A fetch, in the name of the page's person unless it is a read.
 * @param {string} url
 * @param {RequestInit & { headers?: Record<string, string> }} [init]
 * @returns {Promise<Response>}
 */
export function send(url, init = {}) {
  const read = ["GET", "HEAD"].includes((init.method ?? "GET").toUpperCase());
  return globalThis.fetch(url, read ? init : { ...init, headers: { ...init.headers, ...named(), ...numbered() } });
}
