//! Orbit ranks of packed states.
//!
//! Slice P1 fills this file. Ported from `scripts/symbolic/packed_codegen.py`
//! (`rank`, `orbit_ranks`).

use super::program::Program;
use crate::error::Error;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "packed search";

/// The canonical representative of `state`'s symmetry orbit.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice P1 lands.
pub fn canonical(program: &Program, state: u64) -> Result<u64, Error> {
    let _ = (program, state);
    Err(Error::not_ported(AREA))
}
