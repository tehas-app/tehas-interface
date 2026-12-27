// What a button of a plugin's HTML carries, read as JSON (plugin-html.render.js).

/**
 * The arguments of a button, or null when they are not a JSON object.
 * @param {string | null} text
 * @returns {Record<string, unknown> | null}
 */
export function pressArgs(text) {
  if (text === null) return {};
  try {
    const args = JSON.parse(text);
    return args !== null && typeof args === "object" && !Array.isArray(args) ? args : null;
  } catch {
    return null;
  }
}
