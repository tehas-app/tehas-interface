// The ticket page's model: how its times read, which text the logbook's box
// may send, and what is said and kept of one not surely posted. Pure: no DOM and no library.

// The parts the server renders, each sent as an event of its name.
export const PARTS = ["head", "progress", "chat", "logbook"];

// What the button that adds to the logbook says.
export const ADD = "Add to logbook";

// What the page says when the workshop refuses its stream: the server's
// own words, the title of the answer's problem (#2093; the kit's
// StreamError carries it as `data`), else its status.
/** @param {number} status @param {unknown} [data] */
export function refusal(status, data) {
  const said = data && typeof data === "object" ? /** @type {{ title?: unknown }} */ (data).title : undefined;
  if (typeof said === "string") return said;
  return "The server answered " + status + ".";
}

// A moment: the time today, the day too before today, against `nowMs`.
export function when(at, nowMs) {
  if (typeof at !== "number") return "";
  const d = new Date(at * 1000);
  const time = d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  if (d.toDateString() === new Date(nowMs).toDateString()) return time;
  return d.toLocaleDateString([], { day: "numeric", month: "short" }) + " " + time;
}

// A length of time, in words: 18 min, 2 h 26 min, 3 d 4 h.
export function took(seconds) {
  const m = Math.floor(Math.max(0, seconds) / 60);
  if (m < 1) return "under a minute";
  if (m < 60) return m + " min";
  const h = Math.floor(m / 60);
  if (h < 24) return h + " h" + (m % 60 ? " " + (m % 60) + " min" : "");
  const d = Math.floor(h / 24);
  return d + " d" + (h % 24 ? " " + (h % 24) + " h" : "");
}

/**
 * Why `text` cannot be a comment of the logbook on `adapter`, or "" when it
 * can: it is empty, or longer than `max` characters, counted as the server
 * counts them, so a refusal comes before the post.
 * @param {string} text @param {number} max @param {string} adapter
 */
export function unfit(text, max, adapter) {
  if (!text.trim()) return "There is nothing to add to the logbook.";
  if ([...text].length > max) return "That is too long for one comment on " + adapter + ".";
  return "";
}

// What the button that sends a reply to the planner says.
export const REPLY = "Send reply";

// What the form of a reply says when the question that waits is not the one
// the words were written for, or cannot be told to be, when it changed once more
// under that warning, and when none waits. Then the words of the warning's
// button: that the words are for the question, and that the change was seen.
export const MOVED = "The question that waits now may not be the one you wrote these words for. Read it before you send them.";
export const MOVED_AGAIN = "The question has changed again. Read the one that waits now before you send your words.";
export const NONE_WAITS = "No reply can be sent just now. Your words stay here.";

export const FOR_THIS = "My words are for this question";
export const SEEN = "I have seen that it changed";

// What a refused stream says besides while a reply is written: that this tab's
// storage has it too, or not.
export const REPLY_KEPT = " Your reply is still in its form, and this tab keeps it for when you have loaded the page again.";
export const REPLY_STAYS = " Your reply is still in its form. Copy it before you leave this page.";

/**
 * Why `text` cannot be a reply to the planner, or "" when it can, counted as
 * the server counts it.
 * @param {string} text @param {number} max
 */
export function unfitReply(text, max) {
  if (!text.trim()) return "There is nothing to reply.";
  if ([...text.trim()].length > max) return "A reply is at most " + max + " characters.";
  return "";
}

/**
 * Whether a press's answer is the page's own: it holds every part. A sign-in
 * page or an empty answer with a good status is not, and says nothing of
 * what was done.
 * @param {unknown} v
 */
export function whole(v) {
  const parts = v && typeof v === "object" ? /** @type {{ parts?: { [name: string]: unknown } }} */ (v).parts : null;
  return Boolean(parts) && PARTS.every((name) => typeof parts?.[name] === "string");
}

// Why the fate of a press is not known, when the server did not say.
export const NO_ANSWER = "No answer came.";
export const NOT_OURS = "The answer was not this page's own, as when your sign-in has ended.";

/** `words` as a sentence, so another may follow. @param {string} words */
export const sentence = (words) => (/[.!?]$/.test(words) ? words : words + ".");

// The answers that say themselves what became of a press that was not refused:
// it is done and only the page is not shown again, or it is not known, and
// where to look first. A doubt after one of them would contradict it or say it
// twice.
const TOLD = /^The (press is done|comment is posted)\b|\bknown (yet )?(whether|how much)\b/;

/** What the box says when the comment may have been posted; what already says so is enough. @param {string} why */
export function doubt(why) {
  if (TOLD.test(why)) return sentence(why);
  return sentence(why) + " Your comment may be on the ticket already: look at the logbook before you add it again.";
}

/** What the page says of a press of the activity that may have been done; what already says so is enough. @param {string} why */
export function unsure(why) {
  if (TOLD.test(why)) return sentence(why);
  return sentence(why) + " It is not known whether this was done: look at the ticket before you press again.";
}

/**
 * What the page says when its stream is refused while the box holds a text:
 * `kept` is whether this tab's storage has the text too.
 * @param {string} why @param {boolean} kept
 */
export function parted(why, kept) {
  return sentence(why) + " Your text is still in the logbook's box" + (kept ? ", and this tab keeps it for when you have loaded the page again." : ". Copy it before you leave this page.");
}

/**
 * One text that was pressed and is not known to be posted: its key, and
 * whether it may be posted all the same.
 * @typedef {{ text: string, key: string, unsure: boolean }} Try
 */

/**
 * The tries kept once `tried` is pressed: it and at most one other, so that a
 * text changed, pressed and changed back still has its key. The other is the
 * latest that may be posted, else the latest. Emptying the box or a post
 * leaves none.
 * @param {Try[]} tries @param {Try} tried
 */
export function openTries(tries, tried) {
  const others = tries.filter((t) => t !== tried);
  const other = others.filter((t) => t.unsure).pop() || others.pop();
  return other ? [other, tried] : [tried];
}

/**
 * What the tab kept, read back: the text in the box and the tries, and of a
 * reply `to`, the question it was written for. Nothing when it is not a draft,
 * or is not of `account`.
 * @param {unknown} stored @param {string} account
 * @returns {{ text: string, tries: Try[], to?: string }}
 */
export function draftOf(stored, account) {
  const v = /** @type {{ account?: unknown, text?: unknown, tries?: unknown, to?: unknown } | null} */ (stored && typeof stored === "object" ? stored : null);
  if (!v || v.account !== account || typeof v.text !== "string" || !Array.isArray(v.tries)) return { text: "", tries: [] };
  const tries = v.tries.filter((t) => t && typeof t.text === "string" && typeof t.key === "string" && t.key);
  const to = typeof v.to === "string" ? { to: v.to } : {};
  return { text: v.text, tries: tries.map((t) => ({ text: t.text, key: t.key, unsure: t.unsure !== false })), ...to };
}

// Whether the box under the status is hidden, kept in the browser across
// tickets and reloads. It starts hidden: only a person who showed it sees
// it, and storage that cannot be read hides it.
export const HIDE_KEY = "tehas.ticket.status-hidden";
