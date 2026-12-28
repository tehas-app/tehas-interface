// The ticket page in Solid. The server renders every part of the page
// (src/ticket_parts.rs) and its skeleton (ticket.html); its one event
// stream (page-stream.render.js) sends each part as HTML in an
// event named after it, only when it changed, and the page puts it in place
// with `Swap.part`. What the page adds is its own state, in one store:
// which form of the activity is open, the press on its way, what a refusal
// said, the status box and the switch between activity and logbook; what the
// person is typing stays in the logbook's own box, and in this tab's storage
// until it is posted, so a sign-in that ended does not lose it. A reply to the
// planner and the reason for a hold stay in their forms and in that storage
// until they are taken. A press is an action that
// shows its busy sign at once and draws only the parts the server answers
// with, never a guess. The server checks every press again, so a greyed
// button is a courtesy, not the rule.
//
// The one part the page makes itself, a failure's line, is drawn here in
// Solid, its text bound as text; so is, by hand, the line over a page that
// stands though its stream is not open (`stand`, `off`). The page renders no Markdown itself.
import {
  action,
  createEffect,
  createOptimistic,
  createRoot,
  createStore,
  flush,
  html,
  onCleanup,
} from "../../../vendor/tehas/host/fun/kit/vendor/solid.js";
import { resetPage } from "../../../vendor/tehas/host/fun/kit/state.js";
import { Kit } from "./kit.js";
import { Swap } from "./swap.js";
import { ADD, doubt, draftOf, FOR_THIS, HIDE_KEY, MOVED, MOVED_AGAIN, NO_ANSWER, NONE_WAITS, NOT_OURS, openTries, parted, PARTS, refusal, REPLY, REPLY_KEPT, REPLY_STAYS, SEEN, took, unfit, unfitReply, unsure, when, whole } from "./industry-ticket.model.js";
import { call, newKey, pressBody, stored } from "./industry-ticket.wire.js";
import { pageAccount } from "./page-press.wire.js";
import { offWords } from "./page-stream.model.js";
import { follow as followStream } from "./page-stream.render.js";

// What a page that was drawn says while its stream is not open.
const STALE = "This ticket is not up to date.";

function readHidden(local) {
  try {
    return !local || local.getItem(HIDE_KEY) !== "0";
  } catch (_) {
    return true;
  }
}
function writeHidden(local, hidden) {
  try {
    if (local) local.setItem(HIDE_KEY, hidden ? "1" : "0");
  } catch (_) {
    // Not kept: the choice holds on this page only.
  }
}

// Where this tab keeps what is written in the logbook's box of the ticket at
// `base`, or in its form `form` of the activity.
const draftKey = (base, form = "") => "tehas.ticket.draft:" + base + (form && ":" + form);

// What this tab kept of the box of one ticket, for the person of `account`.
// Another person's is dropped, not only passed over.
function readDraft(session, key, account) {
  try {
    const text = session ? session.getItem(key) : null;
    const draft = draftOf(stored(text), account);
    if (text && !draft.text && !draft.tries.length) session.removeItem(key);
    return draft;
  } catch (_) {
    return draftOf(null, account);
  }
}
function writeDraft(session, key, account, text, tries, to = "") {
  try {
    if (!session) return false;
    if (text || tries.length) session.setItem(key, JSON.stringify({ account, text, tries, ...(to && { to }) }));
    else session.removeItem(key);
    return true;
  } catch (_) {
    // No storage, or it is full: the text is in the box only.
    return false;
  }
}

// Puts the box under its stage's dot, inside the card, its pointer on the
// dot. On a phone it is the card's width.
function placeBox(root, narrow) {
  const card = root.querySelector(".tk-progress");
  if (!card) return;
  const d = card.querySelector(".tk-detail");
  const cur = card.querySelector('.tk-sn[aria-current="step"] .tk-dot');
  if (!d || !cur || d.hidden) return;
  const cr = card.querySelector(".tk-st").getBoundingClientRect();
  const dr = cur.getBoundingClientRect();
  const cx = dr.left + dr.width / 2 - cr.left;
  const w = d.offsetWidth;
  const x = narrow ? 0 : Math.max(0, Math.min(cx - w / 2, cr.width - w));
  d.style.setProperty("--x", x + "px");
  d.style.setProperty("--px", cx - x + "px");
}

