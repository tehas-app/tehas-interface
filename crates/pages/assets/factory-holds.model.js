// What a factory holds for a person, read from the answer of the page's held.json
// (industry's call 34) into what the page shows. Every text keeps its words, with one
// blank for a run of them: industry's words are other people's, and none of them is
// markup here.

// Blanks in a row, the wide ones and the letters that draw nothing among them, with
// what is not there to see between them. A run of them could push a text to where the
// next row begins.
const BLANKS = /[\s\u115f\u1160\u2800\u3164\uffa0](?:(?:(?![\s\u115f\u1160\u2800\u3164\uffa0])\p{Default_Ignorable_Code_Point})*[\s\u115f\u1160\u2800\u3164\uffa0])*/gu;

// An age is told once the list is older than this, in seconds.
const NEW_FOR = 60;

/**
 * One thing that waits. `clear` is a sentence that says what a person does about it,
 * and no command. `cut` is whether that is not whole.
 * @typedef {{ issue: number, why: string, text: string, clear: string, cut: boolean }} Row
 */

/**
 * What the section shows: the sentence in place of a list, or the rows, how many more
 * there are, and the age of the list in seconds where it is told, else 0.
 * @typedef {{ said: string, rows: Row[], more: number, age: number }} Holds
 */

/** @param {unknown} value @returns {Record<string, unknown> | null} */
function fields(value) {
  return value && typeof value === "object" ? /** @type {Record<string, unknown>} */ (value) : null;
}

/** A text of the answer, with one blank for each run. @param {unknown} value */
const words = (value) => (typeof value === "string" ? value.replace(BLANKS, " ").trim() : "");

/** A whole number above zero, else 0. @param {unknown} value */
const count = (value) => (typeof value === "number" && Number.isSafeInteger(value) && value > 0 ? value : 0);

/** @param {unknown} value @returns {Row | null} */
function row(value) {
  const held = fields(value);
  const issue = count(held?.issue);
  if (!held || !issue) return null;
  const [why, text, clear] = [words(held.why), words(held.text), words(held.clear)];
  const cut = held.cut !== undefined && held.cut !== false;
  return { issue, why, text, clear, cut };
}

/**
 * What the section shows of `answer`, or null where the page has no section: nothing
 * waits, or it is no answer of this call.
 * @param {unknown} answer
 * @returns {Holds | null}
 */
export function holdsOf(answer) {
  const all = fields(answer);
  if (!all) return null;
  if (all.held === null) {
    const said = words(all.said);
    return said === "" ? null : { said, rows: [], more: 0, age: 0 };
  }
  if (!Array.isArray(all.held)) return null;
  const rows = all.held.map(row).filter((r) => r !== null);
  if (rows.length !== all.held.length) return null;
  const more = count(all.more);
  if (rows.length === 0 && more === 0) return null;
  const age = count(all.age);
  return { said: "", rows, more, age: age > NEW_FOR ? age : 0 };
}
