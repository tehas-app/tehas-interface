// The page that says that something is still being checked loads itself again, after a
// pause that grows and has some chance in it, so that many of them do not come at one
// moment. It does so only while it is looked at, a few times, and then it stands still
// and says so. Industry keeps a doubt for half a minute: all the pauses together are
// longer than that. No browser shows this page in a frame.
//
// How often it has is one number in the tab, with its time after it. The page writes it down
// right before it loads itself and takes it out as it begins, so a load by the person
// finds none and begins anew. A page that opens takes it out too (page-held.js). After
// any other answer to its own load it stays, and counts for as long as it is not old.
const AGAIN = "industry-page:again";
const PAUSES_MS = [3000, 6000, 12000, 24000];
// Where the browser does not tell of a load that was stopped, one that takes longer
// than this counts as stopped.
const LOAD_MS = 30000;
// A number that is older is of a load that never came.
const OLD_MS = 120000;

const SAYS = "What your account may do is still being checked. ";
const TRIES = SAYS + "This page tries again by itself.";
const RESTS = SAYS + "This page has stopped trying by itself. Reload it to try again.";

/** How often the page has loaded itself already. */
function taken() {
  try {
    const kept = sessionStorage.getItem(AGAIN);
    // A full tab still reads and takes out, and refuses only this. It is longer than
    // any number with its time, so where it fits they do too.
    sessionStorage.setItem(AGAIN, "0 ".padEnd(22, "0"));
    sessionStorage.removeItem(AGAIN);
    const [tries, at] = (kept ?? "").split(" ").map(Number);
    const age = Date.now() - at;
    return Number.isInteger(tries) && tries > 0 && age >= 0 && age < OLD_MS ? tries : 0;
  } catch {
    // The tab keeps nothing, so nothing would count the loads. A page that was loaded
    // again already does no more of it.
    const [load] = performance.getEntriesByType("navigation");
    const first = load !== undefined && "type" in load && load.type !== "reload";
    return first ? 0 : PAUSES_MS.length;
  }
}

/** @param {string} words */
function say(words) {
  const line = document.querySelector("[data-again]");
  if (line) line.textContent = words;
}

const tries = taken();
if (tries >= PAUSES_MS.length) say(RESTS);
else begin(tries);

/** @param {number} tries */
function begin(tries) {
  const due = performance.now() + PAUSES_MS[tries] * (1 + Math.random() / 2);
  /** @type {ReturnType<typeof setTimeout> | undefined} */
  let next;
  let gone = false;
  const look = () => {
    clearTimeout(next);
    if (gone || document.hidden) return;
    const rest = due - performance.now();
    if (rest > 0) return void (next = setTimeout(look, rest));
    gone = true;
    try {
      sessionStorage.setItem(AGAIN, `${tries + 1} ${Date.now()}`);
    } catch {
      // The page that comes tells by itself that it was loaded again.
    }
    // A load that the person stops brings no page, and this one stays and does no more.
    // An answer may be slow, so the time tells of it only where the browser does not.
    const stopped = () => say(RESTS);
    if ("navigation" in window) navigation.addEventListener("navigateerror", stopped);
    else setTimeout(stopped, LOAD_MS);
    location.reload();
  };
  document.addEventListener("visibilitychange", look);
  say(TRIES);
  look();
}
