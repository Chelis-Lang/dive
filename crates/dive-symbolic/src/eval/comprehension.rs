//! `LET`, set filters and set maps.
//!
//! Ported from `scripts/symbolic/engine.py` (`let_scope` and the `Let`,
//! `SetFilter` and `SetMap` arms of `eval`). Refusals carry the Python
//! engine's text and come in its order. A binding whose guard is false is
//! skipped: its predicate or element is never evaluated.

use std::collections::BTreeSet;
use std::rc::Rc;

use dive_ir::{Bound, DefId, DefScope, ExprId};

use crate::bdd::Bdd;
use crate::dialect::{self, Binder};
use crate::error::Error;
use crate::eval::{self, core::BINDING_LIMIT};
use crate::model::{Assigned, Cx, Env};
use crate::ops;
use crate::ordered::OrderedMap;
use crate::pyrepr::Key;
use crate::value::{Enumeration, Function, FunctionSpace, Members, Value};

/// The environment extended by the values of `LET` definitions, each
/// evaluated in order in the environment the ones before it extended. The
/// witness walk uses it too. An operator with parameters is recorded with
/// the frame it closes over ([`Env::closures`]).
///
/// # Errors
///
/// A refusal of a definition declared `RECURSIVE` or of another kind of
/// definition, and the definitions' refusals.
pub fn let_scope(
    cx: &mut Cx<'_>,
    defs: &[DefId],
    env: &Env,
    assigned: &Assigned,
) -> Result<Env, Error> {
    let ir = cx.ir;
    let mut local = env.clone();
    for def in defs {
        let Some(definition) = ir.defs().get(def.index()) else {
            return Err(Error::Bug(format!(
                "definition {} is outside the specification",
                def.0
            )));
        };
        let slot = match definition.scope {
            DefScope::LetValue { slot, .. }
                if definition.params.is_empty() && !definition.recursive =>
            {
                slot
            }
            // An operator with parameters closes over the frame so far: the
            // values and operators defined before it.
            DefScope::Local { .. } if !definition.params.is_empty() && !definition.recursive => {
                let captured = Rc::new(local.clone());
                local.closures.insert(*def, captured);
                continue;
            }
            _ => return Err(Error::refusal("non-value or recursive LET")),
        };
        let value = eval::eval(cx, definition.body, &local, assigned)?;
        local.locals.insert(slot, value);
    }
    Ok(local)
}

/// `LET defs IN body` (`Let`).
///
/// # Errors
///
/// The refusals of [`let_scope`] and of the body.
pub fn let_in(
    cx: &mut Cx<'_>,
    defs: &[DefId],
    body: ExprId,
    env: &Env,
    assigned: &Assigned,
) -> Result<Value, Error> {
    let scope = let_scope(cx, defs, env, assigned)?;
    eval::eval(cx, body, &scope, assigned)
}

/// The one key of a binding of a single-variable binder.
fn single(keys: &[Key]) -> Result<&Key, Error> {
    match keys {
        [key] => Ok(key),
        _ => Err(Error::Bug(
            "a single-variable binder bound several keys".to_owned(),
        )),
    }
}

/// `{x \in S : p}` (`SetFilter`). Each member of `S` keeps its position and
/// belongs when it belongs to `S` and `p` holds of it; the result's
/// enumeration is the domain's. A domain `[1..n -> R]` is the set of its
/// functions as tuples ([`tuples`]).
///
/// # Errors
///
/// A refusal of an unbounded filter, of a domain that is not a set of
/// scalars or such a function space, of a function space of more than
/// 100000 functions, and the binder's, the domain's and the predicate's
/// refusals.
pub fn set_filter(
    cx: &mut Cx<'_>,
    bound: &Bound,
    pred: ExprId,
    env: &Env,
    assigned: &Assigned,
) -> Result<Value, Error> {
    let Some(domain) = bound.domain else {
        return Err(Error::refusal("unbounded set filter"));
    };
    let mut domain = dialect::member_domain(cx, domain, env, assigned)?;
    if let Value::FunctionSpace(space) = &domain {
        let Some(functions) = tuples(cx, space)? else {
            return Err(Error::refusal("filter over a non-atomic set"));
        };
        domain = functions.into();
    }
    let Value::Members(members) = &domain else {
        return Err(Error::refusal("filter over a non-atomic set"));
    };
    let enumeration = members.enumeration;
    let known = [domain.clone()];
    let binder = Binder {
        bounds: std::slice::from_ref(bound),
        multiple: false,
        known_domains: Some(&known),
    };
    let mut items = OrderedMap::new();
    dialect::bindings(
        cx,
        &binder,
        env,
        assigned,
        &mut |cx, keys, active, scope| {
            if cx.manager.is_false(&active) {
                return Ok(());
            }
            let key = single(keys)?.clone();
            let holds = eval::eval(cx, pred, scope, assigned)?;
            let holds = dialect::boolean(cx, &holds)?;
            let when = cx.manager.and(&active, &holds)?;
            items.insert(key, when);
            Ok(())
        },
    )?;
    Ok(Value::Members(Rc::new(Members::new(items, enumeration))))
}

