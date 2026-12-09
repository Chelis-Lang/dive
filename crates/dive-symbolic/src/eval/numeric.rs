//! Arithmetic, comparison, intervals and `Cardinality`.
//!
//! Every application of a standard-module operator comes here. An
//! operator outside this list is refused as `IR standard operator <name>`.
//!
//! Slice E1 fills this file. Ported from `scripts/symbolic/engine.py`
//! (`numeric`, `cardinality_bound`, and the standard-operator arm of `eval`).

use dive_ir::{Arg, StdOp};

use crate::bdd::Bdd;
use crate::error::Error;
use crate::model::{Assigned, Cx, Env};
use crate::value::Value;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "arithmetic";

/// An application of a standard operator, with the `Cardinality(S) <= n`
/// shortcut.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice E1 lands.
pub fn apply_std(
    cx: &mut Cx<'_>,
    op: StdOp,
    args: &[Arg],
    env: &Env,
    assigned: &Assigned,
) -> Result<Value, Error> {
    let _ = (cx, op, args, env, assigned);
    Err(Error::not_ported(AREA))
}

/// `op` on evaluated operands.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice E1 lands.
pub fn numeric(cx: &mut Cx<'_>, op: StdOp, args: &[Value]) -> Result<Value, Error> {
    let _ = (cx, op, args);
    Err(Error::not_ported(AREA))
}

/// Whether at most `bound` members of `members` are present.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice E1 lands.
pub fn cardinality_bound(cx: &mut Cx<'_>, members: &Value, bound: i64) -> Result<Bdd, Error> {
    let _ = (cx, members, bound);
    Err(Error::not_ported(AREA))
}
