//! Projected integer counters.
//!
//! A state variable the property layout does not bound is a *counter*: the
//! layout gives it one placeholder alternative, `0`, so that every state
//! still assigns it, and no expression may read it. Its assignments are
//! constants (`n = 7` in `Init`, `n' = 4`) or increments of its own value
//! (`n' = n + 3`), kept as [`IntegerUpdate`] recipes beside the bits of the
//! witness that makes them. A counterexample decoded from the bits then gets
//! the counters' concrete values by replaying the recipes along its states
//! ([`replay`]).
//!
//! Ported from `scripts/symbolic/property_proof.py`: `IntegerUpdate`, the
//! counter rules of `PropertyModel.complete_layout`, `branches` and
//! `encode`, and the replay half of `PropertyModel.witness`.

use std::collections::BTreeSet;

use dive_ir::{Arg, Expr, ExprId, OpRef, StdOp, VarId};
use num_bigint::BigInt;

use crate::bdd::{Bdd, Bit};
use crate::error::Error;
use crate::eval;
use crate::model::{Bits, Cx, Point};
use crate::ordered::OrderedMap;
use crate::pyjson::Json;
use crate::value::IntegerUpdate;
use crate::witness::Trace;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "property proof";

/// The counter assignments of one witness, in state-variable order.
pub type Updates = OrderedMap<VarId, IntegerUpdate>;

/// The recipes of one action witness that assigns a counter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepRecipe {
    /// The witness's guard.
    pub guard: Bdd,
    /// The bits it changes, with their next-state functions.
    pub change: Bits,
    /// Its counter assignments.
    pub updates: Updates,
}

/// The counters of a property model and the recipes recorded while it was
/// bound.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Counters {
    /// The projected variables (Python's `counters`). Empty when the layout
    /// bounds every variable.
    pub vars: BTreeSet<VarId>,
    /// One entry per encoded `Init` witness: the cube of its bits and its
    /// counter assignments.
    pub initial: Vec<(Bdd, Updates)>,
    /// One entry per encoded action witness.
    pub steps: Vec<StepRecipe>,
}

/// The value of a numeral, as Python's `int()` reads it.
fn numeral(text: &str) -> Result<BigInt, Error> {
    let value = if !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()) {
        BigInt::parse_bytes(text.as_bytes(), 10)
    } else {
        None
    };
    value.ok_or_else(|| Error::refusal(format!("number literal outside decimal digits: {text}")))
}

/// The recipe of `var = right` in `Init`, or `var' = right` in an action,
/// for a counter `var` named `name`: a numeral, or in an action the counter
/// plus a numeral.
///
/// The value is not bounded: a counter never enters the bits, so the
/// nominal TLC range does not apply to it.
///
/// # Errors
///
/// The refusals `expected isolated integer assignment for <name>` (any
/// other right-hand side, and an increment in `Init`) and `expected isolated
/// integer increment for <name>` (a sum that is not the counter plus a
/// numeral); `operator argument` and `number literal outside decimal
/// digits: <text>` where Python fails by accident.
pub fn assignment(
    cx: &Cx<'_>,
    var: VarId,
    name: &str,
    init: bool,
    right: ExprId,
) -> Result<IntegerUpdate, Error> {
    let ir = cx.ir;
    match &eval::node(ir, right)?.expr {
        Expr::Num(text) => Ok(IntegerUpdate {
            relative: false,
            value: numeral(text)?,
        }),
        expr => {
            let sum = match expr {
                Expr::Apply {
                    callee: OpRef::Std(StdOp::IntegersPlus | StdOp::NaturalsPlus),
                    args,
                } if !init => Some(args),
                _ => None,
            };
            let Some(args) = sum else {
                return Err(Error::refusal(format!(
                    "expected isolated integer assignment for {name}"
                )));
            };
            let mut operands = Vec::with_capacity(args.len());
            for arg in &**args {
                let Arg::Expr { expr, .. } = arg else {
                    return Err(Error::refusal("operator argument"));
                };
                operands.push(&eval::node(ir, *expr)?.expr);
            }
            let increment = match operands.as_slice() {
                [
                    Expr::Var {
                        var: read,
                        primed: false,
                    },
                    Expr::Num(text),
                ] if *read == var => Some(text),
                _ => None,
            };
            let Some(text) = increment else {
                return Err(Error::refusal(format!(
                    "expected isolated integer increment for {name}"
                )));
            };
            Ok(IntegerUpdate {
                relative: true,
                value: numeral(text)?,
            })
        }
    }
}