/// The functions of `[1..n -> R]` as tuples, each once, for a constant
/// domain that is exactly `1..n` and a constant set of scalars `R`: a
/// function on `1..n` is the tuple of its values. `None` for any other
/// space.
///
/// # Errors
///
/// A refusal of more than 100000 functions, naming their number.
fn tuples(cx: &mut Cx<'_>, space: &FunctionSpace) -> Result<Option<Members>, Error> {
    let (Ok(domain), Ok(range)) = (
        dialect::static_set(cx, &space.domain),
        dialect::static_set(cx, &space.codomain),
    ) else {
        return Ok(None);
    };
    let length = domain.len();
    let indices: BTreeSet<i64> = domain
        .iter()
        .filter_map(|key| match key {
            Key::Int(index) => Some(*index),
            _ => None,
        })
        .collect();
    if indices.len() != length
        || !indices
            .iter()
            .zip(1_i64..)
            .all(|(index, expected)| *index == expected)
    {
        return Ok(None);
    }
    let count = u32::try_from(length)
        .ok()
        .and_then(|length| range.len().checked_pow(length));
    let Some(count) =
        count.filter(|&count| u128::try_from(count).is_ok_and(|c| c <= BINDING_LIMIT))
    else {
        return Err(Error::refusal(format!(
            "filter over a function space of {}^{length} functions exceeds 100000",
            range.len()
        )));
    };
    let truth = cx.manager.constant(true);
    let mut items = OrderedMap::new();
    if count > 0 {
        let mut positions = vec![0_usize; length];
        loop {
            let tuple = positions.iter().map(|&at| range[at].clone()).collect();
            items.insert(Key::Tuple(tuple), truth.clone());
            // The last position varies fastest.
            let mut carried = true;
            for position in positions.iter_mut().rev() {
                *position += 1;
                if *position < range.len() {
                    carried = false;
                    break;
                }
                *position = 0;
            }
            if carried {
                break;
            }
        }
    }
    Ok(Some(Members::new(items, Enumeration::Unique)))
}

/// The tuple a function on `1..n` with ground scalar values is, as a
/// scalar. `None` for any other function.
fn tuple(cx: &mut Cx<'_>, function: &Function) -> Result<Option<Value>, Error> {
    let mut values = Vec::with_capacity(function.0.len());
    for (expected, (index, value)) in (1_i64..).zip(function.0.iter()) {
        if *index != Key::Int(expected) {
            return Ok(None);
        }
        let scalar = match value {
            Value::Bool(truth) if cx.manager.is_true(truth) => Key::Bool(true),
            Value::Bool(truth) if cx.manager.is_false(truth) => Key::Bool(false),
            Value::Atom(_) => match ops::key(cx, value) {
                Ok(key) => key,
                Err(Error::Refusal(_)) => return Ok(None),
                Err(other) => return Err(other),
            },
            _ => return Ok(None),
        };
        values.push(scalar);
    }
    ops::atom(cx, &Key::Tuple(values)).map(Some)
}

/// `{e : x \in S}` (`SetMap`). A function on `1..n` with ground values is
/// its tuple. The image collects each alternative of `e`
/// in the order first produced, under the disjunction of the bindings that
/// produce it. A mapped set is an explicit enumeration, so it is
/// [`Enumeration::Reducible`].
///
/// # Errors
///
/// A refusal of an element that is not a scalar, and the binder's, the
/// domain's and the element's refusals.
pub fn set_map(
    cx: &mut Cx<'_>,
    element: ExprId,
    bounds: &[Bound],
    env: &Env,
    assigned: &Assigned,
) -> Result<Value, Error> {
    let binder = Binder {
        bounds,
        multiple: false,
        known_domains: None,
    };
    let mut items: OrderedMap<Key, Bdd> = OrderedMap::new();
    dialect::bindings(
        cx,
        &binder,
        env,
        assigned,
        &mut |cx, _keys, active, scope| {
            if cx.manager.is_false(&active) {
                return Ok(());
            }
            let mut value = eval::eval(cx, element, scope, assigned)?;
            if let Value::Function(function) = &value
                && let Some(scalar) = tuple(cx, function)?
            {
                value = scalar;
            }
            let Value::Atom(atom) = value else {
                return Err(Error::refusal("set map of compound values"));
            };
            for (key, when) in atom.0.iter() {
                let term = cx.manager.and(&active, when)?;
                // `result.get(k, false) | term`; `false | term` is `term`.
                let joined = match items.get(key) {
                    Some(before) => cx.manager.or(before, &term)?,
                    None => term,
                };
                items.insert(key.clone(), joined);
            }
            Ok(())
        },
    )?;
    Ok(Value::Members(Rc::new(Members::new(
        items,
        Enumeration::Reducible,
    ))))
}
