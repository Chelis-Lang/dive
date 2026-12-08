//! Certification of a finite predicate: `--strategy finite-induction`.
//!
//! Asks [`finite`](super::super::finite) directly, seals and verifies the
//! certificate, and searches for a reachable failure with Core.
//!
//! Slice I1 fills this file. Ported from
//! `scripts/symbolic/finite_certificate.py`.

use dive_symbolic::{Error, Row};

use super::super::request::{CheckRequest, Outcome};

/// The area the refusal names until this strategy is ported.
const AREA: &str = "finite induction";

/// Runs the strategy, delivering its rows.
pub(in crate::symbolic) fn run(
    request: &CheckRequest,
    rows: &mut dyn FnMut(&Row),
) -> Result<Outcome, Error> {
    let _ = (request, rows);
    Err(Error::not_ported(AREA))
}
