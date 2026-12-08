//! The core expression tags.
//!
//! Literals, state and bound variables, constants, operator calls,
//! functions, set enumeration, `EXCEPT`, the Boolean connectives, `IF`, the
//! set builtins and quantifiers. [`call`] and [`bindings`] are shared with
//! the witness walk.
//!
//! Slice K2 fills this file. Ported from `scripts/symbolic/engine.py` (`call`,
//! `bindings`, and the matching arms of `eval`).

use dive_ir::{
    Arg, Bound, BuiltinOp, ConstId, DefId, ExceptUpdate, ExprId, JunctionKind, LocalRef, OpRef,
    QuantKind, VarId,
};

use crate::dialect::{Binder, EmitBinding};
use crate::error::Error;
use crate::model::{Assigned, Cx, Env};
use crate::value::Value;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "evaluator core";

/// A number literal (`Num`).
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K2 lands.
pub fn num(cx: &mut Cx<'_>, text: &str) -> Result<Value, Error> {
    let _ = (cx, text);
    Err(Error::not_ported(AREA))
}

/// A string literal (`Str`).
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K2 lands.
pub fn string(cx: &mut Cx<'_>, text: &str) -> Result<Value, Error> {
    let _ = (cx, text);
    Err(Error::not_ported(AREA))
}

/// `TRUE` or `FALSE` (`Bool`).
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K2 lands.
pub fn boolean(cx: &mut Cx<'_>, flag: bool) -> Result<Value, Error> {
    let _ = (cx, flag);
    Err(Error::not_ported(AREA))
}

/// A state variable, primed or not (`Var`).
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K2 lands.
pub fn var(cx: &mut Cx<'_>, var: VarId, primed: bool, assigned: &Assigned) -> Result<Value, Error> {
    let _ = (cx, var, primed, assigned);
    Err(Error::not_ported(AREA))
}

/// A bound variable, operator argument or `LET` value (`Local`).
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K2 lands.
pub fn local(cx: &mut Cx<'_>, local: LocalRef, env: &Env) -> Result<Value, Error> {
    let _ = (cx, local, env);
    Err(Error::not_ported(AREA))
}

/// A declared constant (`Const`).
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K2 lands.
pub fn constant(cx: &mut Cx<'_>, constant: ConstId) -> Result<Value, Error> {
    let _ = (cx, constant);
    Err(Error::not_ported(AREA))
}

/// A definition without arguments (`Def`): its configured value when the
/// configuration overrides it, its body otherwise.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K2 lands.
pub fn def(cx: &mut Cx<'_>, def: DefId, env: &Env, assigned: &Assigned) -> Result<Value, Error> {
    let _ = (cx, def, env, assigned);
    Err(Error::not_ported(AREA))
}

/// An application of a user operator (`Apply`).
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K2 lands.
pub fn apply(
    cx: &mut Cx<'_>,
    callee: &OpRef,
    args: &[Arg],
    env: &Env,
    assigned: &Assigned,
) -> Result<Value, Error> {
    let _ = (cx, callee, args, env, assigned);
    Err(Error::not_ported(AREA))
}

/// The body of a user operator and the environment of its arguments:
/// the Python engine's `call`.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K2 lands.
pub fn call(
    cx: &mut Cx<'_>,
    def: DefId,
    args: &[Arg],
    env: &Env,
    assigned: &Assigned,
) -> Result<(ExprId, Env), Error> {
    let _ = (cx, def, args, env, assigned);
    Err(Error::not_ported(AREA))
}

/// The bindings of a binder, in domain order. Base body of the
/// [`bindings`](crate::dialect::Dialect::bindings) hook.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K2 lands.
pub fn bindings(
    cx: &mut Cx<'_>,
    binder: &Binder<'_>,
    env: &Env,
    assigned: &Assigned,
    emit: &mut EmitBinding<'_>,
) -> Result<(), Error> {
    let _ = (cx, binder, env, assigned, emit);
    Err(Error::not_ported(AREA))
}

/// `[domain -> range]` (`FcnSet`).
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K2 lands.
pub fn fcn_set(
    cx: &mut Cx<'_>,
    domain: ExprId,
    range: ExprId,
    env: &Env,
    assigned: &Assigned,
) -> Result<Value, Error> {
    let _ = (cx, domain, range, env, assigned);
    Err(Error::not_ported(AREA))
}

