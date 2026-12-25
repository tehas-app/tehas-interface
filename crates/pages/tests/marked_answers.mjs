// Answers to a press with markup in each of their words, for the test pages of
// every script that shows one: the words come from the server as they are, and
// a page writes them as text.

/** The markup in the field `name`: an image that runs script when it is one. @param {string} name */
export const marked = (name) => '<img src="no-such-image" alt="' + name + '" onerror="window.markupRan = true">';

/** An answer's body with markup in every word a page may show. */
export const words = () => ({
  title: "Not taken: " + marked("title"),
  holder: "Viewer 3 " + marked("holder"),
  said: "Done: " + marked("said"),
  shown: "Shown: " + marked("shown"),
});

/** The answers that are no page's own yes, one of each kind that a page tells apart. @returns {[number, object][]} */
export const answers = () => [200, 401, 404, 409, 423, 429, 501, 502, 503, 504].map((status) => [status, { status, ...words() }]);

/** Fails when some of the markup is an element by now, or has run. @param {string} of */
export async function onlyText(of) {
  // An image that cannot be read says so a little later.
  await new Promise((r) => setTimeout(r, 30));
  const made = document.querySelectorAll('img[src="no-such-image"]').length;
  if (made || Reflect.get(window, "markupRan")) throw new Error(of + ": the words of an answer are markup on the page");
}

/** Fails unless `text` holds the markup of the field `name` as it was written. @param {string} of @param {string} text @param {string} name */
export function shows(of, text, name) {
  if (!text.includes(marked(name))) throw new Error(of + ": " + name + " is not shown as it was written: " + text);
}
