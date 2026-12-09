//! Totality of a temporal formula's state-level parts on one state.

use std::sync::Arc;

use dive_eval::{ErrorClass, EvalError};
use dive_value::Value;

use crate::Model;

impl Model {
    /// Whether every state-level part of every temporal property evaluates on
    /// `state`.
    ///
    /// TLC evaluates the state predicates of a property's tableau on a state
    /// before it evaluates Next there, so an error in one of them is reported
    /// ahead of a Next error on the same state. `false` means that order is
    /// not excluded: a part failed, or the formula has a shape, substitution
    /// or effect this walk does not follow.
    ///
    /// # Errors
    /// An evaluation failure other than an ordinary or unsupported evaluation
    /// error, such as an interruption.
    pub fn temporal_state_parts_total(
        &self,
        state: &Arc<[Option<Value>]>,
    ) -> Result<bool, EvalError> {
        for property in self.temporals.iter().chain(&self.implied_temporals) {
            let pred = &property.pred;
            if pred.scope.has_substitutions()
                || self.evaluator.scope_has_effects(&pred.scope)
                || !state_parts_total(self, &pred.scope, pred.expr, state, true, 64)?
            {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

/// Whether every state-level part of the temporal formula `expression`
/// evaluates on `state`. Action-level parts are evaluated by TLC only after
/// Next and are skipped. An unrecognised temporal shape is not total.
///
/// `outer` holds while only definitions and Boolean connectives enclose
/// `expression`. There TLC splits `[]<>p` and `<>[]p` with a non-temporal `p`
/// off the tableau and evaluates `p` only when it checks a component, after
/// Next, so such a `p` is skipped as well.
fn state_parts_total(
    model: &Model,
    scope: &dive_eval::Scope,
    expression: dive_ir::ExprId,
    state: &Arc<[Option<Value>]>,
    outer: bool,
    fuel: u32,
) -> Result<bool, EvalError> {
    let Some(fuel) = fuel.checked_sub(1) else {
        return Ok(false);
    };
    let node = model.ir.node(expression);
    match node.level {
        dive_ir::Level::Constant | dive_ir::Level::State => {
            let st = dive_eval::St::state(state.clone());
            return match model.evaluator.eval_scoped(scope, expression, &st) {
                Ok(_) => Ok(true),
                Err(error)
                    if matches!(error.class(), ErrorClass::Eval | ErrorClass::Unsupported) =>
                {
                    Ok(false)
                }
                Err(error) => Err(error),
            };
        }
        dive_ir::Level::Action => return Ok(true),
        dive_ir::Level::Temporal => {}
    }
    let expr = model.ir.expr(expression);
    if outer
        && let dive_ir::Expr::Always(inner) | dive_ir::Expr::Eventually(inner) = expr
        && let (dive_ir::Expr::Always(_), dive_ir::Expr::Eventually(body))
        | (dive_ir::Expr::Eventually(_), dive_ir::Expr::Always(body)) =
            (expr, model.ir.expr(*inner))
        && model.ir.node(*body).level != dive_ir::Level::Temporal
    {
        return Ok(true);
    }
    let outer = outer
        && !matches!(
            expr,
            dive_ir::Expr::Always(_)
                | dive_ir::Expr::Eventually(_)
                | dive_ir::Expr::LeadsTo(..)
                | dive_ir::Expr::Wf { .. }
                | dive_ir::Expr::Sf { .. }
        );
    let definition = match expr {
        dive_ir::Expr::Def(definition) => Some(*definition),
        dive_ir::Expr::Apply {
            callee: dive_ir::OpRef::Def(definition),
            args,
        } if args.is_empty() => Some(*definition),
        dive_ir::Expr::Junction { .. }
        | dive_ir::Expr::Not(_)
        | dive_ir::Expr::Implies(..)
        | dive_ir::Expr::Equiv(..)
        | dive_ir::Expr::Always(_)
        | dive_ir::Expr::Eventually(_)
        | dive_ir::Expr::LeadsTo(..)
        | dive_ir::Expr::Wf { .. }
        | dive_ir::Expr::Sf { .. } => None,
        _ => return Ok(false),
    };
    if let Some(definition) = definition {
        if model.evaluator.redirected(definition) != definition
            || model.evaluator.is_value_override(definition)
        {
            return Ok(false);
        }
        let definition = model.ir.def(definition);
        if !definition.params.is_empty() || definition.recursive || definition.std.is_some() {
            return Ok(false);
        }
        return state_parts_total(model, scope, definition.body, state, outer, fuel);
    }
    for child in expr.children() {
        if !state_parts_total(model, scope, child, state, outer, fuel)? {
            return Ok(false);
        }
    }
    Ok(true)
}
