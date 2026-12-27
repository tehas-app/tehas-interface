// The rules of a plugin's HTML that need no page, and the files they come from.
// Run by scripts/verify.sh, or with:
// node --test crates/pages/tests/plugin_html.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync, readdirSync } from "node:fs";

import { LIST } from "../assets/plugin-html-list.pure.js";
import { CSS_MAX, allowedValue, attributesOf, cssRefusal, elementName } from "../assets/plugin-html.pure.js";
import { pressArgs } from "../assets/plugin-html.wire.js";

const VENDOR = new URL("../../../vendor/", import.meta.url);
const HTML = "http://www.w3.org/1999/xhtml";
const SVG = "http://www.w3.org/2000/svg";

test("the list is the standard's own", () => {
  assert.deepEqual(LIST, JSON.parse(readFileSync(new URL("tehas-standard/ui_plugin_html_list.json", VENDOR), "utf8")));
});

test("each vendored file is the one its manifest names, and there is no other", () => {
  for (const folder of ["dompurify/", "tehas-standard/"]) {
    const at = new URL(folder, VENDOR);
    const named = [...readFileSync(new URL("MANIFEST", at), "utf8").matchAll(/^file ([0-9a-f]{64}) (\S+)$/gm)];
    assert.deepEqual(named.map((m) => m[2]).sort(), readdirSync(at).filter((f) => f !== "MANIFEST").sort());
    for (const [, hash, name] of named) {
      assert.equal(createHash("sha256").update(readFileSync(new URL(name, at))).digest("hex"), hash, name);
    }
  }
});

test("an element is known by its namespace and its name", () => {
  assert.ok(attributesOf(HTML, "a")?.has("href"));
  assert.ok(attributesOf(HTML, "a")?.has("class"));
  assert.equal(attributesOf(HTML, "a")?.has("ping"), false);
  assert.equal(attributesOf(SVG, "a"), undefined);
  for (const name of ["script", "iframe", "main", "input", "style", "dialog"]) assert.equal(attributesOf(HTML, name), undefined, name);
});

test("a value is held to its pattern whole", () => {
  for (const [name, good, bad] of [
    ["href", ["https://example.org/a?b=1#c"], ["http://example.org/", "/signout", "//example.org", "javascript:1", "https://a.example/\n", " https://a.example/"]],
    ["src", ["chart.png", "a/b.svg"], ["/chart.png", "../a.png", "https://a.example/a.png", "data:image/png,", "a//b"]],
    ["fill", ["red", "#a1b2c3", "var(--good)"], ["url(/a)", "\\75rl(/a)", "red;", "rgb(1 2 3)", ""]],
    ["stroke", ["currentColor"], ["url(#a)"]],
    ["tabindex", ["0", "-1"], ["1", "00", ""]],
    ["data-tehas-path", ["pages/one"], ["/pages", "../pages", "a?b"]],
  ]) {
    for (const v of good) assert.ok(allowedValue(name, v), name + " " + v);
    for (const v of bad) assert.equal(allowedValue(name, v), false, name + " " + JSON.stringify(v));
  }
  assert.ok(allowedValue("class", "anything at all"));
});

test("a style sheet that loads or reaches out is refused, and says why", () => {
  assert.equal(cssRefusal('@media (min-width: 40rem) { .a::before { content: "url(x) @import"; color: var(--ink) } } /* url( */'), null);
  for (const [css, why] of [
    ["p{background:url(/a)}", "url()"],
    ["p{background:URL(/a)}", "URL()"],
    ["p{background:image-set('/a' 1x)}", "image-set()"],
    ["@import '/a';", "@import"],
    ["@font-face{font-family:a}", "@font-face"],
    ["p{background:\\75rl(/a)}", "an escape"],
    ['p{content:"\\"}url(/a)"}', "an escape"],
    [":host{contain:none}", ":host"],
    [":host-context(body){color:red}", "host-context"],
    ["::part(p){color:red}", "part"],
    ["::backdrop{color:red}", "::backdrop"],
    ["::slotted(p){color:red}", "slotted"],
    ["p{position : fixed}", "position: fixed"],
    [" ".repeat(CSS_MAX + 1), "characters"],
  ]) assert.ok(cssRefusal(css)?.includes(why), css.slice(0, 60) + " -> " + cssRefusal(css));
});

test("a press's arguments are an object or nothing", () => {
  assert.deepEqual(pressArgs(null), {});
  assert.deepEqual(pressArgs('{"a":1}'), { a: 1 });
  for (const bad of ["", "1", "null", "[]", "{a:1}"]) assert.equal(pressArgs(bad), null, bad);
});

test("an element's name comes from the approved entry's words alone", () => {
  assert.equal(elementName("coverage", "report"), "tehas-plugin-coverage-report");
  for (const [p, v] of [["", "a"], ["a", ""], ["A", "b"], ["a-", "b"], ["a", "-b"], ["a b", "c"], ["1a", "b"]]) assert.equal(elementName(p, v), null, p + "/" + v);
});
