// The one way a press leaves a page (tehas-app/tehas-interface#149). A page
// names once whom it was drawn for, in `data-login`: on the shell's bar, or on
// the page's own root where it has no bar. A press goes with the session the
// browser has at that moment, which is another person's after a change in
// another tab. So every press names the page's person in a header, and the
// server that holds the session refuses with a 409 when it is not who is signed
// in now. The header gives no right to anything.
//
// Every request of a page's script that is no read goes through `press` or
// `send`, which add the header; tests/it/presses.rs holds that none goes past
// them.
import { press as kitPress } from "../../../vendor/tehas/host/fun/kit/press.js";
import { headersOf } from "../../../vendor/tehas/host/fun/kit/request.js";
/** @import { PressAnswer, PressOptions } from "../../../vendor/tehas/host/fun/kit/press.js" */

export const LOGIN_HEADER = "x-industry-login";

/** Whom the page was drawn for, or "" for nobody. @returns {string} */
export function pageLogin() {
  if (typeof document === "undefined") return "";
  const part = /** @type {HTMLElement | null} */ (document.querySelector("[data-login]"));
  return part?.dataset?.login ?? "";
}

/** The header that names the page's person, or none for a page drawn for nobody. @returns {Record<string, string>} */
function named() {
  const login = pageLogin();
  return login ? { [LOGIN_HEADER]: login } : {};
}

/**
 * The kit's press, in the name of the page's person.
 * @param {string} src
 * @param {PressOptions} [options]
 * @returns {Promise<PressAnswer>}
 */
export function press(src, options = {}) {
  return kitPress(src, { ...options, headers: () => ({ ...headersOf(options.headers), ...named() }) });
}

/**
 * A fetch, in the name of the page's person unless it is a read.
 * @param {string} url
 * @param {RequestInit & { headers?: Record<string, string> }} [init]
 * @returns {Promise<Response>}
 */
export function send(url, init = {}) {
  const read = ["GET", "HEAD"].includes((init.method ?? "GET").toUpperCase());
  return globalThis.fetch(url, read ? init : { ...init, headers: { ...init.headers, ...named() } });
}
