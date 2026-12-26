// Draws what a factory holds for a person, on the page of the factory. Each text of
// industry's goes in as text, and is set apart, so that the letters of one, written
// from right to left, do not move what stands beside it.

import { Kit } from "./kit.js";

const { el } = Kit;

/** @typedef {import("./factory-holds.model.js").Row} Row */
/** @typedef {import("./factory-holds.model.js").Holds} Holds */

/** @param {Row} row @param {string} tickets */
function item(row, tickets) {
  return el(
    "li",
    null,
    el(
      "p",
      null,
      el("a", { href: tickets + row.issue, text: "#" + row.issue }),
      row.why !== "" && [" ", el("bdi", { class: "holds-why", text: row.why })],
      row.text !== "" && [" ", el("bdi", { text: row.text })],
    ),
    row.clear !== "" && el("p", { class: "holds-clear" }, el("bdi", { text: row.clear })),
    row.cut && el("p", { class: "quiet" }, "This cannot be shown whole here. ", el("code", { text: "tehas status" }), " has it."),
  );
}

/** How old the list is, or nothing while it is new. @param {number} age */
const old = (age) => (age ? "As of " + Kit.ago(0, age) : "");

/**
 * The section of `holds`; a ticket opens at `tickets` and its number.
 * @param {Holds} holds @param {string} tickets
 */
export function section(holds, tickets) {
  const rows = holds.rows.map((row) => item(row, tickets));
  return el(
    "section",
    { class: "panel holds", id: "factory-holds" },
    el("div", { class: "panel-head" }, el("h2", { text: "What this factory holds" }), el("span", { text: old(holds.age) })),
    el(
      "div",
      { class: "pad" },
      holds.said !== "" && el("p", { class: "quiet", dir: "auto", text: holds.said }),
      rows.length > 0 && el("ul", { class: "holds-list" }, rows),
      holds.more > 0 && el("p", { class: "quiet", text: "and " + holds.more + " more" }),
    ),
  );
}

/** Says a new age on a section whose rows are the same. @param {HTMLElement} on @param {number} age */
export function aged(on, age) {
  const said = on.querySelector(".panel-head span");
  if (said && said.textContent !== old(age)) said.textContent = old(age);
}

/**
 * Puts `fresh` in the place of `now`, above the token panel where the page had none.
 * A page whose panel is gone gets none.
 * @param {HTMLElement | null} now @param {HTMLElement | null} fresh
 */
export function put(now, fresh) {
  if (now?.isConnected) {
    if (fresh) now.replaceWith(fresh);
    else now.remove();
  } else if (fresh) {
    document.getElementById("usage")?.before(fresh);
  }
}
