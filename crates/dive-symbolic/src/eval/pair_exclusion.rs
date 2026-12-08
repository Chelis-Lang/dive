//! The pair-exclusion shortcut.
//!
//! `\A a, b \in S : ~(f[a] = "x" /\ g[b] = "y")` over a constant domain says
//! that no pair of independent matches exists. The Python engine answers it
//! with two scans of the domain instead of forming every pair.
//!
//! The shortcut changes cost only. When it does not apply, or is not ported,
//! the quantifier is evaluated the general way and denotes the same function,
//! or is refused for its size. So unlike every other stub this one answers
//! "does not apply" instead of refusing; it could not refuse without taking
//! every quantifier with it.
//!
//! Slice E3 fills this file. Ported from `scripts/symbolic/engine.py`
//! (`indexed_literal_test`, `pair_exclusion`).

use dive_ir::{Bound, ExprId, QuantKind};

use crate::error::Error;
use crate::model::{Assigned, Cx, Env};
use crate::value::Value;

/// The value of the quantifier when it has the pair-exclusion shape, `None`
/// otherwise.
///
/// # Errors
///
/// A refusal from evaluating the domain or the two tests.
pub fn pair_exclusion(
    cx: &mut Cx<'_>,
    kind: QuantKind,
    bounds: &[Bound],
    body: ExprId,
    env: &Env,
    assigned: &Assigned,
) -> Result<Option<Value>, Error> {
    let _ = (cx, kind, bounds, body, env, assigned);
    Ok(None)
}
