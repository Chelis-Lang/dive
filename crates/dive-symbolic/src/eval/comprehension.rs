//! `LET`, set filters and set maps.
//!
//! Slice E3 fills this file. Ported from `scripts/symbolic/engine.py`
//! (`let_scope` and the `Let`, `SetFilter` and `SetMap` arms of `eval`).

use dive_ir::{Bound, DefId, ExprId};

use crate::error::Error;
use crate::model::{Assigned, Cx, Env};
use crate::value::Value;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "LET and set comprehensions";

/// The environment extended by the values of `LET` definitions. The
/// witness walk uses it too.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice E3 lands.
pub fn let_scope(
    cx: &mut Cx<'_>,
    defs: &[DefId],
    env: &Env,
    assigned: &Assigned,
) -> Result<Env, Error> {
    let _ = (cx, defs, env, assigned);
    Err(Error::not_ported(AREA))
}

/// `LET defs IN body` (`Let`).
///
/// # Errors
///
/// [`Error::NotPorted`] until slice E3 lands.
pub fn let_in(
    cx: &mut Cx<'_>,
    defs: &[DefId],
    body: ExprId,
    env: &Env,
    assigned: &Assigned,
) -> Result<Value, Error> {
    let _ = (cx, defs, body, env, assigned);
    Err(Error::not_ported(AREA))
}

/// `{x \in S : p}` (`SetFilter`).
///
/// # Errors
///
/// [`Error::NotPorted`] until slice E3 lands.
pub fn set_filter(
    cx: &mut Cx<'_>,
    bound: &Bound,
    pred: ExprId,
    env: &Env,
    assigned: &Assigned,
) -> Result<Value, Error> {
    let _ = (cx, bound, pred, env, assigned);
    Err(Error::not_ported(AREA))
}

/// `{e : x \in S}` (`SetMap`).
///
/// # Errors
///
/// [`Error::NotPorted`] until slice E3 lands.
pub fn set_map(
    cx: &mut Cx<'_>,
    element: ExprId,
    bounds: &[Bound],
    env: &Env,
    assigned: &Assigned,
) -> Result<Value, Error> {
    let _ = (cx, element, bounds, env, assigned);
    Err(Error::not_ported(AREA))
}
