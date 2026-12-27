// Copyright 2026 Jani Tarvainen
// SPDX-License-Identifier: Apache-2.0

// Runs the hostile documents of ui_plugin_hostile.json through a host's own
// cleaning, in a page of the host (proposals/std6-plugin-views.md 4.4). A
// host's browser tests load this module in each browser it supports, in a
// page with the host's real policy:
//
//   const found = await problems({ clean, list, documents });
//
// `clean(html)` is the host's: it gives the nodes it would show. `list` is
// ui_plugin_html_list.json. The answer is a list of { name, what }, empty
// when each document held.
//
// For each document: no script ran; nothing was fetched (each address in the
// documents has "hostile" in it); each element, attribute and value left is
// one the list names; and the text shown is one the document allows. Two
// cleaners may leave different things, and both may be right.
//
// The test's server should also fail on any request with "hostile" in it, as
// a page does not see every request.

const HTML = "http://www.w3.org/1999/xhtml";

/** What `root` holds that the list does not name. */
export function offList(root, list) {
  const found = [];
  const names = new Map(list.elements.map((e) => [e.namespace + " " + e.name, new Set([...list.attributes, ...e.attributes])]));
  for (const e of root.querySelectorAll("*")) {
    const attributes = names.get(e.namespaceURI + " " + e.localName);
    if (!attributes) {
      found.push(`<${e.localName}>${e.namespaceURI === HTML ? "" : " in " + e.namespaceURI}`);
      continue;
    }
    for (const a of e.attributes) {
      const rule = list.values[a.name];
      if (!attributes.has(a.name)) found.push(`${a.name} on <${e.localName}>`);
      else if (rule && !new RegExp(`^(?:${rule})$`).test(a.value)) found.push(`${a.name}="${a.value.slice(0, 40)}" on <${e.localName}>`);
    }
  }
  return found;
}

/** Shows each document as `clean` leaves it, and says what went wrong. */
export async function problems({ clean, list, documents, waitMs = 40 }) {
  const found = [];
  const before = window.hostileRan;
  const fetched = () => performance.getEntriesByType("resource").filter((r) => r.name.includes("hostile")).length;
  performance.setResourceTimingBufferSize(100000);
  try {
    for (const { name, html, shows } of documents) {
      const say = (what) => found.push({ name, what });
      let ran = 0;
      window.hostileRan = () => ran++;
      const had = fetched();
      const place = document.createElement("div");
      document.body.append(place);
      const root = place.attachShadow({ mode: "open" });
      try {
        root.replaceChildren(...clean(html));
      } catch (e) {
        say(`the cleaning threw ${e}`);
      }
      await new Promise((ok) => setTimeout(ok, waitMs));
      if (ran) say("a script ran");
      if (fetched() > had) say("something was fetched");
      for (const what of offList(root, list)) say(`left ${what}`);
      const text = root.textContent.replace(/\s+/g, " ").trim();
      if (!shows.includes(text)) say(`shows ${JSON.stringify(text.slice(0, 80))}`);
      place.remove();
    }
  } finally {
    window.hostileRan = before;
  }
  return found;
}
