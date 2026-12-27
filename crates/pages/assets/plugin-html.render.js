// The element that shows the HTML a plugin's run wrote (tehas-standard
// proposals/std6-plugin-views.md 4.4). The plugin's code never runs here: the
// page hands over text, and this cleans it, shows it and carries what a person
// presses back to the page.
//
// The cleaning has two steps, both in a document that is not shown, so nothing
// in it loads. First the browser's own `setHTML()` with the standard's list, or
// DOMPurify where a browser has none. Then every element, attribute and value
// that is left is held to the list once more: both cleaners keep an address in
// `src` and in an svg's `fill`, and a browser fetches it with the person's
// cookies. The page's policy, which refuses inline script, stands behind both.
//
// What is seen: this element's own line and notes, and a box that clips. The
// view is in a shadow root of its own inside the box, so its style sheet can
// reach neither the box nor the page.
//
// Events of the element, each of which the page answers:
//   plugin-html:press  { action, args, done(text) }  a person pressed a button
//   plugin-html:path   { path }                      a link to another path
//   plugin-html:left-out { what }                    what the cleaning removed

import { LIST } from "./plugin-html-list.pure.js";
import { HTML_MAX, allowedValue, attributesOf, cssRefusal, elementName } from "./plugin-html.pure.js";
import { pressArgs } from "./plugin-html.wire.js";
import "../../../vendor/dompurify/purify.js";

/**
 * A run's output.
 * @typedef {{ html: string, css?: string, run?: { id: string, at: string } }} Output
 */
/**
 * What the page knows of the view from the plugin's approved entry: its label,
 * the actions its buttons may name, and the address of a file of its own.
 * @typedef {{ label: string, acts: string[], fileUrl?: (name: string) => string | null }} Entry
 */

/**
 * What TypeScript's library does not name yet: the browser's cleaner, and a
 * selection inside a shadow root.
 * @typedef {{ setHTML: (html: string, how: { sanitizer: unknown }) => void }} Cleans
 * @typedef {{ Sanitizer: new (list: typeof LIST) => unknown, DOMPurify: { sanitize: (html: string, how: typeof PURIFY) => DocumentFragment } }} Cleaners
 * @typedef {{ getComposedRanges?: (how: { shadowRoots: ShadowRoot[] }) => StaticRange[] }} Composed
 * @typedef {{ getSelection?: () => Selection | null }} Selects
 */

const NATIVE = "setHTML" in Element.prototype;
const PURIFY = {
  ALLOWED_TAGS: LIST.elements.map((e) => e.name),
  ALLOWED_ATTR: [...new Set([...LIST.attributes, ...LIST.elements.flatMap((e) => e.attributes)])],
  ALLOW_DATA_ATTR: false,
  ALLOW_ARIA_ATTR: false,
  RETURN_DOM_FRAGMENT: true,
};

/** @returns {Cleaners} */
const cleaners = () => /** @type {Cleaners} */ (/** @type {unknown} */ (globalThis));

/**
 * The nodes a page may show of `html`, and what was removed by the second step.
 * @param {string} html
 * @param {boolean} [native] the browser's own cleaner; a test names the other
 * @returns {{ nodes: ChildNode[], leftOut: string[] }}
 */
export function clean(html, native = NATIVE) {
  const inert = document.implementation.createHTMLDocument("");
  const root = inert.createElement("div");
  if (native) {
    const cleans = /** @type {Cleans} */ (/** @type {unknown} */ (root));
    cleans.setHTML(html, { sanitizer: new (cleaners().Sanitizer)(LIST) });
  } else {
    root.replaceChildren(inert.adoptNode(cleaners().DOMPurify.sanitize(html, PURIFY)));
  }
  const leftOut = [];
  for (const e of [...root.querySelectorAll("*")]) {
    const allowed = attributesOf(e.namespaceURI, e.localName);
    if (!allowed) {
      leftOut.push("<" + e.localName + ">");
      e.remove();
      continue;
    }
    for (const a of [...e.attributes]) {
      if (allowed.has(a.name) && allowedValue(a.name, a.value)) continue;
      leftOut.push(a.name + " on <" + e.localName + ">");
      e.removeAttributeNode(a);
    }
  }
  return { nodes: [...document.adoptNode(root).childNodes], leftOut };
}

const FRAME = new CSSStyleSheet();
FRAME.replaceSync(
  ":host{display:block}.box{contain:paint;overflow:clip;position:relative}.line{display:flex;flex-wrap:wrap;gap:.25rem .75rem;margin:0 0 .5rem;font-size:.85em}.note:empty,.leave[hidden]{display:none}.leave{overflow-wrap:anywhere}",
);

