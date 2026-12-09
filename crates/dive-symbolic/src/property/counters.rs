//! Projected integer counters.
//!
//! A variable the layout does not bound and no guard reads is projected
//! away: its assignments are kept as recipes and replayed onto a
//! counterexample.
//!
//! Slice R1 fills this file. Ported from `scripts/symbolic/property_proof.py`
//! (`IntegerUpdate`, the counter rules of `complete_layout`, `encode`,
//! `branches` and `witness`).

use crate::error::Error;
use crate::model::{Cx, Point};
use crate::witness::Trace;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "property proof";

/// Writes the counters' concrete values into `trace`, whose states were
/// decoded from `points`.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice R1 lands.
pub fn replay(cx: &mut Cx<'_>, points: &[Point], trace: &mut Trace) -> Result<(), Error> {
    let _ = (cx, points, trace);
    Err(Error::not_ported(AREA))
}