// The server leaves times for the page to say against its own clock:
// `data-when` a moment, `data-took` a length, `.tk-live` a time that keeps
// counting, so "this step 18 min" moves between answers.
function retime(within, now) {
  for (const b of within.querySelectorAll(".tk-live")) {
    const at = Number(b.dataset.at);
    b.textContent = b.dataset.kind === "ago" ? Kit.ago(at, now) : took(now - at);
  }
  for (const t of within.querySelectorAll("[data-took]")) t.textContent = took(Number(t.dataset.took));
  for (const t of within.querySelectorAll("[data-when]")) t.textContent = when(Number(t.dataset.when), Date.now());
}

/**
 * The page on `deps.root`, in a Solid root of its own for the page's life.
 * `stop` disposes it, its stream with it.
 */
export function start(deps) {
  // The page's state starts anew with each start.
  resetPage();
  return createRoot((stop) => ({ ...page(deps), stop }));
}

function page(deps) {
  const root = deps.root;
  const factory = root.dataset.factory;
  const issue = root.dataset.issue;
  const base = root.dataset.api || "/api/" + encodeURIComponent(factory) + "/ticket/" + encodeURIComponent(issue);
  // `chat` is the activity part as the server last rendered it, drawn again
  // with the page's state on it; `open` the form the person opened:
  // "hold" or "reply"; `said` a refused press's words, `unposted` those of a comment
  // not surely posted, `ended` those of a refused stream while the box
  // holds a text.
  const [s, set] = createStore({
    shown: false,
    chat: /** @type {string | null} */ (null),
    show: "chat",
    open: /** @type {string | null} */ (null),
    said: "",
    unposted: "",
    ended: "",
    statusHidden: readHidden(deps.local),
  });
  // One press at a time. While it is on its way the page's buttons grey
  // out and the one pressed, named by its label, turns.
  const [pending, setPending] = createOptimistic(/** @type {string | null} */ (null));
  // Not drawn: what stops the stream while the page follows it, and the
  // page's nodes while a failure stands in their place.
  let following = /** @type {{ stop: () => void } | null} */ (null);
  let kept = null;
  // The reply's own box from the first time it is there, moved into each form
  // the server renders, and the question its words are for as the form names it. `warned` is the
  // question that the person has been told of and has not said yes to.
  const reply = { box: /** @type {HTMLTextAreaElement | null} */ (null), to: "", warned: "" };
  // What this tab kept of the logbook's box: the text that waits for its
  // first box, and the texts pressed and not known to be posted, each with
  // its key (`openTries`). One key belongs to one text. A page with nobody
  // signed in, or with no number of their account, has nothing of it, and
  // leaves what is kept as it is: the person may be about to sign in again.
  const account = pageAccount();
  const session = account ? deps.session : null;
  const draft = readDraft(session, draftKey(base), account);
  // The words of the activity's two forms, as they are kept there too.
  const words = {
    reply: readDraft(session, draftKey(base, "reply"), account),
    hold: readDraft(session, draftKey(base, "hold"), account),
  };
  // The page is held by the browser and keeps no more.
  let gone = false;
  // The page's clock, in seconds; a test may stand in for it.
  const clock = deps.now || (() => Math.floor(Date.now() / 1000));
  const narrow = () => typeof window !== "undefined" && window.matchMedia && window.matchMedia("(max-width: 700px)").matches;
  if (typeof window !== "undefined") {
    const onResize = () => placeBox(root, narrow());
    window.addEventListener("resize", onResize);
    window.addEventListener("pagehide", onHide);
    const ticking = setInterval(() => retime(root, clock()), 30000);
    onCleanup(() => {
      window.removeEventListener("resize", onResize);
      window.removeEventListener("pagehide", onHide);
      clearInterval(ticking);
    });
  }
  onCleanup(() => unfollow());

  const post = (path, body) => call(base + path, body);

  // The parts a press answered with, put in place.
  function take(v) {
    const parts = v && typeof v.parts === "object" ? v.parts : null;
    if (!parts) return;
    set((d) => {
      d.said = "";
    });
    for (const name of PARTS) if (typeof parts[name] === "string") part(name, parts[name]);
    // The workshop answers again after it refused the stream.
    if (s.ended) {
      stand("");
      follow();
    }
  }

  // A 409 says that the ticket is no longer what the page showed: the page
  // follows it anew, which sends every part again. The sentence stays, and
  // the line of a stream that had ended goes.
  const changed = (e) => {
    if (e.status !== 409) return;
    if (s.ended) stand("");
    follow();
  };

  // A press of the activity: `after` closes the open form when the server took
  // it ("hold" closes only the hold form, "reply" takes the words out of the
  // reply's too). A refusal is said as it is; after
  // anything else the press may have been done, and the page says so.
  const pressing = action(async function* (/** @type {string} */ label, /** @type {string} */ path, /** @type {import("./industry-ticket.wire.js").PressBody} */ body, /** @type {true | "hold" | "reply"} */ after) {
    setPending(label);
    try {
      const v = yield post(path, body);
      if (!whole(v)) {
        set((d) => {
          d.said = unsure(NOT_OURS);
        });
        return;
      }
      if (after === "reply" && reply.box) reply.box.value = "";
      if (body.kind === "hold" || body.kind === "reply") keepForm(body.kind, "");
      if (after === true || after === s.open) {
        set((d) => {
          d.open = null;
        });
      }
      take(v);
    } catch (e) {
      set((d) => {
        d.said = e.refused ? e.message : unsure(e.status ? e.message : NO_ANSWER);
      });
      changed(e);
    }
  });
  const press = (body, label) => go(() => pressing(label, "/act", body, "hold"));

  // Keeps what the box holds and the tries in this tab, and answers whether
  // it could.
  function keep() {
    if (gone) return false;
    return writeDraft(session, draftKey(base), account, bookBox()?.value ?? draft.text, draft.tries);
  }

  // Keeps `text`, what the box of the activity's form `form` holds, in this tab,
  // a reply with the question it is for, and answers whether it could.
  function keepForm(/** @type {"reply" | "hold"} */ form, /** @type {string} */ text) {
    if (gone) return false;
    words[form].text = text;
    return writeDraft(session, draftKey(base, form), account, text, [], form === "reply" ? reply.to : "");
  }

  // A page that the browser holds for back and forward has no words in it: when it is
  // shown again (page-held.js) it may be another person's.
  function onHide(e) {
    if (!e.persisted) return;
    // What the box holds is kept since it was written.
    gone = true;
    draft.text = words.reply.text = words.hold.text = "";
    draft.tries = [];
    for (const box of root.querySelectorAll("textarea, input")) /** @type {HTMLInputElement} */ (box).value = "";
    if (reply.box) reply.box.value = "";
  }

  // The person emptied the box: what was tried goes with it, key and
  // warning. The same words written after that are a new comment. One posted
  // twice can be seen; one taken for a repeat would be lost unseen.
  function forget() {
    draft.tries = [];
    set((d) => {
      d.unposted = "";
    });
  }

  // The text stays in the box, locked, until the page has its own answer that
  // it is posted. A refusal is said as it is; after anything else, now or at
  // an earlier press of the same text, the comment may be there, and the
  // page says so. A further press of the text has the same key.
  const adding = action(async function* (/** @type {HTMLTextAreaElement} */ box, /** @type {string} */ text) {
    setPending(ADD);
    const tried = draft.tries.find((t) => t.text === text) || { text, key: newKey(), unsure: false };
    draft.tries = openTries(draft.tries, tried);
    const before = tried.unsure;
    // Kept as unsure while it is on its way: the page may be left before the
    // answer.
    tried.unsure = true;
    keep();
    let words = "";
    try {
      const v = yield post("/act", { kind: "log", text, key: tried.key });
      if (whole(v)) {
        draft.tries = [];
        box.value = "";
        take(v);
      } else words = doubt(NOT_OURS);
    } catch (e) {
      if (e.refused) tried.unsure = before;
      words = tried.unsure ? doubt(e.status ? e.message : NO_ANSWER) : e.message;
      changed(e);
    }
    keep();
    set((d) => {
      d.unposted = words;
    });
  });

  // Posts what the box holds as a comment. One that cannot be sent is said
  // and stays.
  function add() {
    const box = bookBox();
    if (!box || pending()) return;
    const text = box.value.trim();
    const why = unfit(text, Number(box.dataset.max), document.body.dataset.adapter || "");
    set((d) => {
      d.unposted = why;
    });
    flush();
    if (!why) return go(() => adding(box, text));
  }

  // One press at a time, and its busy sign shows before the next event is
  // handled.
  function go(start) {
    if (pending()) return;
    // What the person typed lands first, so the press does not hold it.
    flush();
    const p = start();
    flush();
    return p;
  }

  // Opens a form of the activity, or closes it with null.
  function open(which) {
    set((d) => {
      d.open = which;
    });
    flush();
    const at = root.querySelector('.tk-chat [data-form="' + which + '"]')?.querySelector("input, textarea");
    if (at) /** @type {HTMLElement} */ (at).focus();
  }

  // The logbook's box, in the logbook in place now.
  const bookBox = () => /** @type {HTMLTextAreaElement | null} */ (root.querySelector(".tk-logbook .tk-row textarea"));

  // What the server or the page said of a press, under `pane`'s controls.
  function say(pane, words) {
    const said = /** @type {HTMLElement | null} */ (pane.querySelector(".tk-said"));
    if (!said) return;
    said.textContent = words;
    said.hidden = !words;
  }

  // The page's state on the logbook's box: read only while a press is on its
  // way, not disabled, so it keeps its focus and its text. The button stays
  // shut where the server shut it.
  function drawBox() {
    const pane = root.querySelector(".tk-logbook");
    const box = bookBox();
    if (!pane || !box) return;
    const busyWith = pending();
    const mine = busyWith === ADD;
    box.readOnly = Boolean(busyWith);
    const button = /** @type {HTMLButtonElement | null} */ (pane.querySelector("[data-add]"));
    if (button) button.disabled = Boolean(busyWith) || button.dataset.shut !== undefined;
    for (const e of [box, button]) {
      if (mine) e?.setAttribute("aria-busy", "true");
      else e?.removeAttribute("aria-busy");
    }
    say(pane, [s.unposted, s.ended].filter(Boolean).join(" "));
  }
  createEffect(
    () => [s.unposted, s.ended, pending()],
    () => drawBox(),
  );

  const written = () => Boolean(reply.box?.value.trim());

  // The page's state on the reply's form. Its words go to the question they
  // were written for: when another waits, they are sent only once the person
  // has said so. A press meant for one question is no yes to the next: when it
  // changes again under the warning, the first press only takes note of it. A
  // reply that the server shuts says why.
  function drawReply() {
    const form = /** @type {HTMLFormElement | null} */ (root.querySelector('[data-form="reply"]'));
    if (!form || !reply.box) return;
    const now = form.dataset.question || "";
    if (!written()) {
      reply.to = now;
      reply.warned = "";
    }
    const none = form.dataset.gone !== undefined;
    // A view that could not name the question says nothing of another one. But
    // words that are for no known question do not go once one was warned of:
    // the warning stays, and is answered when a view names the question.
    const unnamed = now === "" && reply.to === "" && reply.warned !== "";
    const moved = !none && (unnamed || (now !== "" && now !== reply.to));
    if (moved && !form.hidden && !reply.warned) reply.warned = now;
    const again = moved && !unnamed && !form.hidden && now !== reply.warned;
    const send = /** @type {HTMLButtonElement} */ (form.querySelector('[type="submit"]'));
    const shut = !none && send.dataset.shut !== undefined;
    const says = [none ? NONE_WAITS : "", moved ? (again ? MOVED_AGAIN : MOVED) : "", shut ? send.title : ""].filter(Boolean).join(" ");
    const note = /** @type {HTMLElement} */ (form.querySelector("[data-moved]"));
    /** @type {HTMLElement} */ (note.querySelector("span")).textContent = says;
    const renew = /** @type {HTMLElement} */ (note.querySelector("[data-renew]"));
    renew.hidden = !moved || unnamed;
    renew.textContent = again ? SEEN : FOR_THIS;
    note.hidden = !says;
    send.disabled = Boolean(pending()) || none || moved || shut;
    reply.box.readOnly = Boolean(pending());
  }

  // Sends what the reply's form holds. Words that cannot be sent are said and
  // stay.
  function answer() {
    const box = reply.box;
    if (!box) return;
    const why = unfitReply(box.value, Number(box.dataset.max));
    if (why) {
      set((d) => {
        d.said = why;
      });
      flush();
      return;
    }
    keepForm("reply", box.value);
    const body = { kind: "reply", text: box.value.trim(), ...(reply.to ? { question: Number(reply.to) } : {}) };
    go(() => pressing(REPLY, "/act", body, "reply"));
  }

  // The activity, put in place again from what the server last rendered, with
  // the page's state on it; where the person was in it stays.
  function draw() {
    if (s.chat === null) return;
    const old = root.querySelector(".tk-thread");
    const atEnd = !old || old.scrollTop + old.clientHeight >= old.scrollHeight - 8;
    const typed = s.open ? root.querySelector('.tk-chat [data-form="' + s.open + '"] input') : null;
    const replying = root.querySelector('.tk-chat [data-form="reply"]');
    // Where the person was, if the swap takes the focus away: a button of the
    // reply's form by what it does, "" for the box and the rest.
    const at = document.activeElement;
    const lost = Boolean(at?.closest(".tk-chat"));
    const button = ["[type=submit]", "[data-renew]", "[data-close]"].find((b) => at?.matches('[data-form="reply"] ' + b));
    const pane = Swap.part(root, "chat", s.chat);
    if (!pane) return;
    retime(pane, clock());
    // The reply's box goes over with its words. An open form with words in it
    // stays also when the server offers none.
    const offered = pane.querySelector('[data-form="reply"]');
    const blank = /** @type {HTMLTextAreaElement | null} */ (offered && offered.querySelector("textarea"));
    if (!reply.box) {
      reply.box = blank;
      // The first box gets the words this tab kept, for the question they were for.
      if (blank && words.reply.text) {
        blank.value = words.reply.text;
        reply.to = words.reply.to || "";
      }
    } else if (blank) blank.replaceWith(reply.box);
    else if (replying && s.open === "reply" && written()) {
      /** @type {HTMLElement} */ (replying).dataset.gone = "";
      // Its buttons are the ones a press shut, not fresh ones.
      for (const b of replying.querySelectorAll("button")) {
        b.disabled = false;
        b.removeAttribute("aria-busy");
      }
      pane.querySelector(".tk-compose .tk-said")?.before(replying);
    }
    const reason = /** @type {HTMLInputElement | null} */ (pane.querySelector('[data-form="hold"] input'));
    if (reason) reason.value = words.hold.text;
    // A form the workshop does not offer now is not there to open.
    const open = s.open && pane.querySelector('[data-form="' + s.open + '"]') ? s.open : null;
    if (open !== s.open) {
      set((d) => {
        d.open = null;
      });
    }
    const forms = /** @type {NodeListOf<HTMLElement>} */ (pane.querySelectorAll("[data-form]"));
    for (const f of forms) f.hidden = f.dataset.form !== open;
    say(pane, s.said);
    const busyWith = pending();
    if (busyWith) {
      for (const b of pane.querySelectorAll("button")) {
        b.disabled = true;
        if (b.textContent === busyWith) b.setAttribute("aria-busy", "true");
      }
    }
    drawReply();
    const thread = pane.querySelector(".tk-thread");
    if (thread && atEnd) thread.scrollTop = thread.scrollHeight;
    // The open form's own input goes over, with what is typed in it. It takes
    // the focus, but never from the logbook's box.
    if (open === "reply" && lost) {
      const back = /** @type {HTMLButtonElement | null} */ (button ? pane.querySelector('[data-form="reply"] ' + button) : null);
      if (back && !back.disabled && !back.hidden) back.focus();
      else reply.box?.focus();
    }
    const fresh = open ? pane.querySelector('[data-form="' + open + '"] input') : null;
    if (fresh && typed) fresh.replaceWith(typed);
    const input = typed && fresh ? typed : fresh;
    if (input && document.activeElement !== bookBox()) /** @type {HTMLInputElement} */ (input).focus();
    busy();
  }
  createEffect(
    () => [s.chat, s.open, s.said, pending()],
    () => draw(),
  );

  // Whether the page still waits for a part of a full view.
  function busy() {
    if (root.querySelector("[data-part][data-partial]")) root.setAttribute("aria-busy", "true");
    else root.removeAttribute("aria-busy");
  }

  // Shows the status box, or hides it, on the progress part in place.
  function showStatus() {
    const detail = /** @type {HTMLElement | null} */ (root.querySelector(".tk-detail"));
    const button = root.querySelector(".tk-hide");
    if (!detail || !button) return;
    detail.hidden = s.statusHidden;
    button.setAttribute("aria-expanded", String(!s.statusHidden));
    button.textContent = s.statusHidden ? "Show status" : "Hide status";
    placeBox(root, narrow());
  }

  // A part the server rendered, put in place, with the page's behaviour
  // on it. A part from a first view never replaces one a full view drew
  // (`Swap.part` keeps it).
  function part(name, markup) {
    restore();
    if (name === "chat") {
      const fresh = Swap.nodes(markup).firstElementChild;
      const old = root.querySelector('[data-part="chat"]');
      if (fresh && fresh.hasAttribute("data-partial") && old && !old.hasAttribute("data-partial")) return;
      set((d) => {
        d.chat = markup;
        d.shown = true;
      });
      return;
    }
    const box = name === "logbook" ? bookBox() : null;
    const writing = box !== null && document.activeElement === box;
    const fresh = Swap.part(root, name, markup);
    if (!fresh) return;
    set((d) => {
      d.shown = true;
    });
    busy();
    retime(fresh, clock());
    if (name === "progress") showStatus();
    if (name === "logbook") {
      const tab = root.querySelector('.tk-switch [data-show="logbook"]');
      if (tab) tab.textContent = "Logbook (" + (Number(fresh.dataset.count) || 0) + ")";
      // The box itself goes over to the fresh logbook, with what the person
      // was typing and where they were in it.
      if (box) bookBox()?.replaceWith(box);
      else refill();
      if (writing) box.focus();
      drawBox();
    }
  }

  // The first box of the page gets the text this tab kept, and its doubt
  // where the text may be posted already.
  function refill() {
    const box = bookBox();
    if (!box || !draft.text) return;
    box.value = draft.text;
    if (draft.tries.some((t) => t.unsure && t.text === draft.text.trim())) {
      set((d) => {
        d.unposted = doubt(NO_ANSWER);
      });
    }
  }

  // The switch between activity and logbook, which shows on a phone. It is the
  // server's skeleton, never drawn again.
  createEffect(
    () => s.show,
    (which) => {
      const grid = /** @type {HTMLElement | null} */ (root.querySelector(".tk-grid"));
      if (grid) grid.dataset.show = which;
      for (const b of root.querySelectorAll(".tk-switch [data-show]")) {
        b.setAttribute("aria-selected", String(/** @type {HTMLElement} */ (b).dataset.show === which));
      }
    },
  );

  // The line above a page that stands though its stream was refused, its
  // words also under the box; "" takes it away.
  function stand(words) {
    root.querySelector(".tk-error")?.remove();
    if (words) {
      const line = document.createElement("p");
      line.className = "tk-error";
      line.setAttribute("role", "alert");
      line.textContent = words;
      root.prepend(line);
    }
    set((d) => {
      d.ended = words;
    });
  }

  // The line above a page that is not up to date while its stream is asked for
  // again. It stands there empty from the start, as a screen reader may miss one
  // that comes with its words. "" empties it. Said once, however many tries give
  // the same words.
  const offLine = document.createElement("p");
  offLine.className = "tk-off";
  offLine.setAttribute("role", "status");
  root.prepend(offLine);
  function off(words) {
    if (offLine.textContent !== words) offLine.textContent = words;
  }

  // Why no part is there yet, in the page's place; the page's nodes are kept,
  // and the first part puts them back. Tries that give the same words say them
  // once.
  function fail(message) {
    if (kept && root.querySelector(".tk-error")?.textContent === message) return;
    root.removeAttribute("aria-busy");
    if (!kept) kept = [...root.childNodes];
    root.replaceChildren(/** @type {Node} */ (html`<p class="tk-error" role="alert">${message}</p>`));
  }

  // The page stands after its stream has ended, with what is typed in it.
  function parting(why) {
    const besides = !written() ? "" : keepForm("reply", reply.box?.value ?? "") ? REPLY_KEPT : REPLY_STAYS;
    if (bookBox()?.value.trim()) return stand(parted(offWords(STALE, "ended", why, null), keep()) + besides);
    stand(offWords(STALE, "ended", why, besides ? null : "") + besides);
  }
  function restore() {
    if (!kept) return;
    root.replaceChildren(...kept);
    kept = null;
  }

  // Follows the ticket's stream (page-stream.render.js) until a refusal or its
  // last word ends it. The server sends each part as HTML in an event of its
  // name, the first view at once, and `failed` when it could not build the
  // first. Before a view a failure is said in the server's words, in the
  // page's place; after one the page stands, and a line over it says that it is
  // not up to date, and why.
  function follow() {
    unfollow();
    following = followStream(base + "/events", { on: onEvent, heard });
  }
  function unfollow() {
    following?.stop();
    following = null;
    off("");
  }

  /** @param {import("./page-stream.render.js").Heard} now @param {unknown} why */
  function heard(now, why) {
    if (now === "open") return off("");
    if (now === "late") return s.shown ? off(offWords(STALE, now, why)) : undefined;
    const { status = 0, data } = /** @type {{ status?: number, data?: unknown }} */ (why || {});
    if (now === "waits") {
      if (s.shown) off(offWords(STALE, now, why));
      else fail(offWords("This ticket cannot be read now.", now, why));
      return;
    }
    unfollow();
    if (now === "last") {
      const words = String(why) || "The ticket could not be read.";
      if (s.shown) stand(words);
      else fail(words);
    } else if (s.shown) parting(why);
    else if (status) fail(refusal(status, data));
  }

  // One event of the stream, its data read as JSON by the kit: one that does
  // not read never comes here.
  function onEvent(e) {
    if (PARTS.includes(e.type)) {
      if (typeof e.data === "string") part(e.type, e.data);
    } else if (e.type === "failed" && !s.shown) fail((e.data && e.data.error) || "The ticket could not be read.");
  }

  // What a button of the activity does, from its data attributes.
  function clicked(b) {
    const d = b.dataset;
    if (d.press !== undefined) {
      const parsed = pressBody(d.press);
      if (!parsed) return;
      press(parsed.body, b.textContent);
    } else if (d.renew !== undefined) {
      const now = b.closest("[data-question]")?.dataset.question || "";
      const noted = now !== reply.warned;
      reply.warned = noted ? now : "";
      if (!noted) {
        reply.to = now;
        keepForm("reply", reply.box?.value ?? "");
      }
      drawReply();
      if (!noted) reply.box?.focus();
    } else if (d.open !== undefined) open(d.open);
    else if (d.close !== undefined) {
      // Not now takes the reason for a hold away, and leaves a reply.
      if (b.closest('[data-form="hold"]')) keepForm("hold", "");
      open(null);
    }
  }

  function submitted(form) {
    if (form.dataset.form === "reply") {
      if (!form.querySelector('[type="submit"]').disabled) answer();
      return;
    }
    const input = form.querySelector("input");
    const reason = input ? input.value : "";
    if (form.dataset.form === "hold") {
      keepForm("hold", reason);
      press({ kind: "hold", reason }, "Hold");
    }
  }

  // The skeleton is the server's (ticket.html); its switch, the status
  // box's button and the parts' buttons and forms are the page's
  // behaviour, on whichever part is in place now.
  for (const b of root.querySelectorAll(".tk-switch [data-show]")) {
    b.addEventListener("click", () => {
      set((d) => {
        d.show = /** @type {HTMLElement} */ (b).dataset.show;
      });
      flush();
    });
  }
  const inChat = (e, sel) => {
    const t = e.target instanceof Element ? e.target.closest(sel) : null;
    return t && root.contains(t) && t.closest(".tk-chat") ? t : null;
  };
  root.addEventListener("click", (e) => {
    const hide = e.target instanceof Element ? e.target.closest(".tk-hide") : null;
    if (hide && root.contains(hide)) {
      // Shown or hidden in place, so the button keeps its focus.
      set((d) => {
        d.statusHidden = !d.statusHidden;
      });
      flush();
      writeHidden(deps.local, s.statusHidden);
      showStatus();
      return;
    }
    const adds = e.target instanceof Element ? e.target.closest("[data-add]") : null;
    if (adds && root.contains(adds)) {
      add();
      return;
    }
    const b = inChat(e, "button");
    if (b && !b.disabled && b.type !== "submit") clicked(b);
  });
  root.addEventListener("input", (e) => {
    if (reply.box && e.target === reply.box) {
      drawReply();
      keepForm("reply", reply.box.value);
    }
    const reason = /** @type {HTMLInputElement | null} */ (inChat(e, '[data-form="hold"] input'));
    if (reason) keepForm("hold", reason.value);
    const box = bookBox();
    if (!box || e.target !== box) return;
    if (!box.value.trim()) forget();
    keep();
  });
  root.addEventListener("submit", (e) => {
    const form = inChat(e, "form[data-form]");
    if (!form) return;
    e.preventDefault();
    if (!pending()) submitted(form);
  });
  follow();
  return { state: s, press, add };
}