/** @param {string} tag @param {string} className */
const made = (tag, className, text = "") => Object.assign(document.createElement(tag), { className, textContent: text });

export class PluginHtml extends HTMLElement {
  /** @type {Entry} */
  #entry = { label: "", acts: [] };
  /** @type {Output | null} */
  #shown = null;
  /** @type {Output | null} An output that waits until no text is selected. */
  #waiting = null;
  #pressing = false;
  #stop = new AbortController();
  #sheet = new CSSStyleSheet();
  #label = made("strong", "label");
  #time = document.createElement("time");
  #note = made("span", "note");
  #leave = made("p", "leave");
  #box = made("div", "box");
  #root = made("div", "view");
  /** @type {ShadowRoot} */
  #view;

  constructor() {
    super();
    const own = this.attachShadow({ mode: "closed" });
    own.adoptedStyleSheets = [FRAME];
    this.#note.setAttribute("role", "status");
    this.#leave.hidden = true;
    const line = made("p", "line");
    line.append(this.#label, this.#time, this.#note);
    this.#box.append(this.#root);
    own.append(line, this.#leave, this.#box);
    // Open, so that a test and the page's own helpers can read it.
    this.#view = this.#root.attachShadow({ mode: "open" });
    this.#view.adoptedStyleSheets = [this.#sheet];
    this.#view.addEventListener("click", (e) => this.#click(/** @type {MouseEvent} */ (e)));
    this.#box.setAttribute("aria-busy", "true");
  }

  /** The shadow root the plugin's HTML is in. */
  get view() {
    return this.#view;
  }

  /** @param {Entry} entry */
  set entry(entry) {
    this.#entry = entry;
    this.#label.textContent = entry.label;
  }

  connectedCallback() {
    this.#stop = new AbortController();
    document.addEventListener("selectionchange", () => this.#settle(), { signal: this.#stop.signal });
    this.#settle();
  }

  disconnectedCallback() {
    this.#stop.abort();
  }

  /** Says that a run is on its way. What is shown stays. */
  loading() {
    this.#box.setAttribute("aria-busy", "true");
    this.#note.textContent = this.#shown ? "Updating." : "Loading.";
  }

  /** Says why there is no newer output. What is shown stays. @param {string} why */
  failed(why) {
    this.#box.setAttribute("aria-busy", "false");
    this.#note.textContent = (this.#shown ? "Not updated: " : "Nothing to show: ") + why;
  }

  /** Shows a run's output, or keeps it until the person has no text selected. @param {Output} output */
  show(output) {
    this.#waiting = output;
    this.#settle();
  }

  #settle() {
    if (!this.#waiting) return;
    if (this.#selected()) {
      this.#note.textContent = "A newer version waits while you have text selected.";
      return;
    }
    const output = this.#waiting;
    this.#waiting = null;
    this.#draw(output);
  }

  #selected() {
    const selection = document.getSelection();
    if (!selection || !this.isConnected) return false;
    const range = /** @type {Composed} */ (selection).getComposedRanges?.({ shadowRoots: [this.#view] })[0];
    if (range) {
      const same = range.startContainer === range.endContainer && range.startOffset === range.endOffset;
      return !same && [range.startContainer, range.endContainer].some((n) => n.getRootNode() === this.#view);
    }
    return Boolean(/** @type {Selects} */ (this.#view).getSelection?.()?.toString());
  }

  /** @param {Output} output */
  #draw(output) {
    if (output.html.length > HTML_MAX) return this.failed("the page is over " + HTML_MAX + " characters.");
    const css = output.css ?? "";
    const same = this.#shown && this.#shown.html === output.html && (this.#shown.css ?? "") === css;
    const notes = [];
    if (!same) {
      const { nodes, leftOut } = clean(output.html);
      for (const e of nodes.flatMap((n) => (n instanceof Element ? [n, ...n.querySelectorAll("img")] : []))) this.#file(e);
      const refused = cssRefusal(css);
      const back = this.#place();
      this.#sheet.replaceSync(refused ? "" : css);
      this.#view.replaceChildren(...nodes);
      back();
      if (leftOut.length) {
        notes.push("Parts of this view are left out.");
        this.#say("left-out", { what: leftOut });
      }
      if (refused) {
        notes.push("Its style is left out: " + refused + ".");
        this.#say("left-out", { what: ["the style sheet: " + refused] });
      }
      this.#leave.hidden = true;
    }
    const kept = same ? this.#note.dataset.kept ?? "" : notes.join(" ");
    this.#note.dataset.kept = kept;
    this.#note.textContent = kept;
    this.#shown = output;
    this.#time.textContent = output.run ? new Date(output.run.at).toLocaleString() : "";
    this.#time.dateTime = output.run?.at ?? "";
    this.#box.setAttribute("aria-busy", "false");
  }

  // A picture's name becomes the address of the view's own file.
  /** @param {Element} e */
  #file(e) {
    const name = e.localName === "img" ? e.getAttribute("src") : null;
    if (name === null) return;
    const url = this.#entry.fileUrl?.(name) ?? null;
    if (url === null) e.removeAttribute("src");
    else e.setAttribute("src", url);
  }

  // Notes the focus, the parts opened or closed, and what the person reads; the
  // function it gives puts them back, each by its id.
  #place() {
    const byId = (id) => this.#view.getElementById(id);
    const focus = this.#view.activeElement?.id;
    const parts = [.../** @type {NodeListOf<HTMLDetailsElement>} */ (this.#view.querySelectorAll("details[id]"))].map((d) => ({ id: d.id, open: d.open }));
    const reading = this.isConnected && this.getBoundingClientRect().top < 0;
    const first = reading ? [...this.#view.querySelectorAll("[id]")].find((e) => e.getBoundingClientRect().top >= 0) : undefined;
    const mark = first ? { id: first.id, top: first.getBoundingClientRect().top } : null;
    return () => {
      for (const { id, open } of parts) {
        const d = byId(id);
        if (d instanceof HTMLDetailsElement && d.open !== open) d.open = open;
      }
      if (focus) byId(focus)?.focus({ preventScroll: true });
      const now = mark && byId(mark.id);
      if (now) scrollBy({ top: now.getBoundingClientRect().top - mark.top, behavior: "instant" });
    };
  }

  /** @param {string} name @param {Record<string, unknown>} detail */
  #say(name, detail) {
    this.dispatchEvent(new CustomEvent("plugin-html:" + name, { detail }));
  }

  /** @param {MouseEvent} e */
  #click(e) {
    const on = e.target instanceof Element ? e.target.closest("a, button") : null;
    if (!on) return;
    e.preventDefault();
    if (on.localName === "button") return this.#press(on);
    const path = on.getAttribute("data-tehas-path");
    if (path !== null) return this.#say("path", { path });
    const href = on.getAttribute("href");
    if (href !== null) this.#leaving(href, /** @type {HTMLElement} */ (on));
  }

  /** @param {Element} button */
  #press(button) {
    const action = button.getAttribute("data-tehas-action");
    const args = pressArgs(button.getAttribute("data-tehas-args"));
    if (action === null || args === null || !this.#entry.acts.includes(action)) {
      this.#note.textContent = "This button names nothing the plugin may do.";
      return;
    }
    if (this.#pressing) return;
    this.#pressing = true;
    this.#note.textContent = "Working.";
    this.#say("press", {
      action,
      args,
      done: (/** @type {string} */ text) => {
        this.#pressing = false;
        this.#note.textContent = text;
      },
    });
  }

  // A link shows its address first; the person opens it from this element's own
  // line, which the view cannot draw or press.
  /** @param {string} href @param {HTMLElement} from */
  #leaving(href, from) {
    const open = Object.assign(document.createElement("a"), { href, target: "_blank", rel: "noopener noreferrer", textContent: "Open in a new tab" });
    const stay = Object.assign(document.createElement("button"), { type: "button", textContent: "Stay" });
    const close = () => {
      this.#leave.hidden = true;
      from.focus();
    };
    open.addEventListener("click", () => (this.#leave.hidden = true));
    stay.addEventListener("click", close);
    this.#leave.replaceChildren("This link goes to " + new URL(href).href + " ", open, " ", stay);
    this.#leave.hidden = false;
    open.focus();
  }
}

/**
 * Registers the element of a plugin's view and gives its name, or null when the
 * name is outside the grammar or taken: `a-b` with `c` and `a` with `b-c` make
 * one name, and the second is refused.
 * @param {string} plugin @param {string} view
 */
export function define(plugin, view) {
  const name = elementName(plugin, view);
  if (name === null || customElements.get(name)) return null;
  customElements.define(name, class extends PluginHtml {});
  return name;
}
