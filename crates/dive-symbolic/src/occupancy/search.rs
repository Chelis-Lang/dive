//! Exact search over population vectors.
//!
//! Slice O1 fills this file. Ported from `scripts/symbolic/occupancy.py`
//! (`shift`, `witness`, `search`).

use super::source::Source;
use crate::error::Error;
use crate::limits::Limits;
use crate::report::Row;
use crate::witness::Trace;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "occupancy";

/// Searches at most `max_orbits` population vectors.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice O1 lands.
pub fn search(
    source: &Source,
    max_orbits: u64,
    limits: &Limits,
) -> Result<(Row, Option<Trace>), Error> {
    let _ = (source, max_orbits, limits);
    Err(Error::not_ported(AREA))
}
