// The ticket page's model: how its times read, and which text the logbook's
// box may send. Pure: no DOM and no library.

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

// Whether the box under the status is hidden, kept in the browser across
// tickets and reloads. It starts hidden: only a person who showed it sees
// it, and storage that cannot be read hides it.
export const HIDE_KEY = "tehas.ticket.status-hidden";
