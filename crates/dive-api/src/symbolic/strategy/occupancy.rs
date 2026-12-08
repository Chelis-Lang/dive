//! Exact search on population vectors: `--strategy occupancy`.
//!
//! Admits the model, searches its population vectors, and checks or
//! writes a support predicate.
//!
//! Slice O1 fills this file. Ported from `scripts/symbolic/occupancy.py`
//! (`main`).

use dive_symbolic::{Error, Row};

use super::super::request::{CheckRequest, Outcome};

/// The area the refusal names until this strategy is ported.
const AREA: &str = "occupancy";

/// Runs the strategy, delivering its rows.
pub(in crate::symbolic) fn run(
    request: &CheckRequest,
    rows: &mut dyn FnMut(&Row),
) -> Result<Outcome, Error> {
    let _ = (request, rows);
    Err(Error::not_ported(AREA))
}
