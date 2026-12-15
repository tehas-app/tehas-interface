// The Interface's features as constants, and the registry of them, from the
// specs .tehas/features.toml is written from (tehas-standard std5, C11).
// What is between the @jig lines is written by `tehas-jig apply`, from the
// jig .tehas/jigs/feature-registry; crates/pages/tests/it/flags.rs holds it
// to the record. crates/pages/src/features.rs is the same in Rust.

/** Each feature's name, as data-flags writes it. */
export const FEATURE = Object.freeze({
  // @jig:begin names
  /** An annex's screens open through the Interface's forwarding door */
  UI_DOOR: "ui-door",
  /** The pages' scripts, styles, fonts and images are served by the Interface's server crate */
  UI_FILES: "ui-files",
  /** The page routes industry serves are built from the Interface's registrations */
  UI_ROUTER: "ui-router",
  /** Signing in and out is served by the Interface */
  UI_SIGNIN: "ui-signin",
  /** The lists of views and the annexes' view pages come from the Interface */
  UI_VIEWS: "ui-views",
  // @jig:end names
});

/** @typedef {typeof FEATURE[keyof typeof FEATURE]} FeatureName */

/** What the record says of each, in the order of the names. */
export const REGISTRY = Object.freeze([
  // @jig:begin registry
  Object.freeze({ name: "ui-door", state: "building", default: false }),
  Object.freeze({ name: "ui-files", state: "building", default: false }),
  Object.freeze({ name: "ui-router", state: "building", default: false }),
  Object.freeze({ name: "ui-signin", state: "building", default: false }),
  Object.freeze({ name: "ui-views", state: "building", default: false }),
  // @jig:end registry
]);
