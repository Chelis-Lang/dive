//! The symbolic engine: `--strategy symbolic`.
//!
//! Exports each revision, steps one engine session over them, replays
//! every counterexample with [`Replay::Tlc`](super::super::Replay), and
//! publishes the trace and predicate files. `--prove-inductive`,
//! `--verify-predicate`, `--refine-domains` and `--recheck` are options of
//! the same session.
//!
//! Slice K7 fills this file. Ported from `scripts/symbolic/engine.py` (`main`,
//! `run`).

use dive_symbolic::{Error, Row};

use super::super::request::{CheckRequest, Outcome};

/// The area the refusal names until this strategy is ported.
const AREA: &str = "symbolic strategy";

/// Runs the strategy, delivering its rows.
pub(in crate::symbolic) fn run(
    request: &CheckRequest,
    rows: &mut dyn FnMut(&Row),
) -> Result<Outcome, Error> {
    let _ = (request, rows);
    Err(Error::not_ported(AREA))
}
