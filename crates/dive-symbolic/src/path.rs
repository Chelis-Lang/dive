//! Symbolic paths.
//!
//! Exact-depth layers of one relation answer several path bounds, and a
//! k-induction step can close the question for every depth. The `path`
//! dialect records action escapes on their exact source guards.
//!
//! Slice T1 fills this file. Ported from `scripts/symbolic/bounded_path.py`
//! (`PathModel`, `image`, `induction_step`, `solve`, and the pure part of
//! `check`).

use crate::bdd::Manager;
use crate::error::Error;
use crate::input::SymbolicInput;
use crate::limits::Limits;
use crate::probe::Probe;
use crate::report::Row;
use crate::witness::Trace;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "symbolic path";

/// One symbolic-path query.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Query<'a> {
    /// The configured invariant that declares the layout.
    pub type_invariant: &'a str,
    /// The path bounds to answer.
    pub bounds: &'a [u32],
    /// The length of the k-induction step, when one is asked for.
    pub k_induction: Option<u32>,
}

/// Answers `query`: the row, and a counterexample candidate when a bound
/// is violated.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice T1 lands.
pub fn solve(
    manager: &mut Manager,
    input: &SymbolicInput,
    query: &Query<'_>,
    limits: &Limits,
    probe: &mut dyn Probe,
) -> Result<(Row, Option<Trace>), Error> {
    let _ = (manager, input, query, limits, probe);
    Err(Error::not_ported(AREA))
}
