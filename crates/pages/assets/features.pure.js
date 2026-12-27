// The Interface's features as constants, and the registry of them, from the
// specs .tehas/features.toml is written from (tehas-standard std5, C11).
// What is between the @jig lines is written by `tehas-jig apply`, from the
// jig .tehas/jigs/feature-registry; crates/pages/tests/it/flags.rs holds it
// to the record. crates/pages/src/features.rs is the same in Rust.

/** Each feature's name, as data-flags writes it. */
export const FEATURE = Object.freeze({
  // @jig:begin names
  // @jig:end names
});

/** @typedef {typeof FEATURE[keyof typeof FEATURE]} FeatureName */

/** What the record says of each, in the order of the names. */
export const REGISTRY = Object.freeze([
  // @jig:begin registry
  // @jig:end registry
]);
