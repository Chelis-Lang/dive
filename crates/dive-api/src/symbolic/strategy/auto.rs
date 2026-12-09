//! Selection: `--strategy auto`.
//!
//! Selects a finite representation and runs its strategy, or answers
//! [`Outcome::UseCore`] with the reason. It never runs Core itself.
//!
//! Slice A1 fills this file. Ported from `scripts/symbolic/auto.py`.

use dive_symbolic::{Error, Row};

use super::super::request::{CheckRequest, Outcome};

/// The area the refusal names until this strategy is ported.
const AREA: &str = "auto selection";

/// Runs the strategy, delivering its rows.
pub(in crate::symbolic) fn run(
    request: &CheckRequest,
    rows: &mut dyn FnMut(&Row),
) -> Result<Outcome, Error> {
    let _ = (request, rows);
    Err(Error::not_ported(AREA))
}
