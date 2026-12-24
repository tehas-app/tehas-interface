// A page that the browser holds for back and forward comes again as it was left. By
// then somebody else may be signed in, so it shows nothing until it is loaded anew.
// What a person wrote on it goes by the page's own script, which knows its boxes.
//
// A page that stays open meets the same: a person goes to another tab or window to
// sign in, and comes back to this one. So each time it is shown or gets the focus it
// asks for a small file in the name of its person. The server says 409 where somebody
// else is signed in now, and the page is loaded anew (page-press.wire.js). While no
// answer comes, it asks again.
import { ask, loadedFor } from "./page-press.wire.js";

const WAIT_MS = 15000;
const AGAIN_MS = 5000;
const FILE = "/favicon.svg";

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
async function whose() {
  clearTimeout(next);
  if (document.hidden) return;
  // Shown again meanwhile: the answer under way may be of the time before.
  if (asking) return void (once = true);
  asking = true;
  once = false;
  let status = 0;
  try {
    status = (await ask(FILE, { cache: "no-store", signal: AbortSignal.timeout(WAIT_MS) })).status;
  } catch {
    // No answer.
  }
  asking = false;
  if (status === 409) return;
  if (once) return whose();
  if (status === 0 || status >= 500) next = setTimeout(whose, AGAIN_MS);
}
document.addEventListener("visibilitychange", whose);
window.addEventListener("focus", whose);
// A page that this question loaded asks whether it is right now.
if (loadedFor() === FILE) whose();
