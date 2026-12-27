// The HTML list of tehas-standard (vendor/tehas-standard/ui_plugin_html_list.json):
// what a plugin's HTML and style sheet may hold. A page's script cannot import
// JSON in every browser we support, so it is here as a module. Never edit it by
// hand: plugin_html.test.mjs holds it equal to the standard's file.

export const LIST = {
 "comments": false,
 "dataAttributes": false,
 "attributes": [
  "aria-atomic",
  "aria-busy",
  "aria-controls",
  "aria-current",
  "aria-describedby",
  "aria-description",
  "aria-expanded",
  "aria-hidden",
  "aria-label",
  "aria-labelledby",
  "aria-level",
  "aria-live",
  "aria-pressed",
  "aria-sort",
  "class",
  "data-state",
  "dir",
  "hidden",
  "id",
  "lang",
  "role",
  "tabindex",
  "title"
 ],
 "values": {
  "href": "https://[A-Za-z0-9][A-Za-z0-9.-]*(:[0-9]{1,5})?([/?#][^\\s\\\\\\\"<>]*)?",
  "src": "[A-Za-z0-9_][A-Za-z0-9_-]*(\\.[A-Za-z0-9_-]+)*(/[A-Za-z0-9_][A-Za-z0-9_-]*(\\.[A-Za-z0-9_-]+)*)*",
  "data-tehas-path": "[a-z0-9][A-Za-z0-9._-]*(/[A-Za-z0-9][A-Za-z0-9._-]*)*",
  "fill": "[A-Za-z]+|#[0-9A-Fa-f]{3,8}|var\\(--[a-z0-9-]+\\)",
  "stroke": "[A-Za-z]+|#[0-9A-Fa-f]{3,8}|var\\(--[a-z0-9-]+\\)",
  "tabindex": "0|-1"
 },
 "styles": {
  "atRules": [
   "container",
   "keyframes",
   "layer",
   "media",
   "supports"
  ],
  "functions": [
   "and",
   "attr",
   "calc",
   "clamp",
   "color-mix",
   "conic-gradient",
   "counter",
   "counters",
   "cubic-bezier",
   "dir",
   "fit-content",
   "has",
   "hsl",
   "hsla",
   "is",
   "lang",
   "light-dark",
   "linear",
   "linear-gradient",
   "matrix",
   "max",
   "min",
   "minmax",
   "not",
   "nth-child",
   "nth-last-child",
   "nth-last-of-type",
   "nth-of-type",
   "oklab",
   "oklch",
   "or",
   "radial-gradient",
   "repeat",
   "repeating-linear-gradient",
   "rgb",
   "rgba",
   "rotate",
   "scale",
   "scalex",
   "scaley",
   "selector",
   "skew",
   "steps",
   "style",
   "translate",
   "translatex",
   "translatey",
   "var",
   "where"
  ]
 },
 "elements": [
  {
   "name": "a",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": [
    "data-tehas-path",
    "href"
   ]
  },
  {
   "name": "abbr",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "article",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "aside",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "b",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "bdi",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "blockquote",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "br",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "button",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": [
    "data-tehas-action",
    "data-tehas-args",
    "disabled",
    "type"
   ]
  },
  {
   "name": "caption",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "cite",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "code",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "col",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": [
    "span"
   ]
  },
  {
   "name": "colgroup",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": [
    "span"
   ]
  },
  {
   "name": "dd",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "del",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "details",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": [
    "name",
    "open"
   ]
  },
  {
   "name": "dfn",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "div",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "dl",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "dt",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "em",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "figcaption",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "figure",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "footer",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "h1",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "h2",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "h3",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "h4",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "h5",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "h6",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "header",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "hr",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "i",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "img",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": [
    "alt",
    "height",
    "src",
    "width"
   ]
  },
  {
   "name": "ins",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "kbd",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "li",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": [
    "value"
   ]
  },
  {
   "name": "mark",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "meter",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": [
    "high",
    "low",
    "max",
    "min",
    "optimum",
    "value"
   ]
  },
  {
   "name": "nav",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "ol",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": [
    "reversed",
    "start",
    "type"
   ]
  },
  {
   "name": "p",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "pre",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "progress",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": [
    "max",
    "value"
   ]
  },
  {
   "name": "q",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "s",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "samp",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "section",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "small",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "span",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "strong",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "sub",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "summary",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "sup",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "table",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "tbody",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "td",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": [
    "colspan",
    "headers",
    "rowspan"
   ]
  },
  {
   "name": "tfoot",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "th",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": [
    "abbr",
    "colspan",
    "headers",
    "rowspan",
    "scope"
   ]
  },
  {
   "name": "thead",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "time",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": [
    "datetime"
   ]
  },
  {
   "name": "tr",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "u",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "ul",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "var",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "wbr",
   "namespace": "http://www.w3.org/1999/xhtml",
   "attributes": []
  },
  {
   "name": "svg",
   "namespace": "http://www.w3.org/2000/svg",
   "attributes": [
    "fill",
    "fill-opacity",
    "fill-rule",
    "height",
    "opacity",
    "preserveAspectRatio",
    "stroke",
    "stroke-dasharray",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-opacity",
    "stroke-width",
    "transform",
    "viewBox",
    "width"
   ]
  },
  {
   "name": "g",
   "namespace": "http://www.w3.org/2000/svg",
   "attributes": [
    "fill",
    "fill-opacity",
    "fill-rule",
    "opacity",
    "stroke",
    "stroke-dasharray",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-opacity",
    "stroke-width",
    "transform"
   ]
  },
  {
   "name": "path",
   "namespace": "http://www.w3.org/2000/svg",
   "attributes": [
    "d",
    "fill",
    "fill-opacity",
    "fill-rule",
    "opacity",
    "stroke",
    "stroke-dasharray",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-opacity",
    "stroke-width",
    "transform"
   ]
  },
  {
   "name": "rect",
   "namespace": "http://www.w3.org/2000/svg",
   "attributes": [
    "fill",
    "fill-opacity",
    "fill-rule",
    "height",
    "opacity",
    "rx",
    "ry",
    "stroke",
    "stroke-dasharray",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-opacity",
    "stroke-width",
    "transform",
    "width",
    "x",
    "y"
   ]
  },
  {
   "name": "circle",
   "namespace": "http://www.w3.org/2000/svg",
   "attributes": [
    "cx",
    "cy",
    "fill",
    "fill-opacity",
    "fill-rule",
    "opacity",
    "r",
    "stroke",
    "stroke-dasharray",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-opacity",
    "stroke-width",
    "transform"
   ]
  },
  {
   "name": "ellipse",
   "namespace": "http://www.w3.org/2000/svg",
   "attributes": [
    "cx",
    "cy",
    "fill",
    "fill-opacity",
    "fill-rule",
    "opacity",
    "rx",
    "ry",
    "stroke",
    "stroke-dasharray",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-opacity",
    "stroke-width",
    "transform"
   ]
  },
  {
   "name": "line",
   "namespace": "http://www.w3.org/2000/svg",
   "attributes": [
    "fill",
    "fill-opacity",
    "fill-rule",
    "opacity",
    "stroke",
    "stroke-dasharray",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-opacity",
    "stroke-width",
    "transform",
    "x1",
    "x2",
    "y1",
    "y2"
   ]
  },
  {
   "name": "polyline",
   "namespace": "http://www.w3.org/2000/svg",
   "attributes": [
    "fill",
    "fill-opacity",
    "fill-rule",
    "opacity",
    "points",
    "stroke",
    "stroke-dasharray",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-opacity",
    "stroke-width",
    "transform"
   ]
  },
  {
   "name": "polygon",
   "namespace": "http://www.w3.org/2000/svg",
   "attributes": [
    "fill",
    "fill-opacity",
    "fill-rule",
    "opacity",
    "points",
    "stroke",
    "stroke-dasharray",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-opacity",
    "stroke-width",
    "transform"
   ]
  },
  {
   "name": "text",
   "namespace": "http://www.w3.org/2000/svg",
   "attributes": [
    "dominant-baseline",
    "dx",
    "dy",
    "fill",
    "fill-opacity",
    "fill-rule",
    "font-size",
    "opacity",
    "stroke",
    "stroke-dasharray",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-opacity",
    "stroke-width",
    "text-anchor",
    "transform",
    "x",
    "y"
   ]
  },
  {
   "name": "tspan",
   "namespace": "http://www.w3.org/2000/svg",
   "attributes": [
    "dx",
    "dy",
    "fill",
    "fill-opacity",
    "fill-rule",
    "opacity",
    "stroke",
    "stroke-dasharray",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-opacity",
    "stroke-width",
    "transform",
    "x",
    "y"
   ]
  }
 ]
};
