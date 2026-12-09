//! Admission to the whole-values model.
//!
//! Slice W1 fills this file. Ported from `scripts/symbolic/finite_values.py`
//! (`supported_configuration`, `whole_record_layout`).

use dive_ir::ExprId;

use crate::error::Error;
use crate::input::SymbolicInput;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "whole-values model";

/// Whether `layout` is a layout the whole-values model takes.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice W1 lands.
pub fn whole_record_layout(input: &SymbolicInput, layout: ExprId) -> Result<bool, Error> {
    let _ = (input, layout);
    Err(Error::not_ported(AREA))
}
