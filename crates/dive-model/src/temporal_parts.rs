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

    /// Whether `reported` is an initial state and
    /// [`Self::temporal_state_parts_total`] holds on every initial state.
    ///
    /// TLC evaluates the tableau's state predicates on all initial states
    /// before it evaluates Next on any of them. The initial predicate is
    /// enumerated again here, so `false` is also the answer when it has
    /// effects, leaves a variable unassigned or fails.
    ///
    /// # Errors
    /// As [`Self::temporal_state_parts_total`].
    pub fn temporal_state_parts_total_on_initial_states(
        &self,
        reported: &Arc<[Option<Value>]>,
    ) -> Result<bool, EvalError> {
        for action in &self.init_actions {
            if self
                .ir
                .node(action.expr())
                .effects
                .intersects(dive_ir::Effects::IMPURE)
                || self.evaluator.action_shares_side_effects(action)
                || action.scope().has_substitutions()
            {
                return Ok(false);
            }
        }
        let mut total = true;
        let mut found = false;
        let mut failure = None;
        let outcome = self
            .evaluator
            .init_states(&self.init_actions, &mut |candidate| {
                if !candidate.complete() {
                    total = false;
                    return dive_eval::next::Flow::Stop;
                }
                let state: Arc<[Option<Value>]> = candidate.state.into();
                found |= state == *reported;
                match self.temporal_state_parts_total(&state) {
                    Ok(true) => dive_eval::next::Flow::Continue,
                    Ok(false) => {
                        total = false;
                        dive_eval::next::Flow::Stop
                    }
                    Err(error) => {
                        failure = Some(error);
                        dive_eval::next::Flow::Stop
                    }
                }
            });
        if let Some(error) = failure {
            return Err(error);
        }
        match outcome {
            Ok(_) => Ok(total && found),
            Err(failure)
                if matches!(
                    failure.error.class(),
                    ErrorClass::Eval | ErrorClass::Unsupported
                ) =>
            {
                Ok(false)
            }
            Err(failure) => Err(failure.error),
        }
    }
}

/// Whether every state-level part of the temporal formula `expression`
/// evaluates to a Boolean on `state`; TLC stops on any other value too.
/// Action-level parts are evaluated by TLC only after Next and are skipped.
/// An unrecognised temporal shape is not total.
///
/// `outer` holds while only definitions and Boolean connectives enclose
/// `expression`. There TLC splits `[]<>p` and `<>[]p` with a non-temporal `p`
/// off the tableau and evaluates `p` only when it checks a component, after
/// Next, so such a `p` is skipped as well. The same holds for `WF` and `SF`,
/// subscript included, alone or under a quantifier bounded by constant sets.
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
                Ok(Value::Bool(_)) => Ok(true),
                Ok(_) => Ok(false),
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
    if outer && fairness(model, expression) {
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

/// `WF`/`SF`, or one under quantifiers whose bounds are constant sets.
fn fairness(model: &Model, expression: dive_ir::ExprId) -> bool {
    match model.ir.expr(expression) {
        dive_ir::Expr::Wf { .. } | dive_ir::Expr::Sf { .. } => true,
        dive_ir::Expr::Quant {
            kind: dive_ir::QuantKind::Forall | dive_ir::QuantKind::Exists,
            bounds,
            body,
        } => {
            bounds.iter().all(|bound| {
                bound
                    .domain
                    .is_some_and(|domain| model.ir.node(domain).level == dive_ir::Level::Constant)
            }) && fairness(model, *body)
        }
        _ => false,
    }
}
