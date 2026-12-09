//! The whole-values model and its search.
//!
//! Slice W1 (W2 for `recheck`) fills this file. Ported from
//! `scripts/symbolic/finite_values.py` (`FiniteValueModel.__init__`, `check`,
//! `check_values`, `decode`, `recheck_invariants`).

use dive_ir::ExprId;

use crate::error::Error;
use crate::input::SymbolicInput;
use crate::limits::Limits;
use crate::probe::Probe;
use crate::report::Row;
use crate::witness::Trace;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "whole-values model";

/// A model over whole values. It has a manager of its own.
pub struct Model {
    _private: (),
}

/// Binds `input` over the layout `layout`.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice W1 lands.
pub fn bind(
    input: &SymbolicInput,
    layout: ExprId,
    limits: &Limits,
    probe: &mut dyn Probe,
) -> Result<Model, Error> {
    let _ = (input, layout, limits, probe);
    Err(Error::not_ported(AREA))
}

/// Checks the model from scratch. With `retain`, the closure is kept for
/// a later revision or a predicate file.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice W1 lands.
pub fn step(
    model: &mut Model,
    retain: bool,
    probe: &mut dyn Probe,
) -> Result<(Row, Option<Trace>), Error> {
    let _ = (model, retain, probe);
    Err(Error::not_ported(AREA))
}

/// Discharges the invariants of an edited revision over the previous
/// closure. `None` when the revision changed more than its invariants or
/// one of them fails; a fresh search then answers.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice W1 lands.
pub fn recheck(
    previous: &mut Model,
    input: &SymbolicInput,
    layout: ExprId,
) -> Result<Option<Row>, Error> {
    let _ = (previous, input, layout);
    Err(Error::not_ported(AREA))
}
