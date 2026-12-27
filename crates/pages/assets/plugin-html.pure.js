// What a plugin's HTML and style sheet may hold, decided without a page
// (tehas-standard proposals/std6-plugin-views.md 4.4). The element that shows
// them is plugin-html.render.js.

import { LIST } from "./plugin-html-list.pure.js";

/** The most characters of a view's HTML, and of its style sheet. */
export const HTML_MAX = 2097152;
export const CSS_MAX = 262144;

/** @type {Map<string, Set<string>>} The attributes of each element, by its namespace and name. */
const ELEMENTS = new Map(LIST.elements.map((e) => [e.namespace + " " + e.name, new Set([...LIST.attributes, ...e.attributes])]));
const VALUES = new Map(Object.entries(LIST.values).map(([name, rule]) => [name, new RegExp("^(?:" + rule + ")$")]));
const AT_RULES = new Set(LIST.styles.atRules);
const CALLS = new Set(LIST.styles.functions);

/**
 * The attributes an element may have, or undefined when it is not on the list.
 * @param {string | null} namespace @param {string} name
 */
export const attributesOf = (namespace, name) => ELEMENTS.get(namespace + " " + name);

/** Whether an attribute the list names may hold `value`. @param {string} name @param {string} value */
export function allowedValue(name, value) {
  const rule = VALUES.get(name);
  return !rule || rule.test(value);
}

// Comments and strings blanked, so that a word in one is no word of the sheet.
/** @param {string} css */
const plainCss = (css) => css.replace(/\/\*[\s\S]*?(?:\*\/|$)|"[^"\n]*(?:"|\n|$)|'[^'\n]*(?:'|\n|$)/g, " ");
const OUTSIDE = /:(?:host(?:-context)?|root)\b|::(?:slotted|part|backdrop|view-transition[a-z-]*)\b/i;

/**
 * Why a style sheet is refused, or null. A sheet that breaks one rule is
 * refused whole: what a browser makes of the rest is not ours to guess.
 * @param {string} css
 * @returns {string | null}
 */
export function cssRefusal(css) {
  if (css.length > CSS_MAX) return "it is over " + CSS_MAX + " characters";
  // An escape can hide a word, in a string as well.
  if (css.includes("\\")) return "it holds an escape";
  const plain = plainCss(css);
  for (const [, name] of plain.matchAll(/@([A-Za-z-]+)/g)) if (!AT_RULES.has(name.toLowerCase())) return "it uses @" + name;
  for (const [, name] of plain.matchAll(/([A-Za-z-]+)\(/g)) if (!CALLS.has(name.toLowerCase())) return "it uses " + name + "()";
  const outside = OUTSIDE.exec(plain);
  if (outside) return "it styles " + outside[0] + ", which is outside the view";
  if (/position\s*:\s*fixed/i.test(plain)) return "it uses position: fixed";
  return null;
}

const NAME = /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/;

/** The element's name for a plugin's view, from its approved entry, or null. @param {string} plugin @param {string} view */
export function elementName(plugin, view) {
  return NAME.test(plugin) && NAME.test(view) ? "tehas-plugin-" + plugin + "-" + view : null;
}
