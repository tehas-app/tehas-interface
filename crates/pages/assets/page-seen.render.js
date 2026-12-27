// Puts what the server drew anew in the place of what a page has (page-seen.js).

/**
 * Whether two elements stand for the same. A framed view is told by its address,
 * since the frame changes what else is on it.
 * @param {Element} a @param {Element} b
 */
export function same(a, b) {
  const src = a.getAttribute("src");
  if (src && a.localName === "tehas-plugin-view") return b.getAttribute("src") === src;
  return a.isEqualNode(b);
}

/**
 * Puts the elements of `fresh` into `here`, and leaves those that are the same.
 * @param {Element} here @param {Element} fresh @param {(a: Element, b: Element) => boolean} [is]
 */
export function put(here, fresh, is = same) {
  const next = [...fresh.children];
  for (const old of [...here.children]) {
    if (!next.some((e) => is(old, e))) old.remove();
  }
  let at = here.firstElementChild;
  for (const e of next) {
    if (at && is(at, e)) at = at.nextElementSibling;
    else here.insertBefore(document.importNode(e, true), at);
  }
  while (at) {
    const gone = at;
    at = at.nextElementSibling;
    gone.remove();
  }
}
