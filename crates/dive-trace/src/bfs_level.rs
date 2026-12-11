//! The BFS discovery level of a trace's states, regenerated independently.
//!
//! `TLCGet("level")` is the level at which TLC's breadth-first search first
//! discovered the state being expanded: an initial state is at level 1, and
//! a state first generated from one at level `d` is at level `d + 1`. TLC's
//! counterexample follows predecessor pointers, so its state `k` (numbered
//! from 0) is at level `k + 1`. A trace supplied as data can be longer than
//! the shortest path to its states, so a check that reads the level cannot
//! take the position as the level. [`prove`] regenerates the search through
//! the trace's last level, with the shared evaluator's successor generator
//! and TLC's `CONSTRAINT` and `ACTION_CONSTRAINT` filtering, and compares
//! each state's discovery level with its position.
//!
//! A level is a set, so the order in which the search generates states does
//! not matter: the search expands the unsplit initial predicates and
//! next-state relation, never the checker's actions or store. It is bounded
//! by [`STATE_LIMIT`] and declines `VIEW`, `SYMMETRY`, configuration
//! substitutions, effects (printing, random draws, registers) and strings
//! created at run time, which make discovery depend on more than the states.
//! The one effect admitted is Init reading registers that start-up wrote.

use std::collections::HashMap;
use std::sync::atomic::Ordering;

use dive_eval::next::{Action, Flow};
use dive_eval::{ErrorClass, EvalError, HostControl, St};
use dive_ir::actions::ActionName;
use dive_model::{Model, Named, Pred};
use dive_value::Value;

use crate::State;
use crate::validate::TraceHost;

/// The most distinct states the regenerated search may discover.
pub(crate) const STATE_LIMIT: usize = 100_000;

/// What the regenerated search shows about the trace's levels.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Levels {
    /// Every state `k` of the trace is first discovered at level `k + 1`.
    Proven,
    /// State `state` (numbered from 0) is first discovered at `level`, or
    /// (`None`) at no level up to its position's.
    Mismatch {
        /// The trace state.
        state: usize,
        /// Its discovery level, if it is at most its position's.
        level: Option<usize>,
    },
    /// The search could not be regenerated, and why.
    Unproven(String),
}

/// Regenerates TLC's breadth-first search through level `states.len()` and
/// compares each state's discovery level with its position.
///
/// # Errors
/// An interruption, resource limit or internal evaluator error. Ordinary
/// evaluation errors and refusals give [`Levels::Unproven`].
pub(crate) fn prove(
    model: &Model,
    host: &TraceHost,
    states: &[State],
    control: Option<&dyn HostControl>,
) -> Result<Levels, EvalError> {
    let (inits, next) = match actions(model) {
        Ok(Ok(actions)) => actions,
        Ok(Err(why)) => return Ok(Levels::Unproven(why.to_owned())),
        Err(error) => return failed(error),
    };
    let poll = || control.map_or(Ok(()), |c| c.check().map_err(EvalError::interrupted));
    let mut search = Search {
        model,
        host,
        seen: HashMap::new(),
        poll: &poll,
    };
    // Init is generated at startup level 0; its states are checked at level 1.
    host.set_replay_level(0);
    host.startup.store(true, Ordering::Relaxed);
    let mut generated = Vec::new();
    let outcome = model.evaluator.init_states(&inits, &mut |c| {
        if poll().is_err() {
            return Flow::Stop;
        }
        generated.push(
            c.complete()
                .then(|| c.state.iter().cloned().collect::<State>()),
        );
        Flow::Continue
    });
    host.startup.store(false, Ordering::Relaxed);
    poll()?;
    if let Err(failure) = outcome {
        return failed(failure.error);
    }
    let mut frontier = Vec::new();
    for state in generated {
        let Some(state) = state else {
            return Ok(Levels::Unproven(
                "an initial state does not assign every variable".into(),
            ));
        };
        match search.admit(state, None, 1)? {
            Admit::New(state) => frontier.push(state),
            Admit::Seen | Admit::Excluded => {}
            Admit::Unproven(why) => return Ok(Levels::Unproven(why)),
        }
    }
    for level in 1..=states.len() {
        // Every state at `level` or below is now known.
        let k = level - 1;
        match search.seen.get(&states[k]) {
            Some(&found) if found == level => {}
            found => {
                return Ok(Levels::Mismatch {
                    state: k,
                    level: found.copied(),
                });
            }
        }
        if level == states.len() {
            break;
        }
        let mut reached = Vec::new();
        for source in &frontier {
            poll()?;
            host.set_replay_level(level);
            let mut successors = Vec::new();
            let outcome = model.evaluator.next_states(&next, source, 0, &mut |c| {
                if poll().is_err() {
                    return Flow::Stop;
                }
                successors.push(
                    c.complete()
                        .then(|| c.state.iter().cloned().collect::<State>()),
                );
                Flow::Continue
            });
            poll()?;
            if let Err(failure) = outcome {
                return failed(failure.error);
            }
            for successor in successors {
                let Some(successor) = successor else {
                    return Ok(Levels::Unproven(
                        "a successor does not assign every variable".into(),
                    ));
                };
                match search.admit(successor, Some(source), level + 1)? {
                    Admit::New(state) => reached.push(state),
                    Admit::Seen | Admit::Excluded => {}
                    Admit::Unproven(why) => return Ok(Levels::Unproven(why)),
                }
            }
        }
        frontier = reached;
    }
    Ok(Levels::Proven)
}

