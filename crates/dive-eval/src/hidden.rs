//! Evaluation with hidden data: what an expression or an action yields for
//! every value of the parts of a state a `VIEW` drops.
//!
//! A state here is *masked*: each variable is an [`Abs`], a value whose
//! parts may be [`Abs::Hidden`]. [`Session`] evaluates expressions and
//! enumerates an action's successors over such a state. The result is exact
//! for every substitution of the hidden parts, or the evaluation fails with
//! [`Fail::Undecided`]:
//!
//! - a value computed from hidden data is itself hidden, as a [`Term`]:
//!   values computed alike are equal, so `h' = h + 1` holds on a step that
//!   set `h` to `h + 1` whatever `h` is;
//! - an `IF` whose test depends on hidden data has a hidden value;
//! - a decision that depends on hidden data (an action's `IF` or a `CASE`
//!   test, a quantifier's domain, a function argument, an equality whose
//!   known parts agree and whose terms differ) is undecided, and so is a
//!   junction or a quantifier unless another operand decides it;
//! - records, tuples, functions, `EXCEPT`, field selection, application at a
//!   known argument and the sequence operators keep known parts known.
//!
//! **Soundness.** The concrete evaluator never sees hidden data. A
//! subexpression is evaluated concretely only in a state whose masked
//! variables are absent and an environment whose masked slots are unset. A
//! read of either is recorded ([`note_missing`]), whatever the evaluator then
//! does with the error, and the subexpression is evaluated structurally
//! instead. So every value this module reports as known was computed from
//! known data alone, and every decision it takes reads known data alone.
//!
//! The `VIEW` certificate of temporal checking (issue #1695) is built on
//! this: a class representative whose dropped parts are hidden has, for
//! every value of those parts, the same successors and the same atoms.

#![allow(
    clippy::many_single_char_names,
    clippy::similar_names,
    reason = "short names follow the evaluator's, whose arms these mirror"
)]

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use dive_ir::{
    Arg, Bound, BuiltinOp, DefScope, Expr, ExprId, JunctionKind, LocalRef, OpRef, Pass, QuantKind,
    StdOp,
};
use dive_value::{Ctx, Value};

use crate::core::Core;
use crate::env::{Dyn, Env, Frame, OpVal, StateRef, Sv, control};
use crate::error::EvalError;
use crate::{Evaluator, Scope, St};

thread_local! {
    /// Whether a masked evaluation is running on this thread.
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
    /// Whether it read an absent variable or an unset slot.
    static MISSING: Cell<bool> = const { Cell::new(false) };
}

/// Records a read of an absent variable or an unset slot, if a masked
/// evaluation is running. The evaluator calls this wherever it finds a
/// variable without a value or a slot without a binding.
pub(crate) fn note_missing() {
    if ACTIVE.with(Cell::get) {
        MISSING.with(|m| m.set(true));
    }
}

/// Runs `f` with read recording on, and reports whether it read missing data.
fn watched<T>(f: impl FnOnce() -> T) -> (T, bool) {
    let outer = ACTIVE.with(|a| a.replace(true));
    let before = MISSING.with(|m| m.replace(false));
    let r = f();
    let missing = MISSING.with(|m| m.replace(before));
    ACTIVE.with(|a| a.set(outer));
    (r, missing)
}

/// A value whose parts may be hidden.
#[derive(Clone, Debug)]
pub enum Abs {
    /// A value that does not depend on hidden data.
    Known(Value),
    /// Some value, which may depend on hidden data, computed as the term.
    Hidden(Term),
    /// A function (a record, a tuple or a sequence included) with a known
    /// domain, at least one of whose values is not known.
    Fcn(Arc<Partial>),
}

/// How a hidden value is computed. Two values with the same term are equal
/// for every value of the hidden data: a term is a part of one masked state
/// or a deterministic operator applied to values.
#[derive(Clone, Debug)]
pub struct Term(Arc<Node>);

#[derive(Debug)]
enum Node {
    /// The part at `path` of variable `var` in the masked state `mask`.
    Leaf {
        mask: u64,
        var: usize,
        path: Vec<Value>,
    },
    /// A deterministic operator applied to values.
    Op { op: TermOp, args: Vec<Abs> },
    /// A value about which nothing is known, the same only as itself.
    Fresh(u64),
}

/// The operators of [`Node::Op`]: each is a function of its arguments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TermOp {
    Builtin(BuiltinOp),
    Std(StdOp),
    /// `f[x]`.
    Apply,
    /// `IF c THEN a ELSE b`.
    Cond,
    /// `[f EXCEPT ![p] = v]`, the path `p` a tuple.
    Except,
    /// A set of the arguments.
    Set,
}

/// The next mask or fresh term number.
static NEXT_TERM: AtomicU64 = AtomicU64::new(0);

impl Term {
    fn fresh() -> Self {
        Self(Arc::new(Node::Fresh(NEXT_TERM.fetch_add(1, Ordering::Relaxed))))
    }

    fn op(op: TermOp, args: Vec<Abs>) -> Abs {
        Abs::Hidden(Self(Arc::new(Node::Op { op, args })))
    }
}

/// Whether a built-in operator is a function of its operands' values.
const fn pure_builtin(op: BuiltinOp) -> bool {
    use BuiltinOp as B;
    matches!(
        op,
        B::Eq
            | B::Neq
            | B::In
            | B::NotIn
            | B::Subseteq
            | B::Cup
            | B::Cap
            | B::SetMinus
            | B::PowerSet
            | B::BigUnion
            | B::Domain
            | B::Times
            | B::Not
            | B::And
            | B::Or
            | B::Implies
            | B::Equiv
    )
}

/// A built-in operator applied to values, hidden.
fn builtin_term(op: BuiltinOp, args: &[Abs]) -> Abs {
    if pure_builtin(op) {
        Term::op(TermOp::Builtin(op), args.to_vec())
    } else {
        Abs::Hidden(Term::fresh())
    }
}

/// A standard-module operator applied to values, hidden.
fn std_term(op: StdOp, args: &[Abs]) -> Abs {
    if !op.impure() && op.support() == dive_ir::StdSupport::Core {
        Term::op(TermOp::Std(op), args.to_vec())
    } else {
        Abs::Hidden(Term::fresh())
    }
}

/// The entries of a function with hidden values.
#[derive(Clone, Debug)]
pub struct Partial {
    /// The arguments, in the order of the function's domain, with their values.
    entries: Vec<(Value, Abs)>,
    /// What the function is built as once every value is known.
    shape: Shape,
}

/// How to rebuild a [`Partial`] whose values are all known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    /// A record: string keys.
    Record,
    /// A tuple or a sequence: keys `1..n`.
    Tuple,
    /// Any other function.
    Function,
}

impl Abs {
    /// The value, if it is known.
    #[must_use]
    pub const fn known(&self) -> Option<&Value> {
        match self {
            Self::Known(v) => Some(v),
            _ => None,
        }
    }

    /// Whether some part of the value is hidden.
    #[must_use]
    pub const fn is_known(&self) -> bool {
        matches!(self, Self::Known(_))
    }

    /// `value` with the part at `path` hidden. A key of `path` that the
    /// value at that point does not have leaves the value unchanged.
    ///
    /// # Errors
    /// A value that cannot be rebuilt.
    pub fn hide(&self, path: &[Value], ctx: Ctx) -> Result<Self, EvalError> {
        self.hide_as(path, ctx, &Term::fresh())
    }

    /// `value` with the part at `path` hidden as `leaf`.
    fn hide_as(&self, path: &[Value], ctx: Ctx, leaf: &Term) -> Result<Self, EvalError> {
        let Some((first, rest)) = path.split_first() else {
            return Ok(Self::Hidden(leaf.clone()));
        };
        let Some(partial) = self.entries() else {
            return Ok(self.clone());
        };
        let mut partial = partial;
        for (key, value) in &mut partial.entries {
            if key == first {
                *value = value.hide_as(rest, ctx, leaf)?;
            }
        }
        close(partial.shape, partial.entries, ctx)
    }

    /// The parts of a function as entries, for a known function or a partial
    /// one.
    fn entries(&self) -> Option<Partial> {
        match self {
            Self::Fcn(p) => Some((**p).clone()),
            Self::Known(Value::Fcn(f)) => {
                let shape = if f.is_record_literal() {
                    Shape::Record
                } else if f.as_tuple().is_some() {
                    Shape::Tuple
                } else {
                    Shape::Function
                };
                Some(Partial {
                    entries: f.iter().map(|(k, v)| (k, Self::Known(v.clone()))).collect(),
                    shape,
                })
            }
            _ => None,
        }
    }

    /// The paths of the hidden parts, each a list of function arguments.
    #[must_use]
    pub fn hidden_paths(&self) -> Vec<Vec<Value>> {
        let mut out = Vec::new();
        self.collect_hidden(&mut Vec::new(), &mut out);
        out
    }

    fn collect_hidden(&self, at: &mut Vec<Value>, out: &mut Vec<Vec<Value>>) {
        match self {
            Self::Known(_) => {}
            Self::Hidden(_) => out.push(at.clone()),
            Self::Fcn(p) => {
                for (k, v) in &p.entries {
                    at.push(k.clone());
                    v.collect_hidden(at, out);
                    at.pop();
                }
            }
        }
    }

