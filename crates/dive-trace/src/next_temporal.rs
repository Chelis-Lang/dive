//! Independent primitive Next errors before a second temporal row completes.

use dive_eval::{ErrorClass, EvalError, ExceptionKind, HostControl};
use dive_model::Model;

use crate::ordered::{Driver, Event, Site};
use crate::{Check, Failure, NextStateEndpoint, State, Validation};

pub(crate) fn needed(model: &Model) -> bool {
    model
        .unsupported
        .iter()
        .any(|feature| feature.kind == dive_model::UnsupportedKind::TemporalProperty)
        || !model.temporals.is_empty()
        || !model.implied_temporals.is_empty()
}

#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "one fresh runtime owns both source reconstruction and terminal diagnostic execution"
)]
pub(crate) fn replay(
    model: &Model,
    claimed: &State,
    state_index: usize,
    ec: &str,
    endpoint: &NextStateEndpoint,
    host: &crate::validate::TraceHost,
    control: Option<&dyn HostControl>,
) -> Result<Validation, EvalError> {
    let refuse = |message: &str| Validation::Unsupported(message.into());
    if state_index != 1
        || endpoint.ordered_codes().is_none()
        || model.implied_temporals.is_empty()
        || !model.temporals.is_empty()
        || model.view.is_some()
        || model.symmetry.is_some()
        || model.alias.is_some()
        || !model.constraints.is_empty()
        || !model.action_constraints.is_empty()
        || !model.invariants.is_empty()
        || !model.implied_inits.is_empty()
        || !model.implied_actions.is_empty()
        || model
            .unsupported
            .iter()
            .any(|feature| feature.kind != dive_model::UnsupportedKind::TemporalProperty)
    {
        return Ok(refuse(
            "temporal Next error proof requires an ordinary two-source recurrence prefix",
        ));
    }
    for action in model.init_actions.iter().chain(&model.actions) {
        if let Some(control) = control {
            control.check().map_err(EvalError::interrupted)?;
        }
        if model
            .ir
            .node(action.expr())
            .effects
            .intersects(dive_ir::Effects::IMPURE)
            || model.evaluator.action_shares_side_effects(action)
            || action.scope().has_substitutions()
        {
            return Ok(refuse("temporal Next prefix has effects or dynamic scopes"));
        }
    }
    let initial = Driver {
        initial: true,
        model,
        source: claimed,
        level: 0,
        host,
        control,
    };
    let first = match initial.sole_source()? {
        Ok(source) => source,
        Err(event) => return Ok(event_result(event, 0)),
    };
    if !recurrences(model, &first, true) {
        return Ok(refuse(
            "temporal Next prefix requires total state recurrences true on its completed row",
        ));
    }
    let prior = Driver {
        initial: false,
        source: &first,
        level: 1,
        ..initial
    };
    let second = match prior.sole_source()? {
        Ok(source) => source,
        Err(event) => return Ok(event_result(event, 0)),
    };
    if second == first || &second != claimed {
        return Ok(invalid(
            "claimed terminal row is not the sole newly admitted successor",
        ));
    }
    if !recurrences(model, &second, false) {
        return Ok(refuse(
            "temporal Next terminal recurrence atom is not total",
        ));
    }
    // The sole completed source satisfies each recurrence. The next source
    // has no completed row or implicit stutter: its generator must fail before
    // any emission. No temporal accepting cycle or atom error precedes it.
    let terminal = Driver {
        initial: false,
        source: &second,
        level: 2,
        ..initial
    };
    let primary = match terminal.primary(true)? {
        Event::Error {
            site: Site::Next,
            error,
            ..
        } => error,
        event => return Ok(event_result(event, 1)),
    };
    if !primitive(&primary) {
        return Ok(refuse(
            "temporal Next primary constructor/lifetime is not proved",
        ));
    }
    if primary.ec().name() != ec || !endpoint.matches_error_source(&model.ir, &primary) {
        return Ok(invalid(
            "actual temporal Next cause/source differs from the claim",
        ));
    }
    let diagnostic = match terminal.diagnostic()? {
        Event::Error {
            site: Site::Next,
            error,
            ..
        } => error,
        event => return Ok(event_result(event, 1)),
    };
    if !primitive(&diagnostic)
        || diagnostic.origin() != primary.origin()
        || !endpoint.matches_error_source(&model.ir, &diagnostic)
    {
        return Ok(refuse(
            "temporal Next diagnostic constructor/source differs",
        ));
    }
    terminal.poll()?;
    Ok(if endpoint.ordered_codes() == Some((2179, 2179)) {
        Validation::Valid
    } else {
        invalid("temporal Next reported/deciding codes differ from actual execution")
    })
}

