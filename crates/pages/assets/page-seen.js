// A page drawn before industry knew all that its person may read draws itself
// anew. Industry gives a page what its person may read, and marks each answer
// with one value for that. The page has the value it was drawn by on the shell's
// bar, and the live stream says it as it changes (landing.js). While a line below
// the bar says that something may be missing, the page looks again by itself, also
// where its bar has no such value.
//
// The server draws all of it: this takes the page once more and puts in place
// what differs. What is the same stays as it is, so that a link keeps its focus
// and a framed view goes on.

import { ask } from "./page-press.wire.js";
import { put, same } from "./page-seen.render.js";

const SOON = 5000;
const LATER = 30000;
const WAIT_MS = 15000;

/** @param {Document} page */
const barOf = (page) => /** @type {HTMLElement | null} */ (page.querySelector(".shell-bar"));
const bar = () => barOf(document);

/** The value this page was drawn by, or null for a page of nobody's. */
export function drawnBy() {
  return bar()?.dataset.seen ?? null;
}

// Said in place of the line below the bar once the page looks no more.
const ENDED = "This page may be incomplete, and it no longer updates by itself. Load it again.";

// The page as the server draws it now for the same person, or null. It is "over"
// where the page is not theirs any more: their sign-in has ended here, so the
// answer is a 401, the sign-in's page or the way to it, or somebody else's page.
async function drawnNow() {
  try {
    const answer = await ask(location.pathname + location.search, { redirect: "manual", signal: AbortSignal.timeout(WAIT_MS) });
    if (answer.status === 401 || answer.type === "opaqueredirect") return "over";
    if (!answer.ok) return null;
    const page = new DOMParser().parseFromString(await answer.text(), "text/html");
    const [now, own] = [barOf(page), bar()];
    if (!now || !own || now.dataset.login !== own.dataset.login || now.dataset.account !== own.dataset.account) return "over";
    return "seen" in now.dataset === "seen" in own.dataset ? page : null;
  } catch {
    return null;
  }
}

/** What a page puts in place beside its bar, set by its own script. */
let more = (/** @type {Document} */ _page) => {};
/** @param {(page: Document) => void} fn */
export function onDrawn(fn) {
  more = fn;
}

/** @param {Document} page */
function putInPlace(page) {
  const seen = barOf(page)?.dataset.seen;
  const nav = page.querySelector(".shell-nav");
  const here = document.querySelector(".shell-nav");
  if (nav && here) {
    // The page's policy names the frames it may load, so a view that was not
    // there comes with the next page.
    for (const view of nav.querySelectorAll("tehas-plugin-view")) {
      if (![...here.children].some((e) => same(e, view))) view.remove();
    }
    put(here, nav);
  }
  const line = page.querySelector(".shell-few");
  const old = document.querySelector(".shell-few");
  if (!line) old?.remove();
  else if (!old) bar()?.after(document.importNode(line, true));
  else if (old.textContent !== line.textContent) old.textContent = line.textContent;
  more(page);
  const own = bar();
  if (own && seen !== undefined) own.dataset.seen = seen;
}

let busy = false;
let timer = 0;
let looks = 0;

/** Takes the page anew, and again while something may still be missing. */
export async function look() {
  if (busy) return;
  busy = true;
  clearTimeout(timer);
  const page = await drawnNow();
  busy = false;
  if (page === "over") {
    const few = document.querySelector(".shell-few");
    if (few) few.textContent = ENDED;
    return;
  }
  if (page) putInPlace(page);
  again();
}

// Soon at first, since industry finds out in a moment what it can.
function again() {
  if (!document.querySelector(".shell-few")) {
    looks = 0;
    return;
  }
  looks += 1;
  timer = setTimeout(look, looks > 6 ? LATER : SOON);
}

again();