    /// Whether `concrete` agrees with this value outside its hidden parts.
    ///
    /// # Errors
    /// An evaluation error comparing two known parts.
    pub fn covers(&self, concrete: &Value, ev: &Evaluator) -> Result<bool, EvalError> {
        match self {
            Self::Hidden(_) => Ok(true),
            Self::Known(v) => ev.equal_values(v, concrete),
            Self::Fcn(p) => {
                let Value::Fcn(f) = concrete else {
                    return Ok(false);
                };
                if f.len() != p.entries.len() {
                    return Ok(false);
                }
                for (k, v) in &p.entries {
                    match f.apply(k) {
                        Some(c) if v.covers(c, ev)? => {}
                        _ => return Ok(false),
                    }
                }
                Ok(true)
            }
        }
    }
}

/// Rebuilds a function from its entries: known when every value is.
fn close(shape: Shape, entries: Vec<(Value, Abs)>, ctx: Ctx) -> Result<Abs, EvalError> {
    if entries.iter().any(|(_, v)| !v.is_known()) {
        return Ok(Abs::Fcn(Arc::new(Partial { entries, shape })));
    }
    let known = entries.into_iter().map(|(k, v)| {
        let Abs::Known(v) = v else {
            unreachable!("checked above")
        };
        (k, v)
    });
    Ok(Abs::Known(match shape {
        Shape::Tuple => Value::tuple(known.map(|(_, v)| v).collect()),
        Shape::Record => {
            let mut fields = Vec::new();
            for (k, v) in known {
                let Value::Str(a) = k else {
                    return Err(EvalError::bug("record with a non-string field"));
                };
                fields.push((a, v));
            }
            Value::record(fields, ctx)?
        }
        Shape::Function => Value::fcn(known.collect(), ctx)?,
    }))
}

/// Why a masked evaluation has no answer.
#[derive(Clone, Debug)]
pub enum Fail {
    /// A decision depends on hidden data.
    Undecided {
        /// The expression whose value was needed.
        expr: ExprId,
        /// What kind of decision it was.
        what: &'static str,
    },
    /// A construct this module does not evaluate over hidden data.
    Unsupported {
        /// The expression.
        expr: ExprId,
        /// What it is.
        what: &'static str,
    },
    /// The evaluation failed for every value of the hidden data.
    Eval(EvalError),
}

impl From<EvalError> for Fail {
    fn from(e: EvalError) -> Self {
        Self::Eval(e)
    }
}

impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Undecided { what, .. } => write!(f, "{what} depends on data the VIEW drops"),
            Self::Unsupported { what, .. } => write!(f, "{what} over data the VIEW drops"),
            Self::Eval(e) => write!(f, "{e}"),
        }
    }
}

type R<T> = Result<T, Fail>;

/// A masked state: each variable's value, `None` where unassigned.
pub type Masked = Arc<[Option<Abs>]>;

/// The states an expression is evaluated in.
#[derive(Clone)]
struct ASt {
    s0: Option<Masked>,
    s1: Option<Masked>,
    primed: bool,
}

/// What a slot holds.
#[derive(Clone)]
enum ASlot {
    Unset,
    /// A binding with no hidden data.
    Sv(Sv),
    /// A value with hidden data.
    Abs(Abs),
    /// A lazily evaluated definition.
    Thunk(Arc<AThunk>),
    /// An operator defined here, closing over an abstract frame.
    Op {
        def: dive_ir::DefId,
        parent: Option<Arc<AFrame>>,
        dynamic: ADyn,
    },
    /// A recursive function's name, inside its definition.
    Rec(Arc<ARec>),
}

struct AThunk {
    expr: ExprId,
    env: AEnv,
    st: ASt,
    value: OnceLock<R<Abs>>,
}

struct ARec {
    name: dive_ir::Slot,
    bounds: Vec<Bound>,
    body: ExprId,
    env: AEnv,
    st: ASt,
    domain: Vec<Value>,
    memo: std::sync::Mutex<HashMap<Value, Abs>>,
}

#[derive(Clone)]
struct AFrame {
    def: dive_ir::DefId,
    depth: u32,
    slots: Vec<ASlot>,
    parent: Option<Arc<AFrame>>,
}

/// Substitutions pushed while evaluating with hidden data, newest last, over
/// the concrete dynamic context of the scope evaluation started in.
#[derive(Clone, Default)]
struct ADyn {
    base: Dyn,
    subst: Vec<(dive_ir::DeclId, ASlot)>,
    at: Option<Abs>,
}

#[derive(Clone)]
struct AEnv {
    frame: Arc<AFrame>,
    dynamic: ADyn,
}

/// An abstract frame over a concrete one.
fn aframe(f: &Arc<Frame>) -> Arc<AFrame> {
    Arc::new(AFrame {
        def: f.def,
        depth: f.depth,
        slots: f.slots.iter().map(|s| ASlot::Sv(s.clone())).collect(),
        parent: f.parent.as_ref().map(aframe),
    })
}

impl AEnv {
    fn from_env(env: &Env) -> Self {
        Self {
            frame: aframe(&env.frame),
            dynamic: ADyn {
                base: env.dynamic.clone(),
                subst: Vec::new(),
                at: None,
            },
        }
    }

    fn frame_up(&self, up: u32) -> Option<&Arc<AFrame>> {
        let mut f = &self.frame;
        for _ in 0..up {
            f = f.parent.as_ref()?;
        }
        Some(f)
    }

    fn frame_at_depth(&self, depth: u32) -> Option<&Arc<AFrame>> {
        let mut f = &self.frame;
        while f.depth > depth {
            f = f.parent.as_ref()?;
        }
        (f.depth == depth).then_some(f)
    }

    fn slot(&self, lr: LocalRef) -> Option<&ASlot> {
        self.frame_up(lr.up)?.slots.get(lr.slot.index())
    }

    fn bind(&mut self, slot: usize, v: ASlot) {
        let f = Arc::make_mut(&mut self.frame);
        if f.slots.len() <= slot {
            f.slots.resize(slot + 1, ASlot::Unset);
        }
        f.slots[slot] = v;
    }
}

/// Evaluates expressions and actions over masked states.
pub struct Session {
    core: Arc<Core>,
}

impl Evaluator {
    /// A session for evaluating over masked states.
    #[must_use]
    pub fn hidden_session(&self) -> Session {
        Session {
            core: self.core.clone(),
        }
    }
}

/// A branch of an action: the successor's variables, `None` while unassigned.
type Branch = Vec<Option<Abs>>;

impl Session {
    /// A masked state from a concrete one, with the parts at `paths` hidden.
    /// Each path is a variable index and a list of function arguments.
    ///
    /// # Errors
    /// A value that cannot be rebuilt.
    pub fn mask(
        &self,
        state: &[Value],
        paths: &[(usize, Vec<Value>)],
    ) -> Result<Masked, EvalError> {
        let mut out: Vec<Option<Abs>> = state.iter().map(|v| Some(Abs::Known(v.clone()))).collect();
        let mask = NEXT_TERM.fetch_add(1, Ordering::Relaxed);
        for (var, path) in paths {
            if let Some(Some(v)) = out.get_mut(*var) {
                let leaf = Term(Arc::new(Node::Leaf {
                    mask,
                    var: *var,
                    path: path.clone(),
                }));
                *v = v.hide_as(path, self.core.ctx, &leaf)?;
            }
        }
        Ok(out.into())
    }

    /// The value of `expr` in `scope` at the masked state `s0`, and at the
    /// successor `s1` for an action-level expression.
    ///
    /// # Errors
    /// [`Fail`].
    pub fn eval(&self, scope: &Scope, expr: ExprId, s0: &Masked, s1: Option<&Masked>) -> R<Abs> {
        let st = ASt {
            s0: Some(s0.clone()),
            s1: s1.cloned(),
            primed: false,
        };
        self.eval_in(&mut AEnv::from_env(&scope.env), &st, expr)
    }

    /// The successors of the action `expr` in `scope` from the masked state
    /// `s0`, in the order the action's disjuncts and domains give them.
    ///
    /// # Errors
    /// [`Fail`]; a successor with an unassigned variable is unsupported.
    pub fn successors(&self, scope: &Scope, expr: ExprId, s0: &Masked) -> R<Vec<Masked>> {
        let n = self.core.ir.vars().len();
        let mut env = AEnv::from_env(&scope.env);
        let branches = self.act(&mut env, s0, vec![None; n], expr)?;
        branches
            .into_iter()
            .map(|b| {
                if b.iter().any(Option::is_none) {
                    return Err(Fail::Unsupported {
                        expr,
                        what: "a successor with an unassigned variable",
                    });
                }
                Ok(b.into())
            })
            .collect()
    }

    /// Whether the action `expr` in `scope` is enabled at `s0`: with `sub`,
    /// whether it has a step that changes `sub` (`ENABLED <<A>>_sub`).
    ///
    /// # Errors
    /// [`Fail`].
    pub fn enabled(
        &self,
        scope: &Scope,
        expr: ExprId,
        sub: Option<ExprId>,
        s0: &Masked,
    ) -> R<bool> {
        let next = self.successors(scope, expr, s0)?;
        let Some(sub) = sub else {
            return Ok(!next.is_empty());
        };
        let before = self.eval(scope, sub, s0, None)?;
        let mut pending = Pending::default();
        for t in &next {
            let after = self.eval(scope, sub, t, None)?;
            let changes = match self.equal(&before, &after)? {
                Some(same) => Ok(!same),
                None => Err(Fail::Undecided {
                    expr: sub,
                    what: "a step's subscript",
                }),
            };
            if pending.decides(changes, true)? {
                return Ok(true);
            }
        }
        pending.finish(Abs::Known(Value::FALSE)).map(|_| false)
    }