/// Admits a Next error on the only initial state of a temporal model to the
/// ordinary Next replay, or says why not (`Some`).
///
/// TLC reports an `EvalException` raised by Next on the first source itself:
/// the fairness row it still processes afterwards cannot replace that primary
/// (the `RowDifferentPrimary`, `DivRow` and `AssertNext` goldens of the
/// `fairness-primary` corpus). Only temporal work before Next could: the
/// tableau's state predicates on the initial state. Every state-level part of
/// every temporal formula must therefore evaluate on that state.
pub(crate) fn first_source(
    model: &Model,
    claimed: &State,
    host: &crate::validate::TraceHost,
    control: Option<&dyn HostControl>,
) -> Result<Option<Validation>, EvalError> {
    let refuse = |message: &str| Ok(Some(Validation::Unsupported(message.into())));
    if model.view.is_some()
        || model.symmetry.is_some()
        || model.alias.is_some()
        || !model.constraints.is_empty()
        || !model.action_constraints.is_empty()
        || !model.invariants.is_empty()
        || !model.implied_inits.is_empty()
        || !model.implied_actions.is_empty()
        || model
            .unsupported
            .iter()
            .any(|feature| feature.kind != dive_model::UnsupportedKind::TemporalProperty)
    {
        return refuse("temporal first-source Next error proof requires an ordinary model");
    }
    for action in model.init_actions.iter().chain(&model.actions) {
        if let Some(control) = control {
            control.check().map_err(EvalError::interrupted)?;
        }
        if model
            .ir
            .node(action.expr())
            .effects
            .intersects(dive_ir::Effects::IMPURE)
            || model.evaluator.action_shares_side_effects(action)
            || action.scope().has_substitutions()
        {
            return refuse("temporal Next prefix has effects or dynamic scopes");
        }
    }
    let initial = Driver {
        initial: true,
        model,
        source: claimed,
        level: 0,
        host,
        control,
    };
    let first = match initial.sole_source()? {
        Ok(source) => source,
        Err(event) => return Ok(Some(event_result(event, 0))),
    };
    if &first != claimed {
        return Ok(Some(Validation::Invalid(Failure {
            state: 0,
            check: Check::Ending,
            detail: "claimed source is not the sole initial state".into(),
        })));
    }
    for property in model.temporals.iter().chain(&model.implied_temporals) {
        let pred = &property.pred;
        if pred.scope.has_substitutions()
            || model.evaluator.scope_has_effects(&pred.scope)
            || !state_parts_total(model, &pred.scope, pred.expr, &first, 64)?
        {
            return refuse(
                "temporal first-source Next error: a state predicate of a temporal formula is not proved total on the initial state",
            );
        }
    }
    Ok(None)
}

/// Whether every state-level part of the temporal formula `expression`
/// evaluates on `state`. Action-level parts are evaluated by TLC only after
/// Next and are skipped. An unrecognised temporal shape is not total.
fn state_parts_total(
    model: &Model,
    scope: &dive_eval::Scope,
    expression: dive_ir::ExprId,
    state: &State,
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
        return state_parts_total(model, scope, definition.body, state, fuel);
    }
    for child in expr.children() {
        if !state_parts_total(model, scope, child, state, fuel)? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn primitive(error: &EvalError) -> bool {
    error.class() == ErrorClass::Eval
        && error.ec().code() == 2179
        && error.exception_kind() == Some(ExceptionKind::EvalException)
        && error.value_method().is_none()
        && error.origin().is_some()
}

fn recurrences(model: &Model, state: &State, must_hold: bool) -> bool {
    model.implied_temporals.iter().all(|property| {
        let pred = &property.pred;
        if pred.scope.has_substitutions() || model.evaluator.scope_has_effects(&pred.scope) {
            return false;
        }
        let mut expression = pred.expr;
        for _ in 0..16 {
            let definition = match model.ir.expr(expression) {
                dive_ir::Expr::Def(definition) => *definition,
                dive_ir::Expr::Apply {
                    callee: dive_ir::OpRef::Def(definition),
                    args,
                } if args.is_empty() => *definition,
                _ => break,
            };
            if model.evaluator.redirected(definition) != definition
                || model.evaluator.is_value_override(definition)
            {
                return false;
            }
            let definition = model.ir.def(definition);
            if !definition.params.is_empty() || definition.recursive || definition.std.is_some() {
                return false;
            }
            expression = definition.body;
        }
        let dive_ir::Expr::Always(eventually) = model.ir.expr(expression) else {
            return false;
        };
        let dive_ir::Expr::Eventually(atom) = model.ir.expr(*eventually) else {
            return false;
        };
        let dive_ir::Expr::Builtin {
            op: dive_ir::BuiltinOp::Eq,
            args,
        } = model.ir.expr(*atom)
        else {
            return false;
        };
        if args.len() != 2 {
            return false;
        }
        let (variable, literal) = match (model.ir.expr(args[0]), model.ir.expr(args[1])) {
            (dive_ir::Expr::Var { var, primed: false }, dive_ir::Expr::Num(literal))
            | (dive_ir::Expr::Num(literal), dive_ir::Expr::Var { var, primed: false }) => {
                (*var, literal)
            }
            _ => return false,
        };
        let Ok(literal) = literal.parse::<i32>() else {
            return false;
        };
        matches!(state.get(variable.index()), Some(Some(dive_value::Value::Int(value)))
            if !must_hold || *value == i64::from(literal))
    })
}

fn invalid(detail: &str) -> Validation {
    Validation::Invalid(Failure {
        state: 1,
        check: Check::Ending,
        detail: detail.into(),
    })
}

fn event_result(event: Event, state: usize) -> Validation {
    match event {
        Event::Refused(reason) => Validation::Unsupported(reason),
        Event::Failed { check, detail } => Validation::Invalid(Failure {
            state,
            check,
            detail,
        }),
        _ => Validation::Invalid(Failure {
            state,
            check: Check::Ending,
            detail: "actual temporal prefix or terminal execution differs from the claim".into(),
        }),
    }
}
