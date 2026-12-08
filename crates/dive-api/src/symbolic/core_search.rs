//! Core-assisted findings.
//!
//! The compiled strategy finds that a deadlock or a second invariant is
//! violated but not its word, and finite induction needs a reachable
//! failure. Both ask Core for an exact search: exact store, one worker,
//! seed 0.
//!
//! Slice K7 fills this file. Ported from `scripts/symbolic/compiled.py`
//! (`core_witness`) and `finite_certificate.py` (`reachable_failure`).

#![allow(
    dead_code,
    reason = "the strategies call this once slice K7 lands (ADR 0168)"
)]

use dive_symbolic::{Error, Json};

use super::request::{Replay, Revision};

/// The area the refusal names until this file is ported.
const AREA: &str = "Core-assisted findings";

/// The counterexample Core reports for `revision` in the profile of
/// `replay`, or `None` when the model is safe.
pub(super) fn counterexample(revision: &Revision, replay: Replay) -> Result<Option<Json>, Error> {
    let _ = (revision, replay);
    Err(Error::not_ported(AREA))
}
