//! Exact search on a dense bitset.
//!
//! Slice P2 fills this file. Ported from the search of
//! `scripts/symbolic/packed_worker.rs.in`.

use super::program::Program;
use crate::error::Error;
use crate::limits::Limits;
use crate::report::Row;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "packed search";

/// Searches the program with up to `workers` threads: the counts, or the
/// depths of the first invariant violation and deadlock.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice P2 lands.
pub fn search(program: &Program, workers: u8, limits: &Limits) -> Result<Row, Error> {
    let _ = (program, workers, limits);
    Err(Error::not_ported(AREA))
}
