// The chat's requests to the workshop, each sent as the chat page has always
// sent it: the viewer id in X-Viewer (industry-chat.state.js), a move or a
// message as JSON, the cookie as the browser sends it. Every way the page
// names who it is lives here, in these few functions, and nowhere else. The
// islands press from their actions with the kit's press, and the page
// controller reads.
import { viewerHeaders } from "./industry-chat.state.js";
import { PressError, ask, press } from "./page-press.wire.js";

const VIEWER = /^[A-Za-z0-9_-]{1,64}$/;

export function viewerId(session) {
  try {
    const v = session.getItem("viewer");
    if (v && VIEWER.test(v)) return v;
  } catch (_) {
    // No storage: this window gets an id that lasts while it is open.
  }
  const bytes = new Uint8Array(12);
  crypto.getRandomValues(bytes);
  const v = "w" + [...bytes].map((b) => b.toString(16).padStart(2, "0")).join("");
  try {
    session.setItem("viewer", v);
  } catch (_) {
    // As above.
  }
  return v;
}

/** @param {string} current @param {string} path */
export function api(current, path) {
  return "/api/" + encodeURIComponent(current) + "/" + path;
}

const postHeaders = () => ({ "Content-Type": "application/json", ...viewerHeaders() });

/** The text of an answer, or of what a tab kept, as JSON, or null. @param {string | null} text */
export function json(text) {
  try {
    return JSON.parse(text || "null");
  } catch (_) {
    return null;
  }
}

/**
 * A post's answer: the status, and the body as JSON, or `{}` when it does
 * not read. What the chat page reads: `ok` says that it was done, `title` says
 * in words why it failed (a refusal's problem, and the unreachable case below),
 * `holder` names who has the controls on a 423 and on a taken control, and
 * `order` says the answer carries the queue itself, as `queue_json` writes it.
 * `refused` is true only where nothing was done: a 4xx in the server's own
 * words, and a 501 or a 503 that says why. After every other failure the
 * press may have been done.
 * @typedef {{ status: number, refused: boolean, answer: { ok?: unknown, title?: string, holder?: string, order?: unknown } }} Post
 */

/** @param {number} status @param {Post["answer"]} answer */
const refusal = (status, answer) =>
  ((status >= 400 && status < 500) || status === 501 || status === 503) && typeof answer.title === "string" && answer.title !== "";

// A press to tab `current`, its body as JSON, an empty one when there is
// none. Every status is an answer the caller says; a request that never
// reached the server answers status 0, so every caller gets its button back
// and says why.
/** @returns {Promise<Post>} */
export async function post(current, path, body) {
  try {
    const r = await press(api(current, path), {
      headers: postHeaders,
      body: body === undefined ? "" : JSON.stringify(body),
      parse: "text",
    });
    return { status: r.status, refused: false, answer: json(r.data) || {} };
  } catch (e) {
    if (e instanceof PressError) {
      const answer = (typeof e.data === "string" ? null : e.data) || {};
      return { status: e.status, refused: refusal(e.status, answer), answer };
    }
    // The page's own limit on a press ended it, or the connection did.
    const late = e instanceof Error && e.name === "TimeoutError";
    return { status: 0, refused: false, answer: { title: late ? "No answer came." : "The workshop could not be reached." } };
  }
}

// A new key for one message, from the browser's own random source: the
// workshop posts a text once for its key, however often it is pressed.
export function newKey() {
  return "say-" + Array.from(crypto.getRandomValues(new Uint8Array(16)), (b) => b.toString(16).padStart(2, "0")).join("");
}

// How long a read of the factories may take in ms, as long as a stream may take
// to open (kit/stream.js).
const READ_MAX = 30000;

/** How a read of the chat's page goes. */
const by = (env) => ({ fetch: env.fetch, load: () => env.location.reload() });

/**
 * The factories that have a chat and that the person may read, and whether one of
 * them may still be missing. Throws when they cannot be read: a refusal has its
 * status, and its body as data.
 * @returns {Promise<{ list: { name: string, waiting?: boolean }[], open: boolean }>}
 */
export async function readFactories(env, me) {
  const out = new AbortController();
  env.later(() => out.abort(), READ_MAX);
  const r = await ask("/api/factories", { headers: { "X-Viewer": me }, signal: out.signal }, by(env));
  if (r.status !== 200 && r.status !== 202) {
    const why = { status: r.status, data: json(await r.text()) };
    throw Object.assign(new Error("the factories could not be read"), why);
  }
  const list = await r.json();
  return { list: Array.isArray(list) ? list : [], open: r.status === 202 };
}

/** What waits, as the server holds it, or null when it cannot be read. */
export async function readWaits(env, me, current) {
  try {
    const r = await ask(api(current, "waits"), { headers: { "X-Viewer": me } }, by(env));
    if (!r.ok) return null;
    const rows = await r.json();
    return Array.isArray(rows) ? rows : [];
  } catch (_) {
    // The stream sends the deck again; a failed read costs a repaint.
    return null;
  }
}

/**
 * Where the event stream of `current` is, from `from` (`&tail=…` or
 * `&after=…`): the viewer in the address, the cookie as the browser sends it.
 */
export function events(me, current, from) {
  return api(current, "events") + "?viewer=" + encodeURIComponent(me) + from;
}
