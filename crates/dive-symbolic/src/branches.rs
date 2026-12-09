//! Witness enumeration.
//!
//! The walk over `Init` or `Next` that yields one witness per way the
//! formula can be satisfied: its guard and the variables it assigns. It
//! follows TLC's enumeration, so the generated count is TLC's.
//!
//! Slice K4 fills this file. Ported from `scripts/symbolic/engine.py`
//! (`branches`, `initial_choices`, `action_alternatives`).

use dive_ir::ExprId;

use crate::bdd::Bdd;
use crate::dialect::{EmitBranch, EmitChoice};
use crate::error::Error;
use crate::model::{Assigned, Cx, Env};
use crate::value::Value;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "witness enumeration";

/// The arguments of one `branches` call.
#[derive(Clone, Debug)]
pub struct Call<'a> {
    /// The formula.
    pub expr: ExprId,
    /// The bindings it is read under.
    pub env: &'a Env,
    /// Whether this is `Init`.
    pub init: bool,
    /// The condition accumulated so far.
    pub guard: Bdd,
    /// The variables assigned so far.
    pub assigned: &'a Assigned,
    /// Whether the formula is a conjunct of an action-level conjunction.
    pub action_conjunct: bool,
}

/// The witnesses of `call`. Base body of the
/// [`branches`](crate::dialect::Dialect::branches) hook.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K4 lands.
pub fn base(cx: &mut Cx<'_>, call: &Call<'_>, emit: &mut EmitBranch<'_>) -> Result<(), Error> {
    let _ = (cx, call, emit);
    Err(Error::not_ported(AREA))
}

/// The values `x \in domain` offers in `Init`. Base body of the
/// [`initial_choices`](crate::dialect::Dialect::initial_choices) hook.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K4 lands.
pub fn initial_choices(
    cx: &mut Cx<'_>,
    domain: &Value,
    emit: &mut EmitChoice<'_>,
) -> Result<(), Error> {
    let _ = (cx, domain, emit);
    Err(Error::not_ported(AREA))
}

/// The witnesses of a disjunct, each of which must assign a variable.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K4 lands.
pub fn action_alternatives(
    cx: &mut Cx<'_>,
    call: &Call<'_>,
    emit: &mut EmitBranch<'_>,
) -> Result<(), Error> {
    let _ = (cx, call, emit);
    Err(Error::not_ported(AREA))
}