    // ---------------------------------------------------------------------
    // Concrete evaluation of the known parts
    // ---------------------------------------------------------------------

    fn concrete_state(m: Option<&Masked>) -> StateRef {
        match m {
            None => StateRef::Null,
            Some(m) => StateRef::Vals(
                m.iter()
                    .map(|v| match v {
                        Some(Abs::Known(v)) => Some(v.clone()),
                        _ => None,
                    })
                    .collect(),
            ),
        }
    }

    fn concrete_st(st: &ASt) -> St {
        St {
            s0: Self::concrete_state(st.s0.as_ref()),
            s1: Self::concrete_state(st.s1.as_ref()),
            control: control::CLEAR,
        }
    }

    fn concrete_slot(s: &ASlot) -> Sv {
        match s {
            ASlot::Sv(sv) => sv.clone(),
            ASlot::Thunk(t) => match t.value.get() {
                Some(Ok(Abs::Known(v))) => Sv::Val(v.clone()),
                _ => Sv::Unset,
            },
            // An operator closes over its frame, whose hidden slots are
            // unset in the concrete copy.
            ASlot::Op {
                def,
                parent,
                dynamic,
            } => Sv::op(OpVal::Def {
                def: *def,
                parent: parent.as_deref().map(Self::concrete_frame),
                dynamic: Some(Self::concrete_dyn(dynamic)),
            }),
            ASlot::Unset | ASlot::Abs(_) | ASlot::Rec(_) => Sv::Unset,
        }
    }

    fn concrete_frame(f: &AFrame) -> Arc<Frame> {
        let parent = f.parent.as_deref().map(Self::concrete_frame);
        let mut env = Env::new(f.def, f.depth, f.slots.len(), parent, Dyn::default());
        for (i, s) in f.slots.iter().enumerate() {
            env.bind(i, Self::concrete_slot(s));
        }
        env.frame
    }

    fn concrete_dyn(d: &ADyn) -> Dyn {
        let mut dynamic = d.base.clone();
        for (decl, s) in &d.subst {
            dynamic.push(*decl, Self::concrete_slot(s));
        }
        dynamic.at = match &d.at {
            Some(Abs::Known(v)) => Some(v.clone()),
            _ => None,
        };
        dynamic
    }

    fn concrete_env(env: &AEnv) -> Env {
        Env {
            frame: Self::concrete_frame(&env.frame),
            dynamic: Self::concrete_dyn(&env.dynamic),
        }
    }

    /// The concrete value of `e`, or `None` if computing it reads hidden data.
    fn delegate(&self, env: &AEnv, st: &ASt, e: ExprId) -> Option<R<Abs>> {
        let mut cenv = Self::concrete_env(env);
        let cst = Self::concrete_st(st);
        let (r, missing) = watched(|| {
            self.core
                .eval(&mut cenv, &cst, e)
                .and_then(|ev| self.core.embed(ev))
        });
        if missing {
            return None;
        }
        Some(r.map(Abs::Known).map_err(Fail::Eval))
    }

    // ---------------------------------------------------------------------
    // Expressions
    // ---------------------------------------------------------------------

    fn eval_in(&self, env: &mut AEnv, st: &ASt, e: ExprId) -> R<Abs> {
        if let Some(r) = self.delegate(env, st, e) {
            return r;
        }
        self.structural(env, st, e)
    }

    fn decide(&self, env: &mut AEnv, st: &ASt, e: ExprId, what: &'static str) -> R<bool> {
        match self.eval_in(env, st, e)? {
            Abs::Known(Value::Bool(b)) => Ok(b),
            Abs::Known(_) => Err(Fail::Eval(EvalError::general(format!(
                "{what} is not a Boolean"
            )))),
            _ => Err(Fail::Undecided { expr: e, what }),
        }
    }

    fn known(&self, env: &mut AEnv, st: &ASt, e: ExprId, what: &'static str) -> R<Value> {
        match self.eval_in(env, st, e)? {
            Abs::Known(v) => Ok(v),
            _ => Err(Fail::Undecided { expr: e, what }),
        }
    }

    fn elements(&self, set: &Value, e: ExprId) -> R<Arc<[Value]>> {
        match set {
            Value::Set(s) => Ok(s.elements(self.core.ctx).map_err(EvalError::from)?),
            _ => Err(Fail::Unsupported {
                expr: e,
                what: "a quantifier over a non-set",
            }),
        }
    }

