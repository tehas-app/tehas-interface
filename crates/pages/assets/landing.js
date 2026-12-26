// The token panel, on the landing page and on a factory's page: redrawn from
// the usage.json beside the page, and a bar's detail by pointer, touch or
// keyboard. The server draws the panel, here and in the first page, so with
// no script it still shows and the switch still works.
import { secondData, seenData } from "./landing.wire.js";
import { drawnBy, look, onDrawn } from "./page-seen.js";
import { put } from "./page-seen.render.js";
import { ask } from "./page-press.wire.js";
import { offWords } from "./page-stream.model.js";
import { follow } from "./page-stream.render.js";

const EVERY_MS = 30000;
// The server answers from memory, so no answer by now means none is coming.
// A host that dropped off the network sends no reset, and without this limit
// the old numbers would stay up with no note for as long as the browser waits.
const WAIT_MS = 10000;
const panel = document.getElementById("usage");
const body = document.getElementById("usage-body");
const offline = document.getElementById("usage-offline");
const base = location.pathname.replace(/\/$/, "");
const answerAt = `${base}/usage.json`;
// The block of tokens per second, a new one each second, apart from the
// 30-second redraw of the rest.
const liveAt = `${base}/live`;

function bars(span) {
  return [...span.querySelectorAll(".bar")];
}

function show(bar) {
  const span = bar.closest(".usage-span");
  const detail = span.querySelector(".usage-detail");
  for (const b of bars(span)) {
    b.classList.toggle("is-on", b === bar);
  }
  detail.textContent = bar.querySelector("title").textContent;
  detail.hidden = false;
}

// One tab stop per chart, and the arrows move within it.
function rove(span, bar) {
  for (const b of bars(span)) {
    b.setAttribute("tabindex", b === bar ? "0" : "-1");
  }
}

function setUp() {
  for (const span of body.querySelectorAll(".usage-span")) {
    rove(span, bars(span).at(-1));
  }
}

function barOf(event) {
  return event.target.closest?.(".bar");
}

function keyMove(event) {
  const bar = barOf(event);
  if (!bar) {
    return;
  }
  const all = bars(bar.closest(".usage-span"));
  const at = all.indexOf(bar);
  const to = {
    ArrowLeft: at - 1,
    ArrowRight: at + 1,
    Home: 0,
    End: all.length - 1,
  }[event.key];
  if (to === undefined) {
    return;
  }
  event.preventDefault();
  all[Math.max(0, Math.min(all.length - 1, to))].focus();
}

// The value of the radio named `name` that is on in `root`.
/**
 * @param {ParentNode} root
 * @param {string} name
 * @returns {string | undefined}
 */
function radioOn(root, name) {
  return /** @type {HTMLInputElement | null} */ (root.querySelector(`input[name=${name}]:checked`))?.value;
}

// The chart that `node` is part of.
/**
 * @param {Element} node
 * @returns {HTMLElement}
 */
function spanOf(node) {
  return /** @type {HTMLElement} */ (node.closest(".usage-span"));
}

// A redraw replaces every node, so what the viewer chose is carried across.
function remember() {
  const focused = /** @type {(HTMLElement | SVGElement) & { value?: string }} */ (document.activeElement);
  return {
    span: radioOn(body, "usage-span"),
    open: [...body.querySelectorAll(".usage-table[open]")].map((d) => spanOf(d).dataset.span),
    on: [.../** @type {NodeListOf<SVGElement>} */ (body.querySelectorAll(".bar.is-on"))].map((b) => b.dataset.bar),
    focus: body.contains(focused)
      ? {
          bar: focused.dataset.bar,
          radio: focused.matches("input") ? focused.value : undefined,
          summary: focused.matches("summary") ? spanOf(focused).dataset.span : undefined,
        }
      : undefined,
  };
}

function restore(seen) {
  const radio = (value) =>
    /** @type {HTMLInputElement | null} */ (body.querySelector(`input[name=usage-span][value="${value}"]`));
  if (seen.span && radio(seen.span)) {
    radio(seen.span).checked = true;
  }
  const spans = [.../** @type {NodeListOf<HTMLElement>} */ (body.querySelectorAll(".usage-span"))];
  for (const span of spans) {
    const table = /** @type {HTMLDetailsElement | null} */ (span.querySelector(".usage-table"));
    if (table && seen.open.includes(span.dataset.span)) {
      table.open = true;
    }
    const on = bars(span).find((b) => seen.on.includes(b.dataset.bar));
    if (on) {
      show(on);
      rove(span, on);
    }
  }
  const focus = seen.focus;
  if (focus?.bar) {
    bars(body).find((b) => b.dataset.bar === focus.bar)?.focus();
  } else if (focus?.radio) {
    radio(focus.radio)?.focus();
  } else if (focus?.summary) {
    spans.find((s) => s.dataset.span === focus.summary)?.querySelector("summary")?.focus();
  }
}

// Why the numbers are not current, in one line: that the poll got no answer, in
// the words the page was drawn with, or what the stream does. A refusal of the
// stream goes before the poll's.
const UNREACHED = offline?.textContent;
const HEAD = "These numbers are not up to date.";
// After the stream's last word the poll still renews the panel, so what stands
// still between two polls is what the stream brought.
const SECONDS = "The numbers of each second are not up to date.";
let missed = false;
let off = "";
let ended = false;
// How often the numbers were asked for, and which question's numbers are shown.
// One question may end after a later one: older numbers are not shown over newer
// ones, and a failure counts only where nothing was asked after it.
let asked = 0;
let shown = 0;

