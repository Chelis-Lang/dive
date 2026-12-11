//! Reading the finite layout from the type invariant.
//!
//! The layout invariant is a conjunction, through definitions without
//! arguments, of `x \in S` and `x \subseteq S` with `x` an unprimed state
//! variable. Each conjunct bounds one variable; every variable needs exactly
//! one bound.
//!
//! Ported from `scripts/symbolic/engine.py` (`layout_expression`,
//! `layout_types`, `infer_types`, `complete_layout`), with its refusals in
//! its order.

use std::collections::BTreeSet;

use dive_ir::{BuiltinOp, Expr, ExprId, JunctionKind};

use crate::dialect;
use crate::error::{Error, require};
use crate::eval;
use crate::eval::core::call;
use crate::model::{Assigned, Cx, Env, Types};
use crate::value::{Members, Value};

/// The body of the configured invariant named `name`. Base body of the
/// [`layout_expression`](crate::dialect::Dialect::layout_expression) hook.
///
/// # Errors
///
/// A refusal unless exactly one configured invariant has that name.
pub fn layout_expression(cx: &mut Cx<'_>, name: &str) -> Result<ExprId, Error> {
    let mut decls = cx
        .model
        .doc
        .invariants
        .iter()
        .filter(|invariant| invariant.name == name);
    match (decls.next(), decls.next()) {
        (Some(invariant), None) => Ok(invariant.expr),
        _ => Err(Error::refusal(format!(
            "expected a configured finite layout invariant named {name}"
        ))),
    }
}

/// The finite bound of every state variable. Base body of the
/// [`layout_types`](crate::dialect::Dialect::layout_types) hook.
///
/// # Errors
///
/// The refusals of [`layout_expression`] and [`infer_types`]. Without a
/// name the Python engine fails building the refusal text of
/// `layout_expression`; that text is given.
pub fn layout_types(cx: &mut Cx<'_>, name: Option<&str>) -> Result<Types, Error> {
    let Some(name) = name else {
        return Err(Error::refusal(
            "can only concatenate str (not \"NoneType\") to str",
        ));
    };
    let role = dialect::layout_expression(cx, name)?;
    infer_types(cx, role)
}

/// The bounds a conjunction of `x \in S` and `x \subseteq S` declares, in
/// declaration order, completed by the
/// [`complete_layout`](crate::dialect::Dialect::complete_layout) hook.
///
/// # Errors
///
/// A refusal of any other conjunct, of a bound on something other than an
/// unprimed state variable, of a second bound on one variable, the bounds'
/// evaluation refusals, and the hook's refusal.
pub fn infer_types(cx: &mut Cx<'_>, role: ExprId) -> Result<Types, Error> {
    let mut found = Types::new();
    visit(cx, role, &mut found)?;
    dialect::complete_layout(cx, &mut found)?;
    Ok(found)
}

/// Adds the bounds `expr` declares to `found`.
fn visit(cx: &mut Cx<'_>, expr: ExprId, found: &mut Types) -> Result<(), Error> {
    cx.nested(|cx| {
        let ir = cx.ir;
        match &eval::node(ir, expr)?.expr {
            Expr::Def(def) => {
                // A definition without arguments binds nothing, so the
                // engine's "parameterized layout" check always passes.
                let (body, _) = call(cx, *def, &[], &Env::default(), &Assigned::new())?;
                visit(cx, body, found)
            }
            Expr::Junction {
                kind: JunctionKind::And,
                items,
                ..
            } => {
                for &item in items {
                    visit(cx, item, found)?;
                }
                Ok(())
            }
            Expr::Builtin {
                op: op @ (BuiltinOp::In | BuiltinOp::Subseteq),
                args,
            } => {
                // Python's unpacking error, for an operand count the
                // exporter never writes.
                let &[lhs, rhs] = &**args else {
                    return Err(Error::refusal(if args.len() < 2 {
                        format!(
                            "not enough values to unpack (expected 2, got {})",
                            args.len()
                        )
                    } else {
                        "too many values to unpack (expected 2)".to_owned()
                    }));
                };
                let var = match &eval::node(ir, lhs)?.expr {
                    Expr::Var { var, primed: false } => *var,
                    _ => return Err(Error::refusal("expected a state variable in layout")),
                };
                let name = cx.model.names.get(var.index()).cloned().ok_or_else(|| {
                    Error::Bug(format!("state variable {} is outside the document", var.0))
                })?;
                require(
                    !found.contains_key(&var),
                    &format!("duplicate type declaration {name}"),
                )?;
                let bound = eval::eval(cx, rhs, &Env::default(), &Assigned::new())?;
                let bound = without_absent(cx, bound);
                let bound = if *op == BuiltinOp::Subseteq {
                    Value::powerset(bound)
                } else {
                    bound
                };
                found.insert(var, bound);
                Ok(())
            }
            _ => Err(Error::refusal("expected a finite type declaration")),
        }
    })
}

/// A constant set without the candidates that never belong, such as the
/// members a filter rejects. Any other value is returned as it is.
fn without_absent(cx: &Cx<'_>, bound: Value) -> Value {
    let Value::Members(members) = &bound else {
        return bound;
    };
    let constant = members
        .items
        .values()
        .all(|when| cx.manager.is_true(when) || cx.manager.is_false(when));
    if !constant || members.items.values().all(|when| cx.manager.is_true(when)) {
        return bound;
    }
    let present = members
        .items
        .iter()
        .filter(|(_, when)| cx.manager.is_true(when))
        .map(|(key, when)| (key.clone(), when.clone()));
    Members::new(present, members.enumeration).into()
}

/// Requires one bound for every state variable. Base body of the
/// [`complete_layout`](crate::dialect::Dialect::complete_layout) hook.
///
/// # Errors
///
/// A refusal unless the bound variables are exactly the state variables.
pub fn complete_layout(cx: &mut Cx<'_>, found: &mut Types) -> Result<(), Error> {
    let bound: BTreeSet<usize> = found.keys().map(|var| var.index()).collect();
    let width = cx.model.names.len();
    require(
        bound.len() == width && bound.iter().all(|&var| var < width),
        "need one finite bound for every state variable",
    )
}
