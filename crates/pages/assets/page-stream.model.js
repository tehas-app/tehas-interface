// What a page's stream does between two connections, and what the page says
// meanwhile (page-stream.render.js follows the stream). Pure: no DOM and no
// library.

// The first wait before a stream is asked again, and the longest, in ms: each
// failure in a row doubles it. One that the server ended, or that broke, is
// asked again after the first wait.
export const FIRST = 2000;
export const LONGEST = 30000;
// How long a hidden page waits instead, once this many tries in a row failed.
export const HIDDEN = 300000;
export const HIDDEN_AFTER = 4;
// How long a stream may be asked for with nothing said, in ms: at the start,
// and once it was open, which counts the wait before it is asked for.
export const SOON = 2000;
export const AGAIN = 5000;

// The pages that lost their streams together do not come back together: each
// waits its own share of every wait, by `random`, from 0 to 1.
/** @param {number} random */
export const spread = (random) => 0.75 + random / 2;

/** The wait after `failures` in a row, in ms. @param {number} failures @param {number} share */
export const pause = (failures, share) => Math.round(Math.min(LONGEST, FIRST * 2 ** Math.max(0, failures - 1)) * share);

/** Whether a failure may pass: a 5xx says nothing of the page, and a 408 or a 429 passes. @param {number} status */
export const passes = (status) => status >= 500 || status === 408 || status === 429;

/**
 * Whether an answer ends the stream for good: not one that may pass. Nor does a 401 end a page drawn for nobody: a
 * visitor gets it also while the server cannot find out who may read.
 * @param {number} status
 * @param {string} type
 * @param {boolean} visitor
 */
export function ends(status, type, visitor) {
  if (passes(status) || (status === 401 && visitor)) return false;
  return status !== 200 || type !== "text/event-stream";
}

/** Whether a stream may be refused since somebody else than the page's person is signed in now. @param {unknown} error */
export function mayBeAnothers(error) {
  return /** @type {{ status?: number } | null | undefined} */ (error)?.status === 409;
}

/**
 * What a page says while its stream is not open: `head`, the page's own
 * sentence, then why, then what becomes of it. `now` is "late" for a try that
 * takes long, "waits" for one that failed and is made again, and "ended" for a
 * refusal, after which the page asks for it no more. Then the page says to load it
 * again, where that can help, as after a 403, which may pass; `begun` is what to do before that, in words that
 * another sentence can follow, or null where the caller says it all itself.
 * `error` is the kit's: a refused answer has a status and the server's words.
 * @param {string} head
 * @param {"late" | "waits" | "ended"} now
 * @param {unknown} error
 * @param {string | null} [begun]
 */
export function offWords(head, now, error, begun = "") {
  if (now === "late") return head + " The server has not answered yet. The page keeps trying.";
  const { status = 0, data = null } = /** @type {{ status?: number, data?: { title?: unknown } | null }} */ (error || {});
  const title = typeof data?.title === "string" ? data.title.trim() : "";
  let why = "The server could not be reached";
  if (status === 401) why = now === "ended" ? "You are signed out" : "The server does not show it just now";
  else if (title) why = title[0].toUpperCase() + title.slice(1);
  else if (status === 403) why = "You may not read it";
  else if (status === 404) why = "It is not there";
  else if (status) why = "The server answered " + status;
  if (!/[.!?]$/.test(why)) why += ".";
  // The page tries again itself, so nobody is told to.
  if (now === "waits") return head + " " + why.replace(/ (?:please )?try again\.$/i, "") + " The page keeps trying.";
  // Loading the page again does not bring back what is gone.
  if (begun === null || status === 404) return head + " " + why;
  // It gives nobody a right they do not have either, but a refusal may pass.
  if (status === 403) return head + " " + why + " Load the page again to ask once more." + (begun ? " " + begun + " before that." : "");
  // The server may have asked for it itself.
  if (/\breload\b|\bload the page again\b/i.test(why)) return head + " " + why + (begun ? " " + begun + " before that." : "");
  return head + " " + why + (begun ? " " + begun + ". Then load the page again." : " Load the page again.");
}