function sayOff() {
  const words = missed && !ended ? UNREACHED : off;
  if (offline.textContent !== words) {
    offline.textContent = words;
  }
}

async function redraw() {
  if (ended) {
    return;
  }
  asked += 1;
  const mine = asked;
  let answer;
  try {
    const response = await ask(answerAt, {
      cache: "no-store",
      signal: AbortSignal.timeout(WAIT_MS),
    });
    answer = response.ok ? await response.json() : undefined;
  } catch {
    answer = undefined;
  }
  const good = typeof answer?.panel === "string";
  if (ended || mine < shown || (!good && mine !== asked)) {
    return;
  }
  if (good) {
    shown = mine;
    // Without the stream this is how the page hears that its cards are others.
    differs(seenData(answer));
  }
  // What is on the page stops being current, and must not read as if it were.
  missed = !good;
  sayOff();
  if (!missed) {
    const seen = remember();
    body.innerHTML = answer.panel;
    setUp();
    restore(seen);
  }
}

// The 5-minute mean moves every AVERAGE_MS, the rest of the graph every
// second: a mean that changes each second reads as noise.
const AVERAGE_MS = 10000;
let averageAt = 0;

function swapGraph(graph, html) {
  const kept = graph.querySelector(".usage-avg");
  graph.innerHTML = html;
  const now = Date.now();
  if (kept && now - averageAt < AVERAGE_MS) {
    graph.querySelector(".usage-avg")?.replaceWith(kept);
  } else {
    averageAt = now;
  }
}

// One event of the live stream, its data read as JSON by the kit.
/** @param {import("./page-stream.render.js").StreamEvent} e */
function second(e) {
  if (e.type === "seen") {
    differs(seenData(e.data));
    return;
  }
  const data = e.type === "second" ? secondData(e.data) : null;
  if (!data) {
    return;
  }
  const flight = document.getElementById("usage-flight");
  if (flight && typeof data.flight === "string") {
    flight.innerHTML = data.flight;
  }
  const graph = document.getElementById("usage-second");
  if (graph && typeof data.html === "string") {
    swapGraph(graph, data.html);
  }
}

// What the live stream does. A refusal is the answer to the whole panel, so
// the poll ends with it. Once the stream is back the rest is read at once.
/** @param {import("./page-stream.render.js").Heard} now @param {unknown} why */
function heard(now, why) {
  if (now === "open") {
    off = "";
  } else if (now === "last") {
    off = (SECONDS + " " + why).trim();
  } else {
    off = offWords(HEAD, now, why);
  }
  ended = now === "ended";
  sayOff();
  if (now === "open" && missed) {
    redraw();
  }
}

if (panel) {
  // It stands empty before its words come, so that a screen reader tells them.
  offline.textContent = "";
  offline.role = "status";
  offline.hidden = false;
  panel.addEventListener("pointerover", (e) => barOf(e) && show(barOf(e)));
  panel.addEventListener("click", (e) => barOf(e) && show(barOf(e)));
  panel.addEventListener("focusin", (e) => {
    const bar = barOf(e);
    if (bar) {
      show(bar);
      rove(bar.closest(".usage-span"), bar);
    }
  });
  panel.addEventListener("keydown", keyMove);
  setUp();
  setInterval(redraw, EVERY_MS);
  follow(liveAt, { on: second, heard });
}

// What the person may read has changed when `seen` is not what the page was drawn
// by: the cards are drawn anew. A factory's page has none, and no such word.
/** @param {string | null} seen */
function differs(seen) {
  const drawn = drawnBy();
  if (seen && drawn !== null && seen !== drawn && document.querySelector("main.landing")) {
    look();
  }
}

// The new cards in place of those that changed. The token panel stays, which the
// poll redraws, and so does the view of the activity that was chosen.
onDrawn((page) => {
  const main = page.querySelector("main.landing");
  const here = document.querySelector("main.landing");
  if (!main || !here) {
    return;
  }
  const chosen = radioOn(here, "activity");
  // The server draws no page with this one, which a script of a factory's page puts in.
  const holds = document.getElementById("factory-holds");
  put(here, main, (a, b) => (a.id === "usage" ? b.id === "usage" : a.isEqualNode(b)));
  if (holds) {
    document.getElementById("usage")?.before(holds);
  }
  for (const part of [".topbar .tabs", ".topbar .links"]) {
    const [old, fresh] = [document.querySelector(part), page.querySelector(part)];
    if (old && fresh) {
      put(old, fresh);
    }
  }
  switchable(chosen);
  redraw();
});

// Millwright's activity, one view at a time: the whole industry's or one
// factory's. The server draws every view, so with no script they all show,
// one under the other.
function chooseView() {
  const activity = document.getElementById("activity");
  const on = radioOn(activity, "activity") ?? "";
  for (const view of /** @type {NodeListOf<HTMLElement>} */ (activity.querySelectorAll(".act-tab"))) {
    view.hidden = view.dataset.tab !== on;
  }
}

// Makes the activity's switch work, with `chosen` on when it still has that one.
/** @param {string} [chosen] */
function switchable(chosen) {
  const activity = document.getElementById("activity");
  if (!activity?.querySelector(".act-switch")) {
    return;
  }
  const inputs = /** @type {NodeListOf<HTMLInputElement>} */ (activity.querySelectorAll("input[name=activity]"));
  const kept = [...inputs].find((i) => i.value === chosen);
  if (kept) {
    kept.checked = true;
  }
  if (!activity.classList.contains("is-switched")) {
    activity.classList.add("is-switched");
    activity.addEventListener("change", chooseView);
  }
  chooseView();
}

switchable();
