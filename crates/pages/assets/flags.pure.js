// Whether a feature is in effect on this page. The shell writes the flags
// and the APIs industry serves on its root element, and a feature is on only
// when its flag is on and the API it needs is served:
//
//   const shell = /** @type {HTMLElement | null} */ (document.querySelector(".shell-bar"));
//   if (isOn(shell?.dataset, FEATURE.UI_VIEWS, "view-list=2.0")) …
//
// With no shell, no attribute or one that does not read, every feature is
// off. Pure: the element's dataset is handed in.

// A pair, its name as industry names an API (crates/wire/build.rs).
const PAIR = /^([a-z0-9-]+)=(.*)$/;
const VERSION = /^(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)$/;
// Each number of a version is a u32 to industry (its annex/fits.rs); a
// larger one does not read there, and here could be rounded.
const U32_MAX = 4294967295;

/** @param {string} value */
const isSwitch = (value) => value === "on" || value === "off";

/**
 * Whether `value` is major.minor, as industry reads an API's version.
 * @param {string} value
 */
const isVersion = (value) => VERSION.test(value) && value.split(".").every((n) => Number(n) <= U32_MAX);

/**
 * The pairs of `name=value,name=value`. One that does not read, or a name
 * given twice, and there are none: a list half read is not trusted.
 * @param {string | null | undefined} text
 * @param {(value: string) => boolean} reads whether a value reads
 * @returns {Map<string, string>}
 */
function pairs(text, reads) {
  const out = new Map();
  if (typeof text !== "string") return out;
  for (const item of text.split(",")) {
    const m = PAIR.exec(item);
    if (!m || !reads(m[2]) || out.has(m[1])) return new Map();
    out.set(m[1], m[2]);
  }
  return out;
}

/**
 * Whether the version served answers the one needed: the same major, and a
 * minor no lower, as industry judges it.
 * @param {string} needed
 * @param {string | undefined} served
 */
function answers(needed, served) {
  if (served === undefined) return false;
  const [needMajor, needMinor] = needed.split(".");
  const [major, minor] = served.split(".");
  return major === needMajor && Number(minor) >= Number(needMinor);
}

/**
 * @param {{ flags?: string, apis?: string } | null | undefined} data the dataset of the shell's root element
 * @param {import("./features.pure.js").FeatureName} feature
 * @param {string} [needs] the API it needs, `view-list=2.0`; left out, it needs none
 * @returns {boolean}
 */
export function isOn(data, feature, needs) {
  if (pairs(data?.flags, isSwitch).get(feature) !== "on") return false;
  if (needs === undefined) return true;
  const needed = [...pairs(needs, isVersion)];
  const served = pairs(data?.apis, isVersion);
  return needed.length > 0 && needed.every(([api, version]) => answers(version, served.get(api)));
}
