//! The initial states as one predicate over the layout (#1643).
//!
//! [`encode::build_initial`](crate::encode::build_initial) expands `Init`
//! into ground witnesses, at most 100000 of them. When `Init` is a
//! conjunction, through nullary definitions, of one `v \in S` or `v = e`
//! per state variable, with `S` and `e` constant-level, every scalar
//! variable ranges over its set independently. The initial states are then
//! the conjunction of each variable's membership in its set, and no
//! witness needs to be expanded.
//!
//! The expansion would emit one witness per element of the product of the
//! sets, each a different state, and count each as generated; TLC
//! generates the same states. So the generated count is the product of the
//! set sizes, which is also the number of states of the predicate. Any
//! other shape, a set outside the layout, a variable that is not a scalar
//! field, or a refusal while reading a set leaves `Init` to the expansion,
//! which then gives its own answer.

use dive_ir::{BuiltinOp, Effects, Expr, ExprId, JunctionKind, Level, VarId};
use num_bigint::BigUint;

use crate::bdd::Bdd;
use crate::count;
use crate::error::Error;
use crate::eval::{self, core};
use crate::model::{Assigned, Cx, Env};
use crate::ops;
use crate::ordered::OrderedMap;
use crate::pyrepr::Key;
use crate::value::{Enumeration, Value};

/// How a path check builds its initial states.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InitEncoding {
    /// The predicate where `Init` has its shape, the expansion otherwise.
    #[default]
    Predicate,
    /// Always the expansion of ground witnesses.
    Expand,
}

/// Effects under which a set's value is not a plain constant.
const UNSETTLED: Effects = Effects::IMPURE
    .union(Effects::LIVE_TLCGET)
    .union(Effects::USES_ENABLED)
    .union(Effects::TEMPORAL);

/// Builds the initial states as a predicate when `init` has the shape
/// described in the [module documentation](self). `Ok(false)` leaves them
/// to the expansion; nothing has been recorded then.
///
/// # Errors
///
/// A stop, or a bug when the predicate's state count is not the product of
/// the set sizes.
pub fn build(cx: &mut Cx<'_>, init: ExprId) -> Result<bool, Error> {
    let env = Env::default();
    let assigned = Assigned::new();
    let mut conjuncts = Vec::new();
    if !flatten(cx, init, &env, &assigned, &mut conjuncts)? {
        return Ok(false);
    }
    let mut sets: OrderedMap<VarId, Vec<Key>> = OrderedMap::new();
    for (var, set, single) in conjuncts {
        if sets.get(&var).is_some() {
            return Ok(false);
        }
        let Some(keys) = settle(read(cx, set, single, &env, &assigned))? else {
            return Ok(false);
        };
        sets.insert(var, keys);
    }
    if sets.len() != cx.model.names.len() {
        return Ok(false);
    }
    let mut initial = cx.manager.constant(true);
    let mut generated = BigUint::from(1_u8);
    for (var, keys) in sets.iter() {
        let Some(Value::Atom(state)) = cx.model.state.get(var).cloned() else {
            return Ok(false);
        };
        let mut member = cx.manager.constant(false);
        for key in keys {
            let Some(when) = state.0.get(key).filter(|_| !key.is_padding()) else {
                return Ok(false);
            };
            member = cx.manager.or(&member, when)?;
        }
        initial = cx.manager.and(&initial, &member)?;
        generated *= BigUint::from(keys.len());
    }
    if count::state_count(cx, &initial)? != generated {
        return Err(Error::Bug(
            "the initial predicate's states are not the product of its sets".to_owned(),
        ));
    }
    cx.model.initial = cx.manager.or(&cx.model.initial, &initial)?;
    cx.model.initial_generated += generated;
    Ok(true)
}

/// A refusal is `None`: the expansion reads the set again and gives its own
/// answer. Other errors propagate.
fn settle<T>(read: Result<Option<T>, Error>) -> Result<Option<T>, Error> {
    match read {
        Err(Error::Refusal(_)) => Ok(None),
        other => other,
    }
}

/// Collects the conjuncts of `expr` as `(variable, set or value, whether a
/// value)`. `false` when a conjunct has another shape.
fn flatten(
    cx: &mut Cx<'_>,
    expr: ExprId,
    env: &Env,
    assigned: &Assigned,
    out: &mut Vec<(VarId, ExprId, bool)>,
) -> Result<bool, Error> {
    let ir = cx.ir;
    match &eval::node(ir, expr)?.expr {
        Expr::Def(def) => {
            if cx.model.overrides.contains_key(def) {
                return Ok(false);
            }
            let Some((body, frame)) = settle(core::call(cx, *def, &[], env, assigned).map(Some))?
            else {
                return Ok(false);
            };
            if frame != Env::default() {
                return Ok(false);
            }
            flatten(cx, body, &frame, assigned, out)
        }
        Expr::Junction {
            kind: JunctionKind::And,
            items,
            ..
        } => {
            for &item in items {
                if !flatten(cx, item, env, assigned, out)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        Expr::Builtin { op, args } => {
            let single = match op {
                BuiltinOp::In => false,
                BuiltinOp::Eq => true,
                _ => return Ok(false),
            };
            let [left, right] = **args else {
                return Ok(false);
            };
            let Expr::Var {
                var,
                primed: false,
            } = eval::node(ir, left)?.expr
            else {
                return Ok(false);
            };
            let node = eval::node(ir, right)?;
            if node.level != Level::Constant || node.effects.intersects(UNSETTLED) {
                return Ok(false);
            }
            out.push((var, right, single));
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// The keys of the set `expr` denotes, or of the one value it denotes when
/// `single`: each a member under a constant `TRUE`, in the order the
/// expansion would emit them. `None` for anything else.
fn read(
    cx: &mut Cx<'_>,
    expr: ExprId,
    single: bool,
    env: &Env,
    assigned: &Assigned,
) -> Result<Option<Vec<Key>>, Error> {
    let mut value = eval::eval(cx, expr, env, assigned)?;
    if let Value::Bool(function) = &value {
        if !single {
            return Ok(None);
        }
        value = ops::boolean_atom(cx, function)?;
    }
    let items: Vec<(Key, Bdd)> = match &value {
        Value::Atom(atom) if single => atom.0.iter().map(|(k, b)| (k.clone(), b.clone())).collect(),
        Value::Members(members) if !single && members.enumeration != Enumeration::Unproved => {
            ops::comparable([members.items.keys()])?;
            members
                .items
                .iter()
                .map(|(k, b)| (k.clone(), b.clone()))
                .collect()
        }
        _ => return Ok(None),
    };
    let mut keys = Vec::with_capacity(items.len());
    for (key, when) in items {
        if cx.manager.is_false(&when) {
            continue;
        }
        if !cx.manager.is_true(&when) {
            return Ok(None);
        }
        keys.push(key);
    }
    if single && keys.len() != 1 {
        return Ok(None);
    }
    Ok(Some(keys))
}