    #[allow(clippy::too_many_lines, reason = "one arm per construct")]
    fn structural(&self, env: &mut AEnv, st: &ASt, e: ExprId) -> R<Abs> {
        let ir = self.core.ir.clone();
        let node = ir.node(e);
        let ctx = self.core.ctx;
        match &node.expr {
            Expr::Var { var, primed } => {
                let s = if *primed || st.primed {
                    if *primed && st.primed {
                        return Err(Fail::Unsupported {
                            expr: e,
                            what: "a doubly primed variable",
                        });
                    }
                    if st.primed {
                        st.s0.as_ref()
                    } else {
                        st.s1.as_ref()
                    }
                } else {
                    st.s0.as_ref()
                };
                match s.and_then(|s| s.get(var.index()).cloned()).flatten() {
                    Some(v) => Ok(v),
                    None => Err(Fail::Unsupported {
                        expr: e,
                        what: "a variable without a value",
                    }),
                }
            }
            Expr::Local(lr) => {
                let slot = env.slot(*lr).cloned().unwrap_or(ASlot::Unset);
                self.force(env, st, &slot, e)
            }
            Expr::Def(d) => {
                let d = self.core.redirect(*d);
                self.call(env, st, d, None, &[], e)
            }
            Expr::Apply { callee, args } => self.apply(env, st, callee, args, e),
            Expr::Builtin { op, args } => {
                let mut vals = Vec::with_capacity(args.len());
                for a in args {
                    vals.push(self.eval_in(env, st, *a)?);
                }
                self.builtin(*op, &vals, e)
            }
            Expr::Junction { kind, items, .. } => {
                // An operand that depends on hidden data does not matter when
                // another decides the junction: in either evaluation order
                // the junction has that operand's value.
                let decides = *kind == JunctionKind::Or;
                let mut pending = Pending::default();
                for item in items {
                    let r = self.decide(env, st, *item, "a junction operand");
                    if pending.decides(r, decides)? {
                        return Ok(Abs::Known(Value::Bool(decides)));
                    }
                }
                pending.finish(Abs::Known(Value::Bool(!decides)))
            }
            Expr::Not(a) => Ok(Abs::Known(Value::Bool(!self.decide(
                env,
                st,
                *a,
                "a negation",
            )?))),
            Expr::Implies(a, b) => {
                if !self.decide(env, st, *a, "an implication")? {
                    return Ok(Abs::Known(Value::TRUE));
                }
                Ok(Abs::Known(Value::Bool(self.decide(
                    env,
                    st,
                    *b,
                    "an implication",
                )?)))
            }
            Expr::Equiv(a, b) => {
                let x = self.decide(env, st, *a, "an equivalence")?;
                let y = self.decide(env, st, *b, "an equivalence")?;
                Ok(Abs::Known(Value::Bool(x == y)))
            }
            Expr::If { cond, then, other } => match self.eval_in(env, st, *cond)? {
                Abs::Known(Value::Bool(true)) => self.eval_in(env, st, *then),
                Abs::Known(Value::Bool(false)) => self.eval_in(env, st, *other),
                Abs::Known(_) => Err(Fail::Eval(EvalError::general("an IF test is not a Boolean"))),
                c => {
                    // A value chosen by hidden data: both branches, each of
                    // which must evaluate for every value of that data.
                    let undecided = |_| Fail::Undecided {
                        expr: e,
                        what: "an IF test",
                    };
                    let a = self.eval_in(env, st, *then).map_err(undecided)?;
                    let b = self.eval_in(env, st, *other).map_err(undecided)?;
                    if self.same(&a, &b)? {
                        return Ok(a);
                    }
                    Ok(Term::op(TermOp::Cond, vec![c, a, b]))
                }
            },
            Expr::Case { arms, other } => {
                for arm in arms {
                    if self.decide(env, st, arm.guard, "a CASE guard")? {
                        return self.eval_in(env, st, arm.value);
                    }
                }
                match other {
                    Some(o) => self.eval_in(env, st, *o),
                    None => Err(Fail::Eval(EvalError::general(
                        "Attempted to evaluate a CASE with no conditions true.",
                    ))),
                }
            }
            Expr::Quant { kind, bounds, body } => {
                let mut found = None;
                let mut result = *kind == QuantKind::Forall;
                let mut pending = Pending::default();
                self.for_each_binding(env, st, bounds, e, &mut |this, env| {
                    if *kind != QuantKind::Choose {
                        // As for a junction: a body that depends on hidden
                        // data does not matter once another decides.
                        let decides = *kind == QuantKind::Exists;
                        let r = this.decide(env, st, *body, "a quantifier body");
                        if pending.decides(r, decides)? {
                            result = decides;
                            return Ok(false);
                        }
                        return Ok(true);
                    }
                    if this.decide(env, st, *body, "a quantifier body")? {
                        found = Some(Self::bound_value(env, bounds)?);
                        return Ok(false);
                    }
                    Ok(true)
                })?;
                if *kind == QuantKind::Choose {
                    return found.map(Abs::Known).ok_or_else(|| {
                        Fail::Eval(EvalError::general(
                            "Attempted to compute the value of an expression of form\nCHOOSE x \\in S: P, but no element of S satisfied P.",
                        ))
                    });
                }
                if result != (*kind == QuantKind::Forall) {
                    return Ok(Abs::Known(Value::Bool(result)));
                }
                pending.finish(Abs::Known(Value::Bool(result)))
            }
            Expr::SetFilter { bound, pred } => {
                let mut kept = Vec::new();
                let bounds = std::slice::from_ref(bound);
                self.for_each_binding(env, st, bounds, e, &mut |this, env| {
                    if this.decide(env, st, *pred, "a set filter")? {
                        kept.push(Self::bound_value(env, bounds)?);
                    }
                    Ok(true)
                })?;
                Ok(Abs::Known(Value::set(kept, ctx).map_err(EvalError::from)?))
            }
            Expr::SetMap { expr, bounds } => {
                let mut out = Vec::new();
                self.for_each_binding(env, st, bounds, e, &mut |this, env| {
                    out.push(this.eval_in(env, st, *expr)?);
                    Ok(true)
                })?;
                Ok(set_of(out, ctx)?)
            }
            Expr::FcnCons { bounds, body } => {
                let mut entries = Vec::new();
                self.for_each_binding(env, st, bounds, e, &mut |this, env| {
                    let key = Self::bound_value(env, bounds)?;
                    entries.push((key, this.eval_in(env, st, *body)?));
                    Ok(true)
                })?;
                let shape = tuple_shape(&entries);
                Ok(close(shape, entries, ctx)?)
            }
            Expr::RecFcn { name, bounds, body } => {
                let [b] = &bounds[..] else {
                    return Err(Fail::Unsupported {
                        expr: e,
                        what: "a recursive function of several arguments",
                    });
                };
                if b.tuple || b.vars.len() != 1 {
                    return Err(Fail::Unsupported {
                        expr: e,
                        what: "a recursive function of several arguments",
                    });
                }
                let domain = match b.domain {
                    Some(d) => self.known(env, st, d, "a function's domain")?,
                    None => {
                        return Err(Fail::Unsupported {
                            expr: e,
                            what: "an unbounded recursive function",
                        });
                    }
                };
                let domain = self.elements(&domain, e)?.to_vec();
                let rec = Arc::new(ARec {
                    name: *name,
                    bounds: bounds.to_vec(),
                    body: *body,
                    env: env.clone(),
                    st: st.clone(),
                    domain: domain.clone(),
                    memo: std::sync::Mutex::new(HashMap::new()),
                });
                let mut entries = Vec::with_capacity(domain.len());
                for key in domain {
                    let value = self.rec_apply(&rec, &key)?;
                    entries.push((key, value));
                }
                let shape = tuple_shape(&entries);
                Ok(close(shape, entries, ctx)?)
            }
            Expr::SetEnum(items) => {
                let mut out = Vec::with_capacity(items.len());
                for i in items {
                    out.push(self.eval_in(env, st, *i)?);
                }
                Ok(set_of(out, ctx)?)
            }
            Expr::Tuple(items) => {
                let mut entries = Vec::with_capacity(items.len());
                for (i, item) in items.iter().enumerate() {
                    entries.push((index_key(i), self.eval_in(env, st, *item)?));
                }
                Ok(close(Shape::Tuple, entries, ctx)?)
            }
            Expr::Record(fields) => {
                let names = self.core.field_atoms(e)?.to_vec();
                let mut entries = Vec::with_capacity(fields.len());
                for (f, a) in fields.iter().zip(names) {
                    entries.push((Value::Str(a), self.eval_in(env, st, f.value)?));
                }
                Ok(close(Shape::Record, entries, ctx)?)
            }
            Expr::FcnApply { fcn, arg } => {
                if let Expr::Local(lr) = &ir.node(*fcn).expr
                    && let Some(ASlot::Rec(rec)) = env.slot(*lr).cloned()
                {
                    let key = self.known(env, st, *arg, "a function argument")?;
                    return self.rec_apply(&rec, &key);
                }
                let f = self.eval_in(env, st, *fcn)?;
                let a = self.eval_in(env, st, *arg)?;
                self.apply_value(&f, &a, e)
            }
            Expr::RecordSelect { record, .. } => {
                let r = self.eval_in(env, st, *record)?;
                let name = self.core.field_atoms(e)?[0].clone();
                self.apply_value(&r, &Abs::Known(Value::Str(name)), e)
            }
            Expr::Except { base, updates } => {
                let mut value = self.eval_in(env, st, *base)?;
                for u in updates {
                    let mut path = Vec::with_capacity(u.path.len());
                    for p in &*u.path {
                        match self.eval_in(env, st, *p)? {
                            Abs::Known(k) => path.push(k),
                            _ => return Ok(Abs::Hidden(Term::fresh())),
                        }
                    }
                    value = self.except(env, st, &value, &path, u.value)?;
                }
                Ok(value)
            }
            Expr::ExceptAt => env.dynamic.at.clone().ok_or(Fail::Unsupported {
                expr: e,
                what: "@ outside EXCEPT",
            }),
            Expr::Let { defs, body } => {
                for &d in defs {
                    let def = ir.def(d);
                    if let DefScope::LetValue { slot, pass, .. } = def.scope {
                        let s = match pass {
                            Pass::Strict => abs_slot(self.eval_in(env, st, def.body)?),
                            Pass::Lazy | Pass::Direct => ASlot::Thunk(Arc::new(AThunk {
                                expr: def.body,
                                env: env.clone(),
                                st: st.clone(),
                                value: OnceLock::new(),
                            })),
                        };
                        env.bind(slot.index(), s);
                    }
                }
                self.eval_in(env, st, *body)
            }
            Expr::Subst { bindings, body } => {
                let outer = env.clone();
                let mut inner = env.clone();
                for b in bindings {
                    let s = match &b.value {
                        Arg::Expr { expr, .. } => ASlot::Thunk(Arc::new(AThunk {
                            expr: *expr,
                            env: outer.clone(),
                            st: st.clone(),
                            value: OnceLock::new(),
                        })),
                        Arg::Op {
                            op: OpRef::Def(d), ..
                        } => ASlot::Op {
                            def: *d,
                            parent: None,
                            dynamic: outer.dynamic.clone(),
                        },
                        Arg::Op { .. } => {
                            return Err(Fail::Unsupported {
                                expr: e,
                                what: "an operator substitution",
                            });
                        }
                    };
                    inner.dynamic.subst.push((b.decl, s));
                }
                self.eval_in(&mut inner, st, *body)
            }
            Expr::SubstRef { decl, primed } => {
                let found = env
                    .dynamic
                    .subst
                    .iter()
                    .rev()
                    .find(|(d, _)| d == decl)
                    .map(|(_, s)| s.clone());
                if let Some(s) = found {
                    if *primed {
                        let st1 = prime(st);
                        return self.force(env, &st1, &s, e);
                    }
                    return self.force(env, st, &s, e);
                }
                if let Some(Sv::Thunk(t)) = env.dynamic.base.lookup(*decl) {
                    // A substitution of the scope evaluation started in: its
                    // expression, in its own context.
                    let t = t.clone();
                    let st1 = if *primed { prime(st) } else { st.clone() };
                    return self.eval_in(&mut AEnv::from_env(&t.env), &st1, t.expr);
                }
                if let Some(Sv::Val(v)) = env.dynamic.base.lookup(*decl) {
                    return Ok(Abs::Known(v.clone()));
                }
                let d = ir.decl(*decl);
                match d.var {
                    Some(var) => {
                        let s = if *primed {
                            st.s1.as_ref()
                        } else {
                            st.s0.as_ref()
                        };
                        s.and_then(|s| s.get(var.index()).cloned()).flatten().ok_or(
                            Fail::Unsupported {
                                expr: e,
                                what: "a variable without a value",
                            },
                        )
                    }
                    None => Err(Fail::Unsupported {
                        expr: e,
                        what: "a substituted constant",
                    }),
                }
            }
            Expr::Label { body, .. } | Expr::Selected(body) => self.eval_in(env, st, *body),
            Expr::Prime(a) => {
                let st1 = prime(st);
                self.eval_in(env, &st1, *a)
            }
            Expr::Unchanged(a) => {
                let x = self.eval_in(env, st, *a)?;
                let y = self.eval_in(env, &prime(st), *a)?;
                match self.equal(&x, &y)? {
                    Some(b) => Ok(Abs::Known(Value::Bool(b))),
                    None => Err(Fail::Undecided {
                        expr: e,
                        what: "UNCHANGED",
                    }),
                }
            }
            Expr::Enabled(a) => {
                let Some(s0) = st.s0.clone() else {
                    return Err(Fail::Unsupported {
                        expr: e,
                        what: "ENABLED without a state",
                    });
                };
                let n = ir.vars().len();
                let branches = self.act(env, &s0, vec![None; n], *a)?;
                Ok(Abs::Known(Value::Bool(!branches.is_empty())))
            }
            Expr::StepAngle { action, sub } => {
                let s0 = st.s0.clone().ok_or(Fail::Unsupported {
                    expr: e,
                    what: "an action without a state",
                })?;
                let Some(s1) = st.s1.clone() else {
                    return Err(Fail::Unsupported {
                        expr: e,
                        what: "an action without a successor",
                    });
                };
                let _ = s0;
                if !self.decide(env, st, *action, "an action")? {
                    return Ok(Abs::Known(Value::FALSE));
                }
                let x = self.eval_in(env, st, *sub)?;
                let y = self.eval_in(env, &prime(st), *sub)?;
                let _ = s1;
                match self.equal(&x, &y)? {
                    Some(same) => Ok(Abs::Known(Value::Bool(!same))),
                    None => Err(Fail::Undecided {
                        expr: e,
                        what: "a step's subscript",
                    }),
                }
            }
            Expr::StepBox { action, sub } => {
                if self.decide(env, st, *action, "an action")? {
                    return Ok(Abs::Known(Value::TRUE));
                }
                let x = self.eval_in(env, st, *sub)?;
                let y = self.eval_in(env, &prime(st), *sub)?;
                match self.equal(&x, &y)? {
                    Some(same) => Ok(Abs::Known(Value::Bool(same))),
                    None => Err(Fail::Undecided {
                        expr: e,
                        what: "a step's subscript",
                    }),
                }
            }
            _ => Err(Fail::Unsupported {
                expr: e,
                what: "this construct",
            }),
        }
    }

