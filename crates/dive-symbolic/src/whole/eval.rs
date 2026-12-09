//! The whole-values evaluator.
//!
//! Slice W1 fills this file. Ported from `scripts/symbolic/finite_values.py`
//! (`ground`, `combine`, `bindings_for`, `value`, `equal_values`,
//! `total_value`, `predicate`).

use dive_ir::ExprId;

use super::Model;
use crate::bdd::Bdd;
use crate::error::Error;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "whole-values model";

/// The states that satisfy a state predicate.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice W1 lands.
pub fn predicate(model: &mut Model, expr: ExprId) -> Result<Bdd, Error> {
    let _ = (model, expr);
    Err(Error::not_ported(AREA))
}
