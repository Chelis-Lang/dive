//! Lowering a bound model to a packed program.
//!
//! Slice P1 fills this file. Ported from `scripts/symbolic/packed_codegen.py`
//! (`Rust.__init__`, `edge`, `action`, `emit`).

use super::program::Program;
use crate::error::Error;
use crate::model::Cx;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "packed search";

/// The packed program of the bound model.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice P1 lands.
pub fn lower(cx: &mut Cx<'_>) -> Result<Program, Error> {
    let _ = cx;
    Err(Error::not_ported(AREA))
}
