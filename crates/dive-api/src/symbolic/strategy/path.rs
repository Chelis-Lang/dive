//! Bounded paths and k-induction: `--strategy symbolic-path`.
//!
//! Solves the path bounds over one relation and reads and writes the
//! path receipt.
//!
//! Slice T1 fills this file. Ported from `scripts/symbolic/bounded_path.py`
//! (`check`, `main`).

use dive_symbolic::{Error, Row};

use super::super::request::{CheckRequest, Outcome};

/// The area the refusal names until this strategy is ported.
const AREA: &str = "symbolic path";

/// Runs the strategy, delivering its rows.
pub(in crate::symbolic) fn run(
    request: &CheckRequest,
    rows: &mut dyn FnMut(&Row),
) -> Result<Outcome, Error> {
    let _ = (request, rows);
    Err(Error::not_ported(AREA))
}
