//! The packed program.
//!
//! A bound model of at most 63 state bits lowered to guarded updates on a
//! machine word. The Python engine emits it as Rust source and compiles
//! it; the port interprets the same program in process.
//!
//! Slice P1 fills this file. Ported from `scripts/symbolic/packed_codegen.py`
//! and `packed_worker.rs.in`.

use crate::error::Error;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "packed search";

/// A lowered model.
pub struct Program {
    _private: (),
}

/// The number of state bits.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice P1 lands.
pub fn width(program: &Program) -> Result<u32, Error> {
    let _ = program;
    Err(Error::not_ported(AREA))
}
