//! Independent validation of a counterexample.
//!
//! No finding is reported before `dive-trace` has replayed it against the
//! source. The profile is an argument: each route passes its own
//! [`Replay`], so a route cannot inherit another's by accident.
//!
//! Slice K7 fills this file. Ported from `scripts/symbolic/engine.py`
//! (`validate_finding`) and the `validate-trace` calls of `compiled.py`, `occupancy.py`,
//! `property_proof.py` and `auto.py`.

use dive_symbolic::{Error, Json};

use super::request::{Replay, Revision};

/// The area the refusal names until this file is ported.
const AREA: &str = "trace validation";

/// Replays `trace`, a `dive-trace` document, against `revision` in the
/// profile of `replay`.
///
/// ```
/// use dive_api::symbolic::{self, Json, Replay, Revision};
///
/// let revision = Revision::new("Spec.tla", "Spec.cfg");
/// let refused = symbolic::validate_trace(&revision, &Json::Null, Replay::Tlc);
/// assert_eq!(refused, Err("not ported to the Rust engine: trace validation".to_owned()));
/// ```
///
/// # Errors
///
/// Why the trace is not a behaviour of the model that ends as it says, or
/// why it could not be replayed.
pub fn validate_trace(revision: &Revision, trace: &Json, replay: Replay) -> Result<(), String> {
    let _ = (revision, trace, replay);
    Err(Error::not_ported(AREA).to_string())
}
