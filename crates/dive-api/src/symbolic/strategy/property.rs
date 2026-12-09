//! Property proofs: `--property-proof NAME`.
//!
//! Runs the engine session in its property-proof mode, replays a
//! counterexample with [`Replay::Default`](super::super::Replay), and
//! reads and repairs the portable predicate.
//!
//! Slice R2 fills this file. Ported from `scripts/symbolic/property_proof.py`
//! (`main`).

use dive_symbolic::{Error, Row};

use super::super::request::{CheckRequest, Outcome};

/// The area the refusal names until this strategy is ported.
const AREA: &str = "property proof";

/// Runs the strategy, delivering its rows.
pub(in crate::symbolic) fn run(
    request: &CheckRequest,
    rows: &mut dyn FnMut(&Row),
) -> Result<Outcome, Error> {
    let _ = (request, rows);
    Err(Error::not_ported(AREA))
}
