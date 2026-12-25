// A page that the browser holds for back and forward comes again as it was left. By
// then somebody else may be signed in, so it shows nothing until it is loaded anew.
// What a person wrote on it goes by the page's own script, which knows its boxes.
//
// A page that stays open meets the same: a person goes to another tab or window to
// sign in, and comes back to this one. So each time it is shown or gets the focus it
// asks for a small file in the name of its person. The server says 409 where somebody
// else is signed in now, and the page is loaded anew (page-press.wire.js). While no
// answer comes, it asks again. A click from the page into the frame of a view gives
// the page no focus and takes it away, so the page asks then too, and after a stream
// that was refused with a 409 (page-stream.render.js).
import { WHOSE, ask, loadedFor, whoseAsked } from "./page-press.wire.js";

const WAIT_MS = 15000;
const AGAIN_MS = 5000;
// A page and its frames may take the focus from each other at each click: one question
// in this time is enough for both, and one that comes sooner is put off.
const FOCUS_MS = 5000;
const FILE = "/favicon.svg";

// This page has opened: what counts the loads of one that could not yet is over
// (page-again.js).
try {
  sessionStorage.removeItem("industry-page:again");
} catch {
  // The tab keeps nothing.
}

window.addEventListener("pagehide", (e) => {
  if (e.persisted) document.documentElement.hidden = true;
});
window.addEventListener("pageshow", (e) => {
  if (e.persisted) location.reload();
});

let asking = false;
let once = false;
/** The next try. @type {ReturnType<typeof setTimeout> | undefined} */
let next;
// When it last asked.
let last = -FOCUS_MS;
async function whose() {
  clearTimeout(next);
  if (document.hidden) return;
  // Shown again meanwhile: the answer under way may be of the time before.
  if (asking) return void (once = true);
  asking = true;
  once = false;
  last = performance.now();
  let status = 0;
  try {
    status = (await ask(FILE, { cache: "no-store", signal: AbortSignal.timeout(WAIT_MS) })).status;
  } catch {
    // No answer.
  }
  asking = false;
  if (status === 409) return clearTimeout(next);
  if (once) return whose();
  if (status !== 0 && status < 500) return;
  clearTimeout(next);
  next = setTimeout(whose, AGAIN_MS);
}
document.addEventListener("visibilitychange", whose);
window.addEventListener(WHOSE, whose);
function moved() {
  const rest = last + FOCUS_MS - performance.now();
  if (rest <= 0) return whose();
  clearTimeout(next);
  next = setTimeout(whose, rest);
}
window.addEventListener("focus", moved);
window.addEventListener("blur", () => {
  if (document.activeElement?.localName === "iframe") return moved();
});
// A page that this question loaded asks whether it is right now, and so does one whose
// stream was refused before this script ran.
if (whoseAsked || loadedFor() === FILE) whose();