/// The initial predicates and the next-state relation as generator actions,
/// or why the search cannot be regenerated from the states alone.
fn actions(model: &Model) -> Result<Result<(Vec<Action>, Action), &'static str>, EvalError> {
    let effects = |pred: &Pred| {
        model
            .ir
            .node(pred.expr)
            .effects
            .intersects(dive_ir::Effects::IMPURE.union(dive_ir::Effects::LIVE_TLCGET))
            || model.evaluator.scope_has_effects(&pred.scope)
    };
    let Some(next) = &model.next else {
        return Ok(Err("the model has no next-state relation"));
    };
    if model.view.is_some() || model.symmetry.is_some() || model.symmetry_reduction.is_some() {
        return Ok(Err("VIEW or SYMMETRY merges states"));
    }
    if model.has_runtime_names() {
        return Ok(Err(crate::RUNTIME_NAMES_UNSUPPORTED));
    }
    let redirected = (0..model.ir.defs().len()).any(|index| {
        u32::try_from(index).map_or(true, |index| {
            let id = dive_ir::DefId(index);
            model.evaluator.redirected(id) != id
        })
    });
    if redirected {
        return Ok(Err("a configuration substitution (<-)"));
    }
    // Init may read the registers the start-up `ASSUME`s wrote, which
    // replay serves with start-up authority, as it does for the first state.
    let startup_reads = model.init.iter().all(|init| {
        !model
            .ir
            .node(init.pred.expr)
            .effects
            .intersects(dive_ir::Effects::LIVE_TLCGET)
            && !model.evaluator.scope_has_effects(&init.pred.scope)
            && only_reads(&model.ir, init.pred.expr)
    });
    if model.init.iter().any(|init| effects(&init.pred)) && !startup_reads
        || effects(next)
        || model
            .constraints
            .iter()
            .chain(&model.action_constraints)
            .any(|c| effects(&c.pred))
    {
        return Ok(Err("the search has effects"));
    }
    let mut inits = Vec::new();
    for (index, init) in model.init.iter().enumerate() {
        inits.push(model.evaluator.predicate_in(
            &init.pred.scope,
            init.pred.expr,
            ActionName::Unnamed,
            index,
        )?);
    }
    let next =
        model
            .evaluator
            .predicate_in(&next.scope, next.expr, ActionName::Unnamed, inits.len())?;
    Ok(Ok((inits, next)))
}

