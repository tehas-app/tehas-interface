// The landing page's one client. The page follows its live stream with the
// pages' one function (page-stream.render.js): the blocks that move each second
// are drawn by the server and arrive as JSON, and that one reading is checked
// here, at the edge, as the ticket's press is in its wire module.

// What the stream's `second` event carries: the two blocks the server
// drew, the line of requests in flight and the graph's body. The page
// reads only these, and only as text, as it always did.
/**
 * @typedef {{ flight?: unknown, html?: unknown }} SecondData
 */

// What the stream's `seen` event carries: the value that says what the person may
// read now, as the page itself has it (page-seen.js). Null when it holds none.
/** @param {unknown} data @returns {string | null} */
export function seenData(data) {
  const seen = data && typeof data === "object" ? /** @type {{ seen?: unknown }} */ (data).seen : null;
  return typeof seen === "string" ? seen : null;
}

// A `second` event's data as the page reads it, or null when it holds nothing
// to draw: such a second draws nothing.
/** @param {unknown} data @returns {SecondData | null} */
export function secondData(data) {
  return data && typeof data === "object" ? data : null;
}