    /// The value a quantifier's bound variables currently hold, as one value
    /// (a tuple for several).
    fn bound_value(env: &AEnv, bounds: &[Bound]) -> R<Value> {
        let mut vals = Vec::new();
        for b in bounds {
            let mut group = Vec::new();
            for v in &*b.vars {
                match env.frame.slots.get(v.index()) {
                    Some(ASlot::Sv(Sv::Val(x))) => group.push(x.clone()),
                    _ => return Err(Fail::Eval(EvalError::bug("unbound quantifier variable"))),
                }
            }
            if b.tuple {
                vals.push(Value::tuple(group));
            } else {
                vals.extend(group);
            }
        }
        Ok(if vals.len() == 1 {
            vals.pop().unwrap_or(Value::FALSE)
        } else {
            Value::tuple(vals)
        })
    }

    /// Calls `body` with each binding of `bounds`, stopping when it returns
    /// `false`. Every domain must be known.
    fn for_each_binding(
        &self,
        env: &mut AEnv,
        st: &ASt,
        bounds: &[Bound],
        e: ExprId,
        body: &mut dyn FnMut(&Self, &mut AEnv) -> R<bool>,
    ) -> R<bool> {
        let Some((b, rest)) = bounds.split_first() else {
            return body(self, env);
        };
        let Some(d) = b.domain else {
            return Err(Fail::Unsupported {
                expr: e,
                what: "an unbounded quantifier",
            });
        };
        let domain = self.known(env, st, d, "a quantifier's domain")?;
        if !b.tuple && b.vars.len() > 1 {
            // `x, y \in S`: each variable ranges over S independently.
            return self.for_each_independent(env, st, b, rest, &domain, e, body);
        }
        for x in self.elements(&domain, e)?.iter() {
            if b.tuple {
                let Some(parts) = x.as_fcn().and_then(dive_value::Fcn::as_tuple) else {
                    return Err(Fail::Eval(EvalError::general(
                        "a tuple pattern over a non-tuple",
                    )));
                };
                if parts.len() != b.vars.len() {
                    return Err(Fail::Eval(EvalError::general(
                        "a tuple pattern of another length",
                    )));
                }
                for (v, p) in b.vars.iter().zip(parts) {
                    env.bind(v.index(), ASlot::Sv(Sv::Val(p.clone())));
                }
                if !self.for_each_binding(env, st, rest, e, body)? {
                    return Ok(false);
                }
            } else {
                for v in &*b.vars {
                    env.bind(v.index(), ASlot::Sv(Sv::Val(x.clone())));
                }
                if !self.for_each_binding(env, st, rest, e, body)? {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    #[allow(clippy::too_many_arguments, reason = "the recursion's state")]
    fn for_each_independent(
        &self,
        env: &mut AEnv,
        st: &ASt,
        b: &Bound,
        rest: &[Bound],
        domain: &Value,
        e: ExprId,
        body: &mut dyn FnMut(&Self, &mut AEnv) -> R<bool>,
    ) -> R<bool> {
        let elems = self.elements(domain, e)?;
        let k = b.vars.len();
        let mut idx = vec![0usize; k];
        if elems.is_empty() {
            return Ok(true);
        }
        loop {
            for (v, i) in b.vars.iter().zip(&idx) {
                env.bind(v.index(), ASlot::Sv(Sv::Val(elems[*i].clone())));
            }
            if !self.for_each_binding(env, st, rest, e, body)? {
                return Ok(false);
            }
            let mut j = k;
            loop {
                if j == 0 {
                    return Ok(true);
                }
                j -= 1;
                idx[j] += 1;
                if idx[j] < elems.len() {
                    break;
                }
                idx[j] = 0;
            }
        }
    }

    fn force(&self, env: &mut AEnv, st: &ASt, slot: &ASlot, e: ExprId) -> R<Abs> {
        match slot {
            ASlot::Sv(Sv::Val(v)) => Ok(Abs::Known(v.clone())),
            ASlot::Sv(sv) => {
                // A concrete binding (a thunk or an operator): evaluate it
                // concretely; it closes over known data only.
                let sv = sv.clone();
                let mut cenv = Self::concrete_env(env);
                let cst = Self::concrete_st(st);
                let (r, missing) = watched(|| {
                    self.core
                        .force(&mut cenv, &sv, &cst, e)
                        .and_then(|ev| self.core.embed(ev))
                });
                if missing {
                    if let Sv::Thunk(t) = &sv {
                        // A lazy value of the scope evaluation started in,
                        // which reads hidden data: its expression, in its
                        // own context.
                        return self.eval_in(&mut AEnv::from_env(&t.env), st, t.expr);
                    }
                    return Err(Fail::Unsupported {
                        expr: e,
                        what: "a definition evaluated outside this module",
                    });
                }
                Ok(Abs::Known(r?))
            }
            ASlot::Abs(a) => Ok(a.clone()),
            ASlot::Thunk(t) => t
                .value
                .get_or_init(|| self.eval_in(&mut t.env.clone(), &t.st, t.expr))
                .clone(),
            ASlot::Op {
                def,
                parent,
                dynamic,
            } => {
                let mut callee = AEnv {
                    frame: Arc::new(AFrame {
                        def: *def,
                        depth: self.core.ir.def(*def).depth,
                        slots: vec![ASlot::Unset; self.core.ir.def(*def).frame.len()],
                        parent: parent.clone(),
                    }),
                    dynamic: dynamic.clone(),
                };
                self.eval_in(&mut callee, st, self.core.ir.def(*def).body)
            }
            ASlot::Rec(_) => Err(Fail::Unsupported {
                expr: e,
                what: "a recursive function used as a value",
            }),
            ASlot::Unset => Err(Fail::Unsupported {
                expr: e,
                what: "an unbound name",
            }),
        }
    }

    fn rec_apply(&self, rec: &Arc<ARec>, key: &Value) -> R<Abs> {
        if let Some(v) = rec.memo.lock().ok().and_then(|m| m.get(key).cloned()) {
            return Ok(v);
        }
        if !rec.domain.contains(key) {
            return Err(Fail::Eval(EvalError::general(
                "a recursive function applied outside its domain",
            )));
        }
        let mut env = rec.env.clone();
        env.bind(rec.name.index(), ASlot::Rec(rec.clone()));
        let Some(b) = rec.bounds.first() else {
            return Err(Fail::Eval(EvalError::bug(
                "a recursive function with no bound",
            )));
        };
        for v in &*b.vars {
            env.bind(v.index(), ASlot::Sv(Sv::Val(key.clone())));
        }
        let v = self.eval_in(&mut env, &rec.st, rec.body)?;
        if let Ok(mut m) = rec.memo.lock() {
            m.insert(key.clone(), v.clone());
        }
        Ok(v)
    }

    /// Calls the definition `d` with `args`.
    fn call(
        &self,
        caller: &mut AEnv,
        st: &ASt,
        d: dive_ir::DefId,
        parent: Option<Arc<AFrame>>,
        args: &[Arg],
        e: ExprId,
    ) -> R<Abs> {
        let def = self.core.ir.def(d);
        if def.std.is_some() {
            return Err(Fail::Unsupported {
                expr: e,
                what: "an overridden operator",
            });
        }
        let callee = self.callee_env(caller, st, d, parent, args, e)?;
        let mut callee = callee;
        self.eval_in(&mut callee, st, def.body)
    }

    fn callee_env(
        &self,
        caller: &mut AEnv,
        st: &ASt,
        d: dive_ir::DefId,
        parent: Option<Arc<AFrame>>,
        args: &[Arg],
        e: ExprId,
    ) -> R<AEnv> {
        let def = self.core.ir.def(d);
        if args.len() != def.params.len() {
            return Err(Fail::Eval(EvalError::bug("arity mismatch")));
        }
        let parent = match def.scope {
            DefScope::Local { .. } | DefScope::Inline { .. } => match parent {
                Some(p) => Some(p),
                None => Some(
                    caller
                        .frame_at_depth(def.depth.saturating_sub(1))
                        .cloned()
                        .ok_or(Fail::Unsupported {
                            expr: e,
                            what: "an operator without its frame",
                        })?,
                ),
            },
            _ => None,
        };
        let mut callee = AEnv {
            frame: Arc::new(AFrame {
                def: d,
                depth: def.depth,
                slots: vec![ASlot::Unset; def.frame.len()],
                parent,
            }),
            dynamic: caller.dynamic.clone(),
        };
        for (i, a) in args.iter().enumerate() {
            let s = self.arg_slot(caller, st, a, e)?;
            callee.bind(i, s);
        }
        Ok(callee)
    }

    fn arg_slot(&self, caller: &mut AEnv, st: &ASt, a: &Arg, e: ExprId) -> R<ASlot> {
        Ok(match a {
            Arg::Expr { expr, pass } => match pass {
                Pass::Lazy => ASlot::Thunk(Arc::new(AThunk {
                    expr: *expr,
                    env: caller.clone(),
                    st: st.clone(),
                    value: OnceLock::new(),
                })),
                Pass::Strict | Pass::Direct => abs_slot(self.eval_in(caller, st, *expr)?),
            },
            Arg::Op { op, .. } => self.op_slot(caller, op, e)?,
        })
    }

    fn op_slot(&self, caller: &AEnv, op: &OpRef, e: ExprId) -> R<ASlot> {
        match op {
            OpRef::Def(d) => {
                let def = self.core.ir.def(*d);
                let parent = match def.scope {
                    DefScope::Local { .. } | DefScope::Inline { .. } => {
                        caller.frame_at_depth(def.depth.saturating_sub(1)).cloned()
                    }
                    _ => None,
                };
                Ok(ASlot::Op {
                    def: *d,
                    parent,
                    dynamic: caller.dynamic.clone(),
                })
            }
            OpRef::Param(lr) => Ok(caller.slot(*lr).cloned().unwrap_or(ASlot::Unset)),
            OpRef::Std(s) => Ok(ASlot::Sv(Sv::op(OpVal::Std(*s)))),
            OpRef::Builtin(b) => Ok(ASlot::Sv(Sv::op(OpVal::Builtin(*b)))),
            _ => Err(Fail::Unsupported {
                expr: e,
                what: "an operator argument",
            }),
        }
    }

    fn apply(&self, env: &mut AEnv, st: &ASt, callee: &OpRef, args: &[Arg], e: ExprId) -> R<Abs> {
        match callee {
            OpRef::Def(d) => {
                let d = self.core.redirect(*d);
                let def = self.core.ir.def(d);
                if let Some(s) = def.std {
                    return self.std(env, st, s, args, e);
                }
                self.call(env, st, d, None, args, e)
            }
            OpRef::Param(lr) => {
                let slot = env.slot(*lr).cloned().unwrap_or(ASlot::Unset);
                self.apply_slot(env, st, &slot, args, e)
            }
            OpRef::Std(s) => self.std(env, st, *s, args, e),
            OpRef::Builtin(b) => {
                let mut vals = Vec::with_capacity(args.len());
                for a in args {
                    let Arg::Expr { expr, .. } = a else {
                        return Err(Fail::Unsupported {
                            expr: e,
                            what: "an operator argument to a built-in",
                        });
                    };
                    vals.push(self.eval_in(env, st, *expr)?);
                }
                self.builtin(*b, &vals, e)
            }
            _ => Err(Fail::Unsupported {
                expr: e,
                what: "this operator",
            }),
        }
    }

    fn apply_slot(
        &self,
        env: &mut AEnv,
        st: &ASt,
        slot: &ASlot,
        args: &[Arg],
        e: ExprId,
    ) -> R<Abs> {
        match slot {
            ASlot::Op {
                def,
                parent,
                dynamic,
            } => {
                let mut caller = env.clone();
                let saved = std::mem::replace(&mut caller.dynamic, dynamic.clone());
                let r = self.call(&mut caller, st, *def, parent.clone(), args, e);
                caller.dynamic = saved;
                r
            }
            ASlot::Sv(Sv::Op(op)) => match &**op {
                OpVal::Std(s) => self.std(env, st, *s, args, e),
                OpVal::Builtin(b) => self.apply(env, st, &OpRef::Builtin(*b), args, e),
                OpVal::Def {
                    def,
                    parent,
                    dynamic,
                } => {
                    let slot = ASlot::Op {
                        def: *def,
                        parent: parent.as_ref().map(aframe),
                        dynamic: ADyn {
                            base: dynamic.clone().unwrap_or_else(|| env.dynamic.base.clone()),
                            subst: Vec::new(),
                            at: None,
                        },
                    };
                    self.apply_slot(env, st, &slot, args, e)
                }
                _ => Err(Fail::Unsupported {
                    expr: e,
                    what: "a concrete operator argument",
                }),
            },
            _ => Err(Fail::Unsupported {
                expr: e,
                what: "an operator parameter",
            }),
        }
    }

    /// Applies an operator argument to abstract values (a `SelectSeq`
    /// predicate).
    fn apply_op_abs(
        &self,
        env: &AEnv,
        st: &ASt,
        slot: &ASlot,
        vals: Vec<Abs>,
        e: ExprId,
    ) -> R<Abs> {
        let ASlot::Op {
            def,
            parent,
            dynamic,
        } = slot
        else {
            return Err(Fail::Unsupported {
                expr: e,
                what: "an operator argument",
            });
        };
        let d = self.core.ir.def(*def);
        let parent = match d.scope {
            DefScope::Local { .. } | DefScope::Inline { .. } => parent.clone(),
            _ => None,
        };
        let mut callee = AEnv {
            frame: Arc::new(AFrame {
                def: *def,
                depth: d.depth,
                slots: vec![ASlot::Unset; d.frame.len()],
                parent,
            }),
            dynamic: dynamic.clone(),
        };
        let _ = env;
        for (i, v) in vals.into_iter().enumerate() {
            callee.bind(i, abs_slot(v));
        }
        self.eval_in(&mut callee, st, d.body)
    }

    /// A Java-overridden operator: the sequence operators over hidden data.
    #[allow(clippy::too_many_lines, reason = "one arm per sequence operator")]
    fn std(&self, env: &mut AEnv, st: &ASt, s: StdOp, args: &[Arg], e: ExprId) -> R<Abs> {
        let ctx = self.core.ctx;
        let mut vals = Vec::with_capacity(args.len());
        let mut ops = Vec::new();
        for a in args {
            match a {
                Arg::Expr { expr, .. } => vals.push(self.eval_in(env, st, *expr)?),
                Arg::Op { op, .. } => ops.push(self.op_slot(env, op, e)?),
            }
        }
        if ops.is_empty() && vals.iter().all(Abs::is_known) {
            let known: Vec<Value> = vals
                .into_iter()
                .filter_map(|v| v.known().cloned())
                .collect();
            let mut cenv = Self::concrete_env(env);
            let cst = Self::concrete_st(st);
            let (r, missing) = watched(|| {
                self.core
                    .apply_op_values(&mut cenv, &cst, &OpVal::Std(s), &known, e)
            });
            if missing {
                return Ok(Abs::Hidden(Term::fresh()));
            }
            return Ok(Abs::Known(r?));
        }
        let opaque = || Ok(std_term(s, &vals));
        let seq = |v: &Abs| -> Option<Vec<Abs>> {
            let p = v.entries()?;
            if p.shape != Shape::Tuple && !p.entries.is_empty() {
                return None;
            }
            Some(p.entries.into_iter().map(|(_, v)| v).collect())
        };
        let rebuild = |items: Vec<Abs>| -> R<Abs> {
            let entries = items
                .into_iter()
                .enumerate()
                .map(|(i, v)| (index_key(i), v))
                .collect();
            Ok(close(Shape::Tuple, entries, ctx)?)
        };
        let int = |v: &Abs| v.known().and_then(Value::as_int).and_then(|i| i.to_i64());
        match (s, vals.as_slice()) {
            (StdOp::SequencesLen, [a]) => match seq(a) {
                Some(items) => Ok(Abs::Known(Value::Int(
                    i64::try_from(items.len()).map_err(|_| EvalError::bug("length"))?,
                ))),
                None => opaque(),
            },
            (StdOp::SequencesAppend, [a, x]) => match seq(a) {
                Some(mut items) => {
                    items.push(x.clone());
                    rebuild(items)
                }
                None => opaque(),
            },
            (StdOp::SequencesConcat, [a, b]) => match (seq(a), seq(b)) {
                (Some(mut x), Some(y)) => {
                    x.extend(y);
                    rebuild(x)
                }
                _ => opaque(),
            },
            (StdOp::SequencesHead, [a]) => match seq(a) {
                Some(items) if !items.is_empty() => Ok(items[0].clone()),
                Some(_) => Err(Fail::Eval(EvalError::general(
                    "Attempted to apply Head to the empty sequence.",
                ))),
                None => opaque(),
            },
            (StdOp::SequencesTail, [a]) => match seq(a) {
                Some(items) if !items.is_empty() => rebuild(items[1..].to_vec()),
                Some(_) => Err(Fail::Eval(EvalError::general(
                    "Attempted to apply Tail to the empty sequence.",
                ))),
                None => opaque(),
            },
            (StdOp::SequencesSubSeq, [a, m, n]) => match (seq(a), int(m), int(n)) {
                (Some(items), Some(m), Some(n)) => {
                    if m > n {
                        return rebuild(Vec::new());
                    }
                    let len = i64::try_from(items.len()).unwrap_or(i64::MAX);
                    if m < 1 || n > len {
                        return Err(Fail::Eval(EvalError::general(
                            "SubSeq indices out of range",
                        )));
                    }
                    let (m, n) = (
                        usize::try_from(m - 1).unwrap_or(0),
                        usize::try_from(n).unwrap_or(0),
                    );
                    rebuild(items[m..n].to_vec())
                }
                (Some(_), _, _) => Err(Fail::Undecided {
                    expr: e,
                    what: "SubSeq's bounds",
                }),
                _ => opaque(),
            },
            (StdOp::SequencesSelectSeq, [a]) => {
                let Some(items) = seq(a) else {
                    return Ok(Abs::Hidden(Term::fresh()));
                };
                let Some(test) = ops.first() else {
                    return Err(Fail::Unsupported {
                        expr: e,
                        what: "SelectSeq without a test",
                    });
                };
                let mut kept = Vec::new();
                for item in items {
                    match self.apply_op_abs(env, st, test, vec![item.clone()], e)? {
                        Abs::Known(Value::Bool(true)) => kept.push(item),
                        Abs::Known(Value::Bool(false)) => {}
                        _ => {
                            return Err(Fail::Undecided {
                                expr: e,
                                what: "SelectSeq's test",
                            });
                        }
                    }
                }
                rebuild(kept)
            }
            _ if ops.is_empty() => opaque(),
            _ => Err(Fail::Unsupported {
                expr: e,
                what: "an overridden operator over data the VIEW drops",
            }),
        }
    }

    /// A built-in operator applied to abstract operands.
    fn builtin(&self, op: BuiltinOp, vals: &[Abs], e: ExprId) -> R<Abs> {
        match (op, vals) {
            (BuiltinOp::Eq | BuiltinOp::Neq, [a, b]) => match self.equal(a, b)? {
                Some(eq) => Ok(Abs::Known(Value::Bool(eq == (op == BuiltinOp::Eq)))),
                None => Ok(builtin_term(op, vals)),
            },
            (BuiltinOp::In | BuiltinOp::NotIn, [Abs::Known(x), Abs::Known(set)]) => {
                let m = self.core.member(x, set)?;
                Ok(Abs::Known(Value::Bool(m == (op == BuiltinOp::In))))
            }
            (
                BuiltinOp::Cup | BuiltinOp::Cap | BuiltinOp::SetMinus,
                [Abs::Known(a), Abs::Known(b)],
            ) => Ok(Abs::Known(self.core.set_op(op, a.clone(), b.clone())?)),
            (BuiltinOp::In | BuiltinOp::NotIn, [x, Abs::Known(Value::Set(s))]) => {
                let mut any = false;
                for y in s.elements(self.core.ctx).map_err(EvalError::from)?.iter() {
                    match self.equal(x, &Abs::Known(y.clone()))? {
                        Some(true) => {
                            any = true;
                            break;
                        }
                        Some(false) => {}
                        None => return Ok(builtin_term(op, vals)),
                    }
                }
                Ok(Abs::Known(Value::Bool(any == (op == BuiltinOp::In))))
            }
            (BuiltinOp::Domain, [f]) => match f.entries() {
                Some(p) => Ok(Abs::Known(
                    Value::set(
                        p.entries.into_iter().map(|(k, _)| k).collect(),
                        self.core.ctx,
                    )
                    .map_err(EvalError::from)?,
                )),
                None => Ok(builtin_term(op, vals)),
            },
            _ if vals.iter().all(Abs::is_known) => Err(Fail::Unsupported {
                expr: e,
                what: "a built-in operator over values computed from hidden data",
            }),
            _ => Ok(builtin_term(op, vals)),
        }
    }

    /// Equality: `Some` when it holds or fails for every value of the hidden
    /// parts, `None` otherwise.
    ///
    /// # Errors
    /// An evaluation error comparing two known parts.
    pub fn equal(&self, a: &Abs, b: &Abs) -> R<Option<bool>> {
        match (a, b) {
            (Abs::Known(x), Abs::Known(y)) => Ok(Some(self.core.equals(x, y)?)),
            _ if self.same(a, b)? => Ok(Some(true)),
            (Abs::Hidden(_), _) | (_, Abs::Hidden(_)) => Ok(None),
            _ => {
                let (Some(p), Some(q)) = (a.entries(), b.entries()) else {
                    return Ok(None);
                };
                if p.entries.len() != q.entries.len() {
                    return Ok(Some(false));
                }
                let mut unknown = false;
                for (k, v) in &p.entries {
                    let Some((_, w)) = q.entries.iter().find(|(j, _)| j == k) else {
                        return Ok(Some(false));
                    };
                    match self.equal(v, w)? {
                        Some(false) => return Ok(Some(false)),
                        Some(true) => {}
                        None => unknown = true,
                    }
                }
                Ok(if unknown { None } else { Some(true) })
            }
        }
    }

    /// Whether `a` and `b` are computed alike: the same known values and the
    /// same terms, so equal for every value of the hidden data.
    fn same(&self, a: &Abs, b: &Abs) -> R<bool> {
        match (a, b) {
            (Abs::Known(x), Abs::Known(y)) => Ok(self.core.equals(x, y)?),
            (Abs::Hidden(s), Abs::Hidden(t)) => self.same_term(s, t),
            (Abs::Fcn(p), Abs::Fcn(q)) => {
                if p.entries.len() != q.entries.len() {
                    return Ok(false);
                }
                for ((j, v), (k, w)) in p.entries.iter().zip(&q.entries) {
                    if j != k || !self.same(v, w)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    fn same_term(&self, s: &Term, t: &Term) -> R<bool> {
        if Arc::ptr_eq(&s.0, &t.0) {
            return Ok(true);
        }
        match (&*s.0, &*t.0) {
            (
                Node::Leaf { mask, var, path },
                Node::Leaf {
                    mask: m,
                    var: v,
                    path: p,
                },
            ) => Ok(mask == m && var == v && path == p),
            (Node::Op { op, args }, Node::Op { op: o, args: a }) => {
                if op != o || args.len() != a.len() {
                    return Ok(false);
                }
                for (x, y) in args.iter().zip(a) {
                    if !self.same(x, y)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            (Node::Fresh(i), Node::Fresh(j)) => Ok(i == j),
            _ => Ok(false),
        }
    }

    /// `f[a]` for abstract `f` and `a`.
    fn apply_value(&self, f: &Abs, a: &Abs, e: ExprId) -> R<Abs> {
        let Abs::Known(key) = a else {
            return Ok(Term::op(TermOp::Apply, vec![f.clone(), a.clone()]));
        };
        match f {
            Abs::Known(Value::Fcn(fcn)) => Ok(Abs::Known(self.core.apply_fcn(fcn, key)?)),
            Abs::Known(_) => Err(Fail::Unsupported {
                expr: e,
                what: "application of a non-function",
            }),
            Abs::Hidden(_) => Ok(Term::op(TermOp::Apply, vec![f.clone(), a.clone()])),
            Abs::Fcn(p) => p
                .entries
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.clone())
                .ok_or_else(|| {
                    Fail::Eval(EvalError::general(
                        "Attempted to apply a function to an argument not in its domain.",
                    ))
                }),
        }
    }

    /// `[value EXCEPT !path = new]`, with `@` the value at `path`.
    fn except(&self, env: &mut AEnv, st: &ASt, value: &Abs, path: &[Value], new: ExprId) -> R<Abs> {
        let Some((first, rest)) = path.split_first() else {
            let mut inner = env.clone();
            inner.dynamic.at = Some(value.clone());
            return self.eval_in(&mut inner, st, new);
        };
        let Some(mut p) = value.entries() else {
            // A hidden function: the update of its value at `path`.
            let at = path.iter().fold(value.clone(), |f, k| {
                Term::op(TermOp::Apply, vec![f, Abs::Known(k.clone())])
            });
            let mut inner = env.clone();
            inner.dynamic.at = Some(at);
            let v = self.eval_in(&mut inner, st, new)?;
            return Ok(Term::op(
                TermOp::Except,
                vec![value.clone(), Abs::Known(Value::tuple(path.to_vec())), v],
            ));
        };
        let mut found = false;
        for (k, v) in &mut p.entries {
            if k == first {
                *v = self.except(env, st, v, rest, new)?;
                found = true;
            }
        }
        if !found {
            // TLC leaves a function unchanged at an argument outside its domain.
            return Ok(value.clone());
        }
        Ok(close(p.shape, p.entries, self.core.ctx)?)
    }

    // ---------------------------------------------------------------------
    // Actions
    // ---------------------------------------------------------------------

    /// The branches of the action `e` from `s0`, extending `s1`.
    #[allow(clippy::too_many_lines, reason = "one arm per action construct")]
    fn act(&self, env: &mut AEnv, s0: &Masked, s1: Branch, e: ExprId) -> R<Vec<Branch>> {
        let ir = self.core.ir.clone();
        let st = ASt {
            s0: Some(s0.clone()),
            s1: Some(s1.clone().into()),
            primed: false,
        };
        match &ir.node(e).expr {
            Expr::Junction { kind, items, .. } => match kind {
                JunctionKind::And => {
                    let mut branches = vec![s1];
                    for item in items {
                        let mut next = Vec::new();
                        for b in branches {
                            next.extend(self.act(env, s0, b, *item)?);
                        }
                        branches = next;
                        if branches.is_empty() {
                            break;
                        }
                    }
                    Ok(branches)
                }
                JunctionKind::Or => {
                    let mut out = Vec::new();
                    for item in items {
                        out.extend(self.act(env, s0, s1.clone(), *item)?);
                    }
                    Ok(out)
                }
            },
            Expr::Builtin {
                op: BuiltinOp::Eq,
                args,
            } if args.len() == 2 => {
                if let Some(var) = self.unassigned_prime(env, &s1, args[0]) {
                    let v = self.eval_in(env, &st, args[1])?;
                    let mut b = s1;
                    b[var] = Some(v);
                    return Ok(vec![b]);
                }
                self.guard(env, &st, s1, e)
            }
            Expr::Builtin {
                op: BuiltinOp::In,
                args,
            } if args.len() == 2 => {
                if let Some(var) = self.unassigned_prime(env, &s1, args[0]) {
                    let set = self.known(env, &st, args[1], "the set a variable is drawn from")?;
                    let mut out = Vec::new();
                    for x in self.elements(&set, e)?.iter() {
                        let mut b = s1.clone();
                        b[var] = Some(Abs::Known(x.clone()));
                        out.push(b);
                    }
                    return Ok(out);
                }
                self.guard(env, &st, s1, e)
            }
            Expr::Unchanged(a) => self.unchanged(env, s0, s1, *a, e),
            Expr::Quant {
                kind: QuantKind::Exists,
                bounds,
                body,
            } => {
                let mut out = Vec::new();
                let body = *body;
                self.for_each_binding(env, &st, bounds, e, &mut |this, env| {
                    out.extend(this.act(env, s0, s1.clone(), body)?);
                    Ok(true)
                })?;
                Ok(out)
            }
            Expr::If { cond, then, other } => {
                if self.decide(env, &st, *cond, "an IF test")? {
                    self.act(env, s0, s1, *then)
                } else {
                    self.act(env, s0, s1, *other)
                }
            }
            Expr::Case { arms, other } => {
                for arm in arms {
                    if self.decide(env, &st, arm.guard, "a CASE guard")? {
                        return self.act(env, s0, s1, arm.value);
                    }
                }
                match other {
                    Some(o) => self.act(env, s0, s1, *o),
                    None => Ok(Vec::new()),
                }
            }
            Expr::Label { body, .. } | Expr::Selected(body) => self.act(env, s0, s1, *body),
            Expr::Let { defs, body } => {
                let mut inner = env.clone();
                for &d in defs {
                    let def = ir.def(d);
                    if let DefScope::LetValue { slot, .. } = def.scope {
                        inner.bind(
                            slot.index(),
                            ASlot::Thunk(Arc::new(AThunk {
                                expr: def.body,
                                env: env.clone(),
                                st: st.clone(),
                                value: OnceLock::new(),
                            })),
                        );
                    }
                }
                self.act(&mut inner, s0, s1, *body)
            }
            Expr::Def(d) => {
                let d = self.core.redirect(*d);
                let def = ir.def(d);
                if def.params.is_empty() && def.std.is_none() {
                    let mut callee = self.callee_env(env, &st, d, None, &[], e)?;
                    return self.act(&mut callee, s0, s1, def.body);
                }
                self.guard(env, &st, s1, e)
            }
            Expr::Apply {
                callee: OpRef::Def(d),
                args,
            } => {
                let d = self.core.redirect(*d);
                let def = ir.def(d);
                if def.std.is_none() {
                    let mut callee = self.callee_env(env, &st, d, None, args, e)?;
                    return self.act(&mut callee, s0, s1, def.body);
                }
                self.guard(env, &st, s1, e)
            }
            Expr::Subst { bindings, body } => {
                let outer = env.clone();
                let mut inner = env.clone();
                for b in bindings {
                    let s = match &b.value {
                        Arg::Expr { expr, .. } => ASlot::Thunk(Arc::new(AThunk {
                            expr: *expr,
                            env: outer.clone(),
                            st: st.clone(),
                            value: OnceLock::new(),
                        })),
                        Arg::Op { .. } => {
                            return Err(Fail::Unsupported {
                                expr: e,
                                what: "an operator substitution",
                            });
                        }
                    };
                    inner.dynamic.subst.push((b.decl, s));
                }
                self.act(&mut inner, s0, s1, *body)
            }
            _ => self.guard(env, &st, s1, e),
        }
    }

    /// A conjunct that assigns nothing: keeps the branch if it holds.
    fn guard(&self, env: &mut AEnv, st: &ASt, s1: Branch, e: ExprId) -> R<Vec<Branch>> {
        Ok(if self.decide(env, st, e, "an action's guard")? {
            vec![s1]
        } else {
            Vec::new()
        })
    }

    /// The variable `e` primes, if `e` is `x'` and `x` is not yet assigned.
    fn unassigned_prime(&self, env: &AEnv, s1: &Branch, e: ExprId) -> Option<usize> {
        let ir = &self.core.ir;
        let var = match &ir.node(e).expr {
            Expr::Var { var, primed: true } => var.index(),
            Expr::Prime(a) => match &ir.node(*a).expr {
                Expr::Var { var, primed: false } => var.index(),
                Expr::SubstRef {
                    decl,
                    primed: false,
                } => {
                    if env.dynamic.subst.iter().any(|(d, _)| d == decl) {
                        return None;
                    }
                    ir.decl(*decl).var?.index()
                }
                _ => return None,
            },
            Expr::SubstRef { decl, primed: true } => {
                if env.dynamic.subst.iter().any(|(d, _)| d == decl)
                    || env.dynamic.base.lookup(*decl).is_some()
                {
                    return None;
                }
                ir.decl(*decl).var?.index()
            }
            _ => return None,
        };
        s1.get(var).is_some_and(Option::is_none).then_some(var)
    }

    /// `UNCHANGED a`: assigns each unassigned variable of `a` its value.
    fn unchanged(
        &self,
        env: &mut AEnv,
        s0: &Masked,
        s1: Branch,
        a: ExprId,
        e: ExprId,
    ) -> R<Vec<Branch>> {
        let ir = self.core.ir.clone();
        let mut vars = Vec::new();
        if !self.unchanged_vars(&ir, a, &mut vars) {
            let st = ASt {
                s0: Some(s0.clone()),
                s1: Some(s1.clone().into()),
                primed: false,
            };
            return self.guard(env, &st, s1, e);
        }
        let mut b = s1;
        for var in vars {
            match &b[var] {
                None => b[var].clone_from(&s0[var]),
                Some(v) => {
                    let old = s0[var].clone().ok_or(Fail::Unsupported {
                        expr: e,
                        what: "a variable without a value",
                    })?;
                    match self.equal(v, &old)? {
                        Some(true) => {}
                        Some(false) => return Ok(Vec::new()),
                        None => {
                            return Err(Fail::Undecided {
                                expr: e,
                                what: "UNCHANGED",
                            });
                        }
                    }
                }
            }
        }
        Ok(vec![b])
    }

    fn unchanged_vars(&self, ir: &dive_ir::Ir, a: ExprId, out: &mut Vec<usize>) -> bool {
        match &ir.node(a).expr {
            Expr::Var { var, primed: false } => {
                out.push(var.index());
                true
            }
            Expr::Tuple(items) => items.iter().all(|i| self.unchanged_vars(ir, *i, out)),
            Expr::Def(d) => {
                let d = self.core.redirect(*d);
                let def = ir.def(d);
                def.params.is_empty() && def.std.is_none() && self.unchanged_vars(ir, def.body, out)
            }
            Expr::Label { body, .. } | Expr::Selected(body) => self.unchanged_vars(ir, *body, out),
            _ => false,
        }
    }
}

/// The first operand of a junction or a quantifier that depends on hidden
/// data, while no other operand has decided it.
#[derive(Default)]
struct Pending(Option<Fail>);

impl Pending {
    /// Whether the operand `r` decides the junction, whose deciding value is
    /// `decides`. An undecided operand is kept; any other failure fails the
    /// junction, as undecided if an operand before it was.
    fn decides(&mut self, r: R<bool>, decides: bool) -> R<bool> {
        match r {
            Ok(b) => Ok(b == decides),
            Err(f @ Fail::Undecided { .. }) => {
                self.0.get_or_insert(f);
                Ok(false)
            }
            Err(f) => Err(self.0.take().unwrap_or(f)),
        }
    }

    /// The junction's value when no operand decided it.
    fn finish(self, value: Abs) -> R<Abs> {
        match self.0 {
            Some(f) => Err(f),
            None => Ok(value),
        }
    }
}

/// The key of the `i`-th element of a tuple.
fn index_key(i: usize) -> Value {
    Value::Int(i64::try_from(i).map_or(i64::MAX, |i| i + 1))
}

/// A tuple when the keys are `1..n`.
fn tuple_shape(entries: &[(Value, Abs)]) -> Shape {
    if entries
        .iter()
        .enumerate()
        .all(|(i, (k, _))| *k == index_key(i))
    {
        Shape::Tuple
    } else {
        Shape::Function
    }
}

/// The set of `items`: known when every item is.
fn set_of(items: Vec<Abs>, ctx: Ctx) -> Result<Abs, EvalError> {
    if items.iter().all(Abs::is_known) {
        let known = items.into_iter().filter_map(|v| match v {
            Abs::Known(v) => Some(v),
            _ => None,
        });
        return Ok(Abs::Known(Value::set(known.collect(), ctx)?));
    }
    Ok(Term::op(TermOp::Set, items))
}

fn abs_slot(a: Abs) -> ASlot {
    match a {
        Abs::Known(v) => ASlot::Sv(Sv::Val(v)),
        other => ASlot::Abs(other),
    }
}

fn prime(st: &ASt) -> ASt {
    ASt {
        s0: st.s1.clone(),
        s1: None,
        primed: true,
    }
}
