//! The seal of a whole-values predicate.
//!
//! Slice W2 fills this file. Ported from `scripts/symbolic/finite_values.py`
//! (`seal`).

use super::Model;
use crate::error::Error;
use crate::pyjson::Json;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "whole-values predicates";

/// The seal of `payload` for this model's relation under `key`.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice W2 lands.
pub fn seal(model: &Model, payload: &Json, key: &[u8]) -> Result<String, Error> {
    let _ = (model, payload, key);
    Err(Error::not_ported(AREA))
}
