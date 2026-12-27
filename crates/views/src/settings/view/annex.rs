//! The name of an annex's view site, as industry's settings have it, for the
//! tests.

pub(crate) use crate::testing::NAME;

/// The label an annex's view site carries after its name,
/// `<annex>-view` (#2528): the exact name the workshop serves the
/// annex's embedded plugin files on, read only, from the copy industry
/// vouched for. A sibling of the factories' sites, never a name under
/// one, and no factory may take it ([crate::reserved_factory_name]).
pub const VIEW_LABEL: &str = "-view";