/// `[x \in S |-> e]` (`FcnCons`).
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K2 lands.
pub fn fcn_cons(
    cx: &mut Cx<'_>,
    bounds: &[Bound],
    body: ExprId,
    env: &Env,
    assigned: &Assigned,
) -> Result<Value, Error> {
    let _ = (cx, bounds, body, env, assigned);
    Err(Error::not_ported(AREA))
}

/// `\A` or `\E` over finite domains (`Quant`).
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K2 lands.
pub fn quant(
    cx: &mut Cx<'_>,
    kind: QuantKind,
    bounds: &[Bound],
    body: ExprId,
    env: &Env,
    assigned: &Assigned,
) -> Result<Value, Error> {
    let _ = (cx, kind, bounds, body, env, assigned);
    Err(Error::not_ported(AREA))
}

/// `f[x]` (`FcnApply`).
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K2 lands.
pub fn fcn_apply(
    cx: &mut Cx<'_>,
    fcn: ExprId,
    arg: ExprId,
    env: &Env,
    assigned: &Assigned,
) -> Result<Value, Error> {
    let _ = (cx, fcn, arg, env, assigned);
    Err(Error::not_ported(AREA))
}

/// `{a, b}` (`SetEnum`).
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K2 lands.
pub fn set_enum(
    cx: &mut Cx<'_>,
    items: &[ExprId],
    env: &Env,
    assigned: &Assigned,
) -> Result<Value, Error> {
    let _ = (cx, items, env, assigned);
    Err(Error::not_ported(AREA))
}

/// `@` inside an `EXCEPT` update (`ExceptAt`).
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K2 lands.
pub fn except_at(cx: &mut Cx<'_>, env: &Env) -> Result<Value, Error> {
    let _ = (cx, env);
    Err(Error::not_ported(AREA))
}

/// `[f EXCEPT ![a] = e]` (`Except`).
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K2 lands.
pub fn except(
    cx: &mut Cx<'_>,
    base: ExprId,
    updates: &[ExceptUpdate],
    env: &Env,
    assigned: &Assigned,
) -> Result<Value, Error> {
    let _ = (cx, base, updates, env, assigned);
    Err(Error::not_ported(AREA))
}

/// A conjunction or disjunction list (`Junction`).
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K2 lands.
pub fn junction(
    cx: &mut Cx<'_>,
    kind: JunctionKind,
    items: &[ExprId],
    env: &Env,
    assigned: &Assigned,
) -> Result<Value, Error> {
    let _ = (cx, kind, items, env, assigned);
    Err(Error::not_ported(AREA))
}

/// `~e` (`Not`).
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K2 lands.
pub fn not(
    cx: &mut Cx<'_>,
    operand: ExprId,
    env: &Env,
    assigned: &Assigned,
) -> Result<Value, Error> {
    let _ = (cx, operand, env, assigned);
    Err(Error::not_ported(AREA))
}

/// `a => b` (`Implies`).
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K2 lands.
pub fn implies(
    cx: &mut Cx<'_>,
    premise: ExprId,
    conclusion: ExprId,
    env: &Env,
    assigned: &Assigned,
) -> Result<Value, Error> {
    let _ = (cx, premise, conclusion, env, assigned);
    Err(Error::not_ported(AREA))
}

/// `IF c THEN a ELSE b` (`If`).
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K2 lands.
pub fn if_then_else(
    cx: &mut Cx<'_>,
    cond: ExprId,
    then: ExprId,
    other: ExprId,
    env: &Env,
    assigned: &Assigned,
) -> Result<Value, Error> {
    let _ = (cx, cond, then, other, env, assigned);
    Err(Error::not_ported(AREA))
}

/// `=`, `/=`, `\in`, `\notin`, `\subseteq`, `\cup`, `\cap`, `\` and `SUBSET`
/// (`Builtin`).
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K2 lands.
pub fn builtin(
    cx: &mut Cx<'_>,
    op: BuiltinOp,
    args: &[ExprId],
    env: &Env,
    assigned: &Assigned,
) -> Result<Value, Error> {
    let _ = (cx, op, args, env, assigned);
    Err(Error::not_ported(AREA))
}
