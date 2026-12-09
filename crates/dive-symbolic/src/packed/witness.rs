//! Witnesses of a packed search.
//!
//! Slice P2 fills this file. Ported from the witness pass of
//! `scripts/symbolic/packed_worker.rs.in`.

use super::program::Program;
use crate::error::Error;
use crate::limits::Limits;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "packed search";

/// A path of `depth` packed states that ends in a violation of the
/// invariant at index `property`.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice P2 lands.
pub fn witness(
    program: &Program,
    depth: usize,
    property: usize,
    limits: &Limits,
) -> Result<Vec<u64>, Error> {
    let _ = (program, depth, property, limits);
    Err(Error::not_ported(AREA))
}
