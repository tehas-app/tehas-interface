// Property tests for the rules of a plugin's HTML (R13): plugin-html.pure.js and
// the list in plugin-html-list.pure.js. Run by crates/pages/tests/it/islands.rs
// with the other model tests, or with:
//   node --test crates/pages/tests/plugin_html_props.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";

import { LIST } from "../assets/plugin-html-list.pure.js";
import { allowedValue, attributesOf, cssRefusal, elementName } from "../assets/plugin-html.pure.js";
import fc, { check } from "./fast_check.mjs";

const text = fc.string({ unit: "binary", maxLength: 40 });
const element = fc.constantFrom(...LIST.elements);
const AN_ADDRESS = "https://host.example/page/";

test("an element has the attributes of its own entry and the common ones, and no handler", () => {
  check(
    fc.property(element, fc.oneof(text, fc.constantFrom(...LIST.attributes, "onclick", "style", "popover", "ping")), (e, name) => {
      const has = attributesOf(e.namespace, e.name);
      assert.equal(has.has(name), LIST.attributes.includes(name) || e.attributes.includes(name));
      assert.ok(![...has].some((a) => a.startsWith("on") || a === "style"));
    }),
    500,
  );
});

test("an address that is allowed leads to https, and to no place of the host", () => {
  const part = fc.constantFrom("https://", "http://", "//", "/", "\\", "a", ".example", "@", ":443", "?", "#", " ", "\n", "\t", "javascript:", "data:", "..");
  const address = fc.oneof(text, fc.array(part, { maxLength: 7 }).map((p) => p.join("")), text.map((t) => "https://a.example/" + t));
  check(
    fc.property(address, (href) => {
      if (!allowedValue("href", href)) return;
      const url = new URL(href, AN_ADDRESS);
      assert.equal(url.protocol, "https:");
      assert.notEqual(url.origin, new URL(AN_ADDRESS).origin);
      assert.equal(url.username + url.password, "");
    }),
    2000,
  );
});

test("a picture's name and a path stay below the view's own place", () => {
  const part = fc.constantFrom("..", ".", "/", "a", "b.png", "\\", ":", "%2e", "?", "#", "-", "_");
  check(
    fc.property(fc.constantFrom("src", "data-tehas-path"), fc.oneof(text, fc.array(part, { maxLength: 8 }).map((p) => p.join(""))), (name, value) => {
      if (allowedValue(name, value)) assert.equal(new URL(value, AN_ADDRESS).href, AN_ADDRESS + value);
    }),
    2000,
  );
});

test("a colour that is allowed calls nothing but a variable", () => {
  check(
    fc.property(fc.constantFrom("fill", "stroke"), fc.oneof(text, text.map((t) => "url(" + t + ")"), text.map((t) => "var(--" + t + ")")), (name, value) => {
      if (allowedValue(name, value)) assert.match(value, /^[A-Za-z0-9#]+$|^var\(--[a-z0-9-]+\)$/);
    }),
    2000,
  );
});

test("a sheet with a load outside its comments and strings is refused, whatever stands around it", () => {
  const calm = fc.constantFrom("", " ", "p{color:red}", "/* url( */", 'p{content:"url("}', "p{content:'@import'}", "@media print{p{color:red}}", "\n");
  const load = fc.constantFrom("p{background:url(/a)}", "@import '/a';", "p{background:URL( '/a')}", "@font-face{src:url(/a)}", "p{cursor:image-set('/a' 1x)}", "p{color:\\75rl(/a)}");
  const around = fc.array(calm, { maxLength: 5 }).map((p) => p.join(""));
  check(
    fc.property(around, load, around, (before, bad, after) => {
      assert.equal(cssRefusal(before + after), null);
      assert.notEqual(cssRefusal(before + bad + after), null);
    }),
    1000,
  );
});

test("an element's name is one a page can define, or null", () => {
  check(
    fc.property(fc.oneof(text, fc.stringMatching(/^[a-z0-9-]{0,12}$/)), fc.stringMatching(/^[a-z0-9-]{0,12}$/), (plugin, view) => {
      const name = elementName(plugin, view);
      if (name !== null) assert.match(name, /^tehas-plugin(-[a-z0-9]+){2,}$/);
    }),
    1000,
  );
});
