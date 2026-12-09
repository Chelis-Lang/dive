//! Reading the finite layout from the type invariant.
//!
//! Slice K3 fills this file. Ported from `scripts/symbolic/engine.py`
//! (`layout_expression`, `layout_types`, `infer_types`, `complete_layout`).

use dive_ir::ExprId;

use crate::error::Error;
use crate::model::{Cx, Types};

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "layout inference";

/// The body of the configured invariant named `name`. Base body of the
/// [`layout_expression`](crate::dialect::Dialect::layout_expression) hook.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K3 lands.
pub fn layout_expression(cx: &mut Cx<'_>, name: &str) -> Result<ExprId, Error> {
    let _ = (cx, name);
    Err(Error::not_ported(AREA))
}

/// The finite bound of every state variable. Base body of the
/// [`layout_types`](crate::dialect::Dialect::layout_types) hook.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K3 lands.
pub fn layout_types(cx: &mut Cx<'_>, name: Option<&str>) -> Result<Types, Error> {
    let _ = (cx, name);
    Err(Error::not_ported(AREA))
}

/// The bounds a conjunction of `x \in S` and `x \subseteq S` declares.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K3 lands.
pub fn infer_types(cx: &mut Cx<'_>, role: ExprId) -> Result<Types, Error> {
    let _ = (cx, role);
    Err(Error::not_ported(AREA))
}

/// Requires one bound for every state variable. Base body of the
/// [`complete_layout`](crate::dialect::Dialect::complete_layout) hook.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K3 lands.
pub fn complete_layout(cx: &mut Cx<'_>, found: &mut Types) -> Result<(), Error> {
    let _ = (cx, found);
    Err(Error::not_ported(AREA))
}
