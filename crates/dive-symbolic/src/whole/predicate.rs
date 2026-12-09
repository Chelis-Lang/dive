//! Whole-values predicate files.
//!
//! Slice W2 fills this file. Ported from `scripts/symbolic/finite_values.py`
//! (`layout_digest`, `save_predicate`, `verify_predicate`).

use super::Model;
use crate::error::Error;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "whole-values predicates";

/// The outcome of checking a whole-values predicate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verified {
    /// The obligation that failed, if any.
    pub failed: Option<String>,
    /// Whether a valid seal stood in for the transition obligations.
    pub authorized: bool,
}

/// Checks the predicate in `predicate` for induction.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice W2 lands.
pub fn verify(
    model: &mut Model,
    predicate: &[u8],
    proof_key: Option<&[u8]>,
) -> Result<Verified, Error> {
    let _ = (model, predicate, proof_key);
    Err(Error::not_ported(AREA))
}

/// The bytes of the predicate file for the model's closure, sealed when
/// there is a proof key. `None` when the model has no closure.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice W2 lands.
pub fn save(model: &mut Model, proof_key: Option<&[u8]>) -> Result<Option<Vec<u8>>, Error> {
    let _ = (model, proof_key);
    Err(Error::not_ported(AREA))
}
