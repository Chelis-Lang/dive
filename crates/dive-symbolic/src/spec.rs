//! The `SPECIFICATION` shape check.
//!
//! A configuration that names a specification is admitted only when the
//! formula is `Init /\ [][Next]_v` with `v` covering every state variable:
//! the implicit stutter then preserves every state invariant.
//!
//! Ported from `scripts/symbolic/engine.py` (`check_specification`), with
//! its refusals in its order.

use std::collections::BTreeSet;

use dive_ir::{DefScope, Expr, ExprId, JunctionKind};

use crate::error::{Error, require};
use crate::eval;
use crate::eval::core::call;
use crate::model::{Assigned, Cx, Env};

/// Refuses a specification of any other shape.
///
/// # Errors
///
/// A refusal unless `name` is a top-level definition of the root module, its
/// body is `Init /\ [][A]_v` with `A` the document's `Next`, and `v` is a
/// tuple of unprimed state variables, nested through definitions without
/// arguments, that names every state variable.
pub fn check_specification(cx: &mut Cx<'_>, name: &str) -> Result<(), Error> {
    let ir = cx.ir;
    // TLC resolves the name in the root module's context, which also holds
    // the definitions an unnamed `INSTANCE` imports under their own names.
    let Some(definition) = ir
        .root_def(name)
        .map(|id| ir.def(id))
        .filter(|def| matches!(def.scope, DefScope::TopLevel))
    else {
        return Err(Error::refusal("ambiguous specification definition"));
    };
    let always = match &eval::node(ir, definition.body)?.expr {
        Expr::Junction {
            kind: JunctionKind::And,
            items,
            ..
        } => match **items {
            [_, always] => Some(always),
            _ => None,
        },
        _ => None,
    };
    let Some(always) = always else {
        return Err(Error::refusal("expected Init and a stuttering Next action"));
    };
    let Expr::Always(step) = &eval::node(ir, always)?.expr else {
        return Err(Error::refusal("expected always-action specification"));
    };
    let sub = match &eval::node(ir, *step)?.expr {
        Expr::StepBox { action, sub } if *action == cx.model.doc.next => *sub,
        _ => return Err(Error::refusal("unsupported stuttering action")),
    };
    let mut found = BTreeSet::new();
    variables(cx, sub, &mut found)?;
    let width = cx.model.names.len();
    require(
        found.len() == width && found.iter().all(|&var| var < width),
        "stuttering subscript omits variables",
    )
}

/// Adds the state variables the subscript `expr` names to `found`.
fn variables(cx: &mut Cx<'_>, expr: ExprId, found: &mut BTreeSet<usize>) -> Result<(), Error> {
    cx.nested(|cx| {
        let ir = cx.ir;
        match &eval::node(ir, expr)?.expr {
            Expr::Tuple(items) => {
                for &item in items {
                    variables(cx, item, found)?;
                }
                Ok(())
            }
            Expr::Def(def) if !cx.model.overrides.contains_key(def) => {
                let (body, _) = call(cx, *def, &[], &Env::default(), &Assigned::new())?;
                variables(cx, body, found)
            }
            Expr::Var { var, primed: false } => {
                found.insert(var.index());
                Ok(())
            }
            _ => Err(Error::refusal("unsupported stuttering subscript")),
        }
    })
}
