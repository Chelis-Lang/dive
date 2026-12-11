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
    /// Under [`Last::Seen`]: an invariant is false where TLC checks it on
    /// the last state, which is new at its level, excluded on its step, or
    /// was first recorded at a level where an invariant is false.
    Unseen,
}

/// What the ending claims TLC did with the trace's last state, which decides
/// the level it must have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Last {
    /// TLC expanded it (a deadlock or a `Next` error), so it was first
    /// discovered at its position's level.
    Expanded,
    /// TLC checked an invariant on it as a generated successor. TLC checks
    /// only a state its fingerprint set did not hold: one first discovered
    /// at its position's level, or one the constraints exclude there, which
    /// TLC never records.
    Checked,
    /// TLC checked an action property on the step into it. That reads the
    /// source's level, whether or not the state is new, so only the earlier
    /// states need their levels.
    Successor,
    /// As [`Last::Successor`], and TLC skipped the invariants on it: its
    /// step stays inside the constraints, it was recorded at a lower level,
    /// and every invariant holds on it at that level.
    Seen,
}

/// Regenerates TLC's breadth-first search through level `states.len()` and
/// compares each state's discovery level with its position; `last` says
/// what the last state needs ([`Last`]).
///
/// # Errors
/// An interruption, resource limit or internal evaluator error. Ordinary
/// evaluation errors and refusals give [`Levels::Unproven`].
pub(crate) fn prove(
    model: &Model,
    host: &TraceHost,
    states: &[State],
    last: Last,
    control: Option<&dyn HostControl>,
) -> Result<Levels, EvalError> {
    let (states, last_excluded) = match last {
        Last::Expanded | Last::Seen => (states, false),
        Last::Checked => (states, true),
        Last::Successor => (&states[..states.len().saturating_sub(1)], false),
    };
    let seen_last = last == Last::Seen;
    let (inits, next) = match actions(model) {
        Ok(Ok(actions)) => actions,
        Ok(Err(why)) => return Ok(Levels::Unproven(why.to_owned())),
        Err(error) => return failed(error),
    };
    let Some(last) = states.len().checked_sub(1) else {
        return Ok(Levels::Proven);
    };
    let poll = || control.map_or(Ok(()), |c| c.check().map_err(EvalError::interrupted));
    let mut search = Search {
        model,
        host,
        seen: HashMap::new(),
        poll: &poll,
        excluded_last: false,
    };
    // Init is generated at startup level 0; its states are checked at level 1.
    host.set_replay_level(0);
    host.startup.store(true, Ordering::Relaxed);
    let generated = generate(&poll, |sink| model.evaluator.init_states(&inits, sink));
    host.startup.store(false, Ordering::Relaxed);
    let generated = match generated? {
        Ok(generated) => generated,
        Err(why) => return Ok(Levels::Unproven(why)),
    };
    let mut frontier = Vec::new();
    for state in generated {
        let at_last = last == 0 && state == states[0];
        match search.admit(state, None, 1, at_last, false)? {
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
            _ if k == last && last_excluded && search.excluded_last => {}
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
        if level == last {
            // Every state at `last` or below is known, so the last state is
            // first reached at `last + 1` exactly when its own step admits
            // it there (another source's admission is at the same level, and
            // a state constraint reads only the state and level). The trace
            // replay checks that the step is a `Next` step. Expanding the
            // rest of this frontier would cost its whole width again.
            let (source, state) = (&states[last - 1], &states[last]);
            poll()?;
            match search.admit(state.clone(), Some(source), level + 1, true, true)? {
                Admit::Unproven(why) => return Ok(Levels::Unproven(why)),
                Admit::Seen if seen_last => {
                    // TLC checked every invariant where it first recorded
                    // the state, at that level; they must have held there.
                    let at = St::state(state.clone());
                    if let Some(&found) = search.seen.get(state) {
                        host.set_replay_level(found);
                    }
                    for inv in &model.invariants {
                        match search.truth(inv, &at)? {
                            Ok(true) => {}
                            Ok(false) => return Ok(Levels::Unseen),
                            Err(why) => return Ok(Levels::Unproven(why)),
                        }
                    }
                    return Ok(Levels::Proven);
                }
                _ if seen_last => return Ok(Levels::Unseen),
                _ => {}
            }
            continue;
        }
        let mut reached = Vec::new();
        for source in &frontier {
            poll()?;
            host.set_replay_level(level);
            let generated = generate(&poll, |sink| {
                model.evaluator.next_states(&next, source, 0, sink)
            });
            let successors = match generated? {
                Ok(successors) => successors,
                Err(why) => return Ok(Levels::Unproven(why)),
            };
            for successor in successors {
                match search.admit(successor, Some(source), level + 1, false, false)? {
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

/// The complete states one generator call emits, or why they cannot be
/// used. The call stops once it emits more than [`STATE_LIMIT`] states, so
/// the search never holds many more states than its bound.
fn generate(
    poll: &dyn Fn() -> Result<(), EvalError>,
    run: impl FnOnce(
        &mut dyn FnMut(&dive_eval::next::Successor<'_>) -> Flow,
    ) -> Result<dive_eval::next::Outcome, dive_eval::next::NextError>,
) -> Result<Result<Vec<State>, String>, EvalError> {
    let mut states = Vec::new();
    let mut refused = None;
    let outcome = run(&mut |c| {
        if poll().is_err() {
            return Flow::Stop;
        }
        if !c.complete() {
            refused = Some("a generated state does not assign every variable".to_owned());
            return Flow::Stop;
        }
        if states.len() >= STATE_LIMIT {
            refused = Some(format!(
                "one expansion generates more than {STATE_LIMIT} states"
            ));
            return Flow::Stop;
        }
        states.push(c.state.iter().cloned().collect::<State>());
        Flow::Continue
    });
    poll()?;
    if let Some(why) = refused {
        return Ok(Err(why));
    }
    if let Err(failure) = outcome {
        return passed_on(failure.error).map(|why| Err(format!("the search fails: {why}")));
    }
    Ok(Ok(states))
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
        // Registers are live keys too. Replay serves them from start-up,
        // and refuses a live counter, which ends the search unproven.
        !model.evaluator.scope_has_effects(&init.pred.scope)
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
    /// The constraints excluded the trace's last state at its level.
    excluded_last: bool,
}

impl Search<'_> {
    /// TLC's `isInModel` and `isInActions`, then the fingerprint set: a
    /// generated state is recorded at `level` when the constraints admit it
    /// and it is new. Constraints read the state's level, action
    /// constraints the source's. `last` marks the trace's last state at its
    /// position's level, and `last_step` the trace's own step to it.
    fn admit(
        &mut self,
        state: State,
        source: Option<&State>,
        level: usize,
        last: bool,
        last_step: bool,
    ) -> Result<Admit, EvalError> {
        (self.poll)()?;
        let here = St::state(state.clone());
        self.host.set_replay_level(level);
        for c in &self.model.constraints {
            match self.truth(c, &here)? {
                Ok(true) => {}
                Ok(false) => {
                    self.excluded_last |= last;
                    return Ok(Admit::Excluded);
                }
                Err(why) => return Ok(Admit::Unproven(why)),
            }
        }
        if let Some(source) = source {
            let step = St::action(source.clone(), state.clone());
            self.host.set_replay_level(level - 1);
            for c in &self.model.action_constraints {
                match self.truth(c, &step)? {
                    Ok(true) => {}
                    Ok(false) => {
                        self.excluded_last |= last_step;
                        return Ok(Admit::Excluded);
                    }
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
                "{} is not a boolean on a searched state: {}",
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
