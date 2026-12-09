//! Whether a scope can run an expression with a side effect later.
//!
//! A scope is *strict* when nothing it binds can: every entry is a fully
//! evaluated value ([`dive_value::Value::is_strict`]) or a lazy value whose
//! expression is built only from literals, variables, value constants and
//! standard or built-in operators that the model does not replace. The
//! check asks nothing of the effects analysis. Every match over an entry,
//! an expression or an operator names each case, so a new representation
//! does not compile until it is classified, and whatever is not recognised
//! counts as deferred.

use std::collections::HashSet;
use std::sync::Arc;

use dive_ir::{Arg, BuiltinOp, Expr, ExprId, OpRef, StdOp, StdSupport};

use crate::ConstBinding;
use crate::core::Core;
use crate::env::{Dyn, Env, Frame, SubstLink, Sv};

/// Whether nothing `env` binds can run an expression with a side effect.
pub(crate) fn scope_is_strict(core: &Core, env: &Env) -> bool {
    let mut seen = HashSet::new();
    let mut frames: Vec<&Arc<Frame>> = vec![&env.frame];
    let mut dynamics: Vec<&Dyn> = vec![&env.dynamic];
    loop {
        let mut entries: Vec<&Sv> = Vec::new();
        if let Some(frame) = frames.pop() {
            if !seen.insert(Arc::as_ptr(frame) as usize) {
                continue;
            }
            let Frame {
                def: _,
                depth: _,
                slots,
                parent,
            } = &**frame;
            entries.extend(slots.iter());
            frames.extend(parent);
        } else if let Some(dynamic) = dynamics.pop() {
            let Dyn {
                change_slot,
                subst,
                at,
                cut: _,
            } = dynamic;
            if change_slot.is_some() || at.as_ref().is_some_and(|at| !at.is_strict()) {
                return false;
            }
            let mut link = subst.as_deref();
            while let Some(SubstLink {
                decl: _,
                val,
                depth: _,
                next,
            }) = link
            {
                entries.push(val);
                link = next.as_deref();
            }
        } else {
            return true;
        }
        for entry in entries {
            match entry {
                Sv::Unset => {}
                Sv::Val(value) => {
                    if !value.is_strict() {
                        return false;
                    }
                }
                Sv::Thunk(thunk) => {
                    if !seen.insert(Arc::as_ptr(thunk) as usize) {
                        continue;
                    }
                    if !inert(core, thunk.expr) {
                        return false;
                    }
                    frames.push(&thunk.env.frame);
                    dynamics.push(&thunk.env.dynamic);
                }
                // A lazy function runs its body at each application, a
                // captured operator at each call, and an analysis binder
                // stands for a value this check never saw.
                Sv::Fcn(_) | Sv::Op(_) | Sv::AnalysisBound | Sv::AnalysisConstant => {
                    return false;
                }
            }
        }
    }
}

/// How one expression node counts towards [`inert`].
enum Node {
    /// It decides by itself.
    Is(bool),
    /// It is inert when its operands are.
    Operands,
}

