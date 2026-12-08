//! Exact packed search: `--strategy compiled`.
//!
//! Lowers the bound model, searches it, rebuilds the witness, and asks
//! Core for the word of a deadlock or of competing invariants.
//!
//! Slice P2 fills this file. Ported from `scripts/symbolic/compiled.py`.

use dive_symbolic::{Error, Row};

use super::super::request::{CheckRequest, Outcome};

/// The area the refusal names until this strategy is ported.
const AREA: &str = "packed search";

/// Runs the strategy, delivering its rows.
pub(in crate::symbolic) fn run(
    request: &CheckRequest,
    rows: &mut dyn FnMut(&Row),
) -> Result<Outcome, Error> {
    let _ = (request, rows);
    Err(Error::not_ported(AREA))
}