/// Whether `f` is true at `point`: `self.b.let(point, f) == self.b.true`.
fn holds(cx: &mut Cx<'_>, point: &[(Bit, bool)], f: &Bdd) -> Result<bool, Error> {
    let value = cx.manager.restrict(f, point)?;
    Ok(cx.manager.is_true(&value))
}

/// Writes the counters' concrete values into `trace`, whose states were
/// decoded from `points` (initial state first).
///
/// The first state takes the recipes of the `Init` witness whose cube holds
/// there. Each later state takes those of the first recorded action witness
/// that is enabled in the state before and whose changed and unchanged bits
/// give exactly this state: an increment adds to the counter's value, a
/// constant replaces it. A model without counters leaves the trace alone.
///
/// # Errors
///
/// The refusals `missing initial counter values` and `missing transition
/// for concrete counter trace`, a stop, or [`Error::Bug`] for a trace whose
/// states and points differ in number.
pub fn replay(
    cx: &mut Cx<'_>,
    counters: &Counters,
    points: &[Point],
    trace: &mut Trace,
) -> Result<(), Error> {
    if counters.vars.is_empty() {
        return Ok(());
    }
    if points.len() != trace.states.len() || points.is_empty() {
        return Err(Error::Bug(
            "a counter trace whose points and states differ".to_owned(),
        ));
    }
    let bits: Vec<Bit> = cx.model.variables().collect();
    let literals = |point: &Point| -> Vec<(Bit, bool)> {
        bits.iter().copied().zip(point.iter().copied()).collect()
    };
    let first_point = literals(&points[0]);
    let mut first = None;
    for (cube, updates) in &counters.initial {
        if holds(cx, &first_point, cube)? {
            first = Some(updates);
            break;
        }
    }
    let first = first.filter(|updates| {
        updates.len() == counters.vars.len()
            && updates.keys().all(|var| counters.vars.contains(var))
    });
    let Some(first) = first else {
        return Err(Error::refusal("missing initial counter values"));
    };
    let mut integers: OrderedMap<VarId, BigInt> = first
        .iter()
        .map(|(var, update)| (*var, update.value.clone()))
        .collect();
    write(cx, trace, 0, &integers)?;
    for index in 1..points.len() {
        let old = literals(&points[index - 1]);
        let new = &points[index];
        let mut found = None;
        for recipe in &counters.steps {
            if !holds(cx, &old, &recipe.guard)? {
                continue;
            }
            let mut matches = true;
            for (position, bit) in bits.iter().enumerate() {
                let expected = match recipe.change.get(bit) {
                    Some(function) => holds(cx, &old, function)?,
                    None => old[position].1,
                };
                if Some(&expected) != new.get(position) {
                    matches = false;
                    break;
                }
            }
            if matches {
                found = Some(recipe);
                break;
            }
        }
        let Some(recipe) = found else {
            return Err(Error::refusal(
                "missing transition for concrete counter trace",
            ));
        };
        for (var, update) in recipe.updates.iter() {
            let value = if update.relative {
                integers.get(var).cloned().unwrap_or_default() + &update.value
            } else {
                update.value.clone()
            };
            integers.insert(*var, value);
        }
        write(cx, trace, index, &integers)?;
    }
    Ok(())
}

/// `trace["states"][index]["values"].update(integers)`.
fn write(
    cx: &Cx<'_>,
    trace: &mut Trace,
    index: usize,
    integers: &OrderedMap<VarId, BigInt>,
) -> Result<(), Error> {
    let Some(values) = trace.states.get_mut(index) else {
        return Err(Error::Bug("a counter trace state out of range".to_owned()));
    };
    for (var, value) in integers.iter() {
        let name = cx.model.names.get(var.index()).cloned().ok_or_else(|| {
            Error::Bug(format!("state variable {} is outside the document", var.0))
        })?;
        values.insert(name, Json::Int(value.clone()));
    }
    Ok(())
}

/// The counter recipes of one encoded assignment, and the assignment with
/// each counter's update replaced by the layout's placeholder: what
/// `PropertyModel.encode` hands the base encoding. `assigned` is in
/// assignment order; the recipes are in state-variable order, as Python
/// walks `self.names`.
#[must_use]
pub fn split(
    counters: &Counters,
    assigned: &crate::model::Assigned,
    names: usize,
) -> Updates {
    let mut recipes = Updates::new();
    for index in 0..names {
        let Ok(raw) = u32::try_from(index) else {
            break;
        };
        let var = VarId(raw);
        if !counters.vars.contains(&var) {
            continue;
        }
        if let Some(crate::value::Value::IntegerUpdate(update)) = assigned.get(&var) {
            recipes.insert(var, update.clone());
        }
    }
    recipes
}
