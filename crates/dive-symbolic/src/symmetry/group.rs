//! The configured permutation group.
//!
//! Slice E4 fills this file. Ported from `scripts/symbolic/engine.py`
//! (`finite_group`, `rename_value`).

use crate::error::Error;
use crate::input::Symmetry;
use crate::ordered::OrderedMap;
use crate::pyrepr::Key;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "value-permutation symmetry";

/// A verified permutation group on model values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    /// The permuted model values.
    pub atoms: Vec<String>,
    /// Every permutation, identity included, sorted.
    pub permutations: Vec<Vec<usize>>,
    /// Generators chosen from `permutations`.
    pub generators: Vec<Vec<usize>>,
}

/// Verifies the exporter's permutation set and selects generators.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice E4 lands.
pub fn finite_group(declaration: &Symmetry) -> Result<Group, Error> {
    let _ = declaration;
    Err(Error::not_ported(AREA))
}

/// `key` with its model values renamed by `mapping`.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice E4 lands.
pub fn rename_value(key: &Key, mapping: &OrderedMap<String, String>) -> Result<Key, Error> {
    let _ = (key, mapping);
    Err(Error::not_ported(AREA))
}