/// Whether the only effect `root` can have, through the definitions it
/// uses, is `TLCGet`: a read that changes nothing, so generating Init again
/// gives the same states.
fn only_reads(ir: &dive_ir::Ir, root: dive_ir::ExprId) -> bool {
    use dive_ir::{Expr, OpRef, StdOp};
    let mut seen = vec![false; ir.nodes().len()];
    let mut pending = vec![root];
    while let Some(at) = pending.pop() {
        let Some(slot) = seen.get_mut(at.index()) else {
            return false;
        };
        if std::mem::replace(slot, true) {
            continue;
        }
        let node = ir.node(at);
        if !node.effects.intersects(dive_ir::Effects::IMPURE) {
            continue;
        }
        match &node.expr {
            Expr::Def(def) => pending.push(ir.def(*def).body),
            Expr::Let { defs, .. } => pending.extend(defs.iter().map(|d| ir.def(*d).body)),
            _ => {}
        }
        for op in node.expr.op_refs() {
            let std = match op {
                OpRef::Std(op) => Some(*op),
                OpRef::Def(def) => {
                    pending.push(ir.def(*def).body);
                    ir.def(*def).std
                }
                OpRef::Builtin(_) | OpRef::Unbound(_) => None,
                OpRef::Param(_) | OpRef::Const(_) | OpRef::Subst(_) => return false,
            };
            if std.is_some_and(|op| op.impure() && op != StdOp::TlcTLCGet) {
                return false;
            }
        }
        node.expr.for_each_child(|child| pending.push(child));
    }
    true
}

enum Admit {
    New(State),
    Seen,
    Excluded,
    Unproven(String),
}

struct Search<'a> {
    model: &'a Model,
    host: &'a TraceHost,
    seen: HashMap<State, usize>,
    poll: &'a dyn Fn() -> Result<(), EvalError>,
}

impl Search<'_> {
    /// TLC's `isInModel` and `isInActions`, then the fingerprint set: a
    /// generated state is recorded at `level` when the constraints admit it
    /// and it is new. Constraints read the state's level, action
    /// constraints the source's.
    fn admit(
        &mut self,
        state: State,
        source: Option<&State>,
        level: usize,
    ) -> Result<Admit, EvalError> {
        (self.poll)()?;
        let here = St::state(state.clone());
        self.host.set_replay_level(level);
        for c in &self.model.constraints {
            match self.truth(c, &here)? {
                Ok(true) => {}
                Ok(false) => return Ok(Admit::Excluded),
                Err(why) => return Ok(Admit::Unproven(why)),
            }
        }
        if let Some(source) = source {
            let step = St::action(source.clone(), state.clone());
            self.host.set_replay_level(level - 1);
            for c in &self.model.action_constraints {
                match self.truth(c, &step)? {
                    Ok(true) => {}
                    Ok(false) => return Ok(Admit::Excluded),
                    Err(why) => return Ok(Admit::Unproven(why)),
                }
            }
        }
        if self.seen.contains_key(&state) {
            return Ok(Admit::Seen);
        }
        if self.seen.len() >= STATE_LIMIT {
            return Ok(Admit::Unproven(format!(
                "the search reaches more than {STATE_LIMIT} distinct states"
            )));
        }
        self.seen.insert(state.clone(), level);
        Ok(Admit::New(state))
    }

    fn truth(&self, c: &Named, st: &St) -> Result<Result<bool, String>, EvalError> {
        match self.model.eval(&c.pred, st) {
            Ok(Value::Bool(b)) => Ok(Ok(b)),
            Ok(v) => Ok(Err(format!(
                "constraint {} is not a boolean on a searched state: {}",
                c.name,
                v.kind_name()
            ))),
            Err(e) => passed_on(e).map(Err),
        }
    }
}

fn failed(error: EvalError) -> Result<Levels, EvalError> {
    passed_on(error).map(|why| Levels::Unproven(format!("the search fails: {why}")))
}

/// An ordinary error or refusal, described; any other is passed on.
fn passed_on(error: EvalError) -> Result<String, EvalError> {
    match error.class() {
        ErrorClass::Eval | ErrorClass::Unsupported => Ok(error.to_string()),
        _ => Err(error),
    }
}
