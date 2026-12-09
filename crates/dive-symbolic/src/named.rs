//! Named induction.
//!
//! Checks a named candidate for induction action by action, reporting how
//! many alternatives and occurrences each action has. The dialect wraps
//! the property dialect and keeps out-of-layout guards until the
//! inductive domain is known.
//!
//! Slice N1 fills this file. Ported from
//! `scripts/symbolic/check_named_induction.py` (`InductionModel`,
//! `action_roots`, `verify`).

use crate::bdd::Manager;
use crate::error::Error;
use crate::input::SymbolicInput;
use crate::limits::Limits;
use crate::probe::Probe;
use crate::report::Row;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "named induction";

/// The names of one named-induction question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Question<'a> {
    /// The source operator that declares the layout.
    pub layout: &'a str,
    /// The candidate inductive invariant.
    pub candidate: &'a str,
    /// The property to prove.
    pub property: &'a str,
}

/// The `source-named-induction-v1` certificate of `question`.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice N1 lands.
pub fn verify(
    manager: &mut Manager,
    input: &SymbolicInput,
    question: &Question<'_>,
    limits: &Limits,
    probe: &mut dyn Probe,
) -> Result<Row, Error> {
    let _ = (manager, input, question, limits, probe);
    Err(Error::not_ported(AREA))
}