/// Whether evaluating `root` can only compute a value from what its scope
/// binds: no definition, constant operator, operator parameter, instance
/// substitution or replaced operator is reached.
fn inert(core: &Core, root: ExprId) -> bool {
    let ir = &core.ir;
    let mut work = vec![root];
    let mut seen = HashSet::new();
    while let Some(e) = work.pop() {
        if !seen.insert(e) {
            continue;
        }
        let Some(node) = ir.nodes().get(e.index()) else {
            return false;
        };
        let class = match &node.expr {
            Expr::Bool(_)
            | Expr::Num(_)
            | Expr::Decimal { .. }
            | Expr::Str(_)
            | Expr::Var { .. }
            | Expr::Local(_)
            | Expr::ExceptAt => Node::Is(true),
            Expr::Const(c) => Node::Is(matches!(
                core.consts.get(c.index()),
                Some(Some(ConstBinding::Value(value))) if value.is_strict()
            )),
            Expr::Apply { callee, args } => {
                let operands = args.iter().all(|arg| match arg {
                    Arg::Expr { .. } => true,
                    Arg::Op { .. } => false,
                });
                if operands && callee_is_inert(core, callee) {
                    Node::Operands
                } else {
                    Node::Is(false)
                }
            }
            Expr::Builtin { op, .. } => {
                if builtin_is_inert(*op) {
                    Node::Operands
                } else {
                    Node::Is(false)
                }
            }
            Expr::Junction { .. }
            | Expr::Not(_)
            | Expr::Implies(..)
            | Expr::Equiv(..)
            | Expr::If { .. }
            | Expr::Case { .. }
            | Expr::Quant { .. }
            | Expr::SetFilter { .. }
            | Expr::SetMap { .. }
            | Expr::FcnCons { .. }
            | Expr::SetEnum(_)
            | Expr::Tuple(_)
            | Expr::Record(_)
            | Expr::RecordSet(_)
            | Expr::FcnSet { .. }
            | Expr::Cartesian(_)
            | Expr::FcnApply { .. }
            | Expr::RecordSelect { .. }
            | Expr::Except { .. }
            | Expr::Selected(_)
            | Expr::Label { .. }
            | Expr::Prime(_)
            | Expr::Unchanged(_) => Node::Operands,
            // A definition, an instance substitution, a `LET` (its
            // definitions are not operands), a recursive function and the
            // action and temporal operators are not classified as inert.
            Expr::Def(_)
            | Expr::SubstRef { .. }
            | Expr::RecFcn { .. }
            | Expr::Let { .. }
            | Expr::Subst { .. }
            | Expr::StepBox { .. }
            | Expr::StepAngle { .. }
            | Expr::Enabled(_)
            | Expr::Cdot(..)
            | Expr::Always(_)
            | Expr::Eventually(_)
            | Expr::LeadsTo(..)
            | Expr::WhilePlus(..)
            | Expr::Wf { .. }
            | Expr::Sf { .. }
            | Expr::TemporalQuant { .. }
            | Expr::Unbound(_)
            | Expr::Unevaluable(_) => Node::Is(false),
        };
        match class {
            Node::Is(true) => {}
            Node::Is(false) => return false,
            Node::Operands => node.expr.for_each_child(|child| work.push(child)),
        }
    }
    true
}

/// Whether applying `callee` runs only its own native code.
fn callee_is_inert(core: &Core, callee: &OpRef) -> bool {
    match callee {
        OpRef::Std(op) => std_is_inert(core, *op),
        OpRef::Builtin(op) => builtin_is_inert(*op),
        OpRef::Def(_) | OpRef::Param(_) | OpRef::Const(_) | OpRef::Subst(_) | OpRef::Unbound(_) => {
            false
        }
    }
}

/// A standard operator that computes a value and that the model leaves as
/// its module defines it.
fn std_is_inert(core: &Core, op: StdOp) -> bool {
    let native = match op.support() {
        StdSupport::Core | StdSupport::Extension => !op.impure(),
        StdSupport::Introspection | StdSupport::Io => false,
    };
    native
        && !core
            .redirects
            .keys()
            .chain(core.def_values.keys())
            .any(|d| {
                core.ir
                    .defs()
                    .get(d.index())
                    .is_none_or(|d| d.std == Some(op))
            })
}

fn builtin_is_inert(op: BuiltinOp) -> bool {
    match op {
        BuiltinOp::Eq
        | BuiltinOp::Neq
        | BuiltinOp::In
        | BuiltinOp::NotIn
        | BuiltinOp::Subseteq
        | BuiltinOp::Cup
        | BuiltinOp::Cap
        | BuiltinOp::SetMinus
        | BuiltinOp::PowerSet
        | BuiltinOp::BigUnion
        | BuiltinOp::Domain
        | BuiltinOp::Times
        | BuiltinOp::Boolean
        | BuiltinOp::String
        | BuiltinOp::Not
        | BuiltinOp::And
        | BuiltinOp::Or
        | BuiltinOp::Implies
        | BuiltinOp::Equiv
        | BuiltinOp::Prime
        | BuiltinOp::Unchanged => true,
        BuiltinOp::Enabled
        | BuiltinOp::Cdot
        | BuiltinOp::Always
        | BuiltinOp::Eventually
        | BuiltinOp::LeadsTo
        | BuiltinOp::WhilePlus => false,
    }
}
