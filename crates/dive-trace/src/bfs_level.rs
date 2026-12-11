//! The BFS discovery level of a trace's states, regenerated independently.
//!
//! `TLCGet("level")` is the level at which TLC's breadth-first search first
//! discovered the state being expanded: an initial state is at level 1, and
//! a state first generated from one at level `d` is at level `d + 1`. TLC's
//! counterexample follows predecessor pointers, so its state `k` (numbered
//! from 0) is at level `k + 1`. A trace supplied as data can be longer than
//! the shortest path to its states, so a check that reads the level cannot
//! take the position as the level. [`prove`] regenerates the search, with
//! the shared evaluator's successor generator and TLC's `CONSTRAINT` and
//! `ACTION_CONSTRAINT` filtering, through the trace's last level, and
//! compares each state's discovery level with its position.
//!
//! The search is bounded by [`STATE_LIMIT`]. It declines `VIEW`, `SYMMETRY`,
//! effects (printing, random draws, registers) and strings created at run
//! time, which make discovery depend on more than the states.

use std::collections::HashMap;

use dive_eval::{ErrorClass, EvalError, HostControl, St};
use dive_eval::next::Flow;
use dive_model::{Model, Named};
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
    /// (`None`) at no level up to the trace's last one.
    Mismatch {
        /// The trace state.
        state: usize,
        /// Its discovery level, if it is at most the trace's length.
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
    if let Some(why) = declined(model) {
        return Ok(Levels::Unproven(why.to_owned()));
    }
    let poll = || control.map_or(Ok(()), |c| c.check().map_err(EvalError::interrupted));
    let mut search = Search {
        model,
        host,
        seen: HashMap::new(),
        poll: &poll,
    };
    // Init is generated at startup level 0; its states are checked at level 1.
    host.set_replay_level(0);
    let mut generated = Vec::new();
    let outcome = model.evaluator.init_states(&model.init_actions, &mut |c| {
        if poll().is_err() {
            return Flow::Stop;
        }
        generated.push(c.complete().then(|| c.state.iter().cloned().collect::<State>()));
        Flow::Continue
    });
    poll()?;
    if let Err(failure) = outcome {
        return search.failed(failure.error);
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
        let mut next = Vec::new();
        for source in &frontier {
            poll()?;
            let mut ordinal = 0u64;
            for action in &model.actions {
                host.set_replay_level(level);
                let mut successors = Vec::new();
                let outcome = model.evaluator.next_states(action, source, ordinal, &mut |c| {
                    if poll().is_err() {
                        return Flow::Stop;
                    }
                    successors
                        .push(c.complete().then(|| c.state.iter().cloned().collect::<State>()));
                    Flow::Continue
                });
                poll()?;
                match outcome {
                    Ok(o) => ordinal = ordinal.saturating_add(o.emitted),
                    Err(failure) => return search.failed(failure.error),
                }
                for successor in successors {
                    let Some(successor) = successor else {
                        return Ok(Levels::Unproven(
                            "a successor does not assign every variable".into(),
                        ));
                    };
                    match search.admit(successor, Some(source), level + 1)? {
                        Admit::New(state) => next.push(state),
                        Admit::Seen | Admit::Excluded => {}
                        Admit::Unproven(why) => return Ok(Levels::Unproven(why)),
                    }
                }
            }
        }
        frontier = next;
    }
    Ok(Levels::Proven)
}

/// Why the search cannot be regenerated from the states alone, if it cannot.
fn declined(model: &Model) -> Option<&'static str> {
    let impure = |expr| {
        model
            .ir
            .node(expr)
            .effects
            .intersects(dive_ir::Effects::IMPURE.union(dive_ir::Effects::LIVE_TLCGET))
    };
    let filters = model.constraints.iter().chain(&model.action_constraints);
    if model.view.is_some() || model.symmetry.is_some() || model.symmetry_reduction.is_some() {
        Some("VIEW or SYMMETRY merges states")
    } else if model.has_runtime_names() {
        Some(crate::RUNTIME_NAMES_UNSUPPORTED)
    } else if model.actions.is_empty() || model.init_actions.is_empty() {
        Some("the successor generator's actions are unavailable")
    } else if model
        .init_actions
        .iter()
        .chain(&model.actions)
        .any(|a| impure(a.expr()) || model.evaluator.action_shares_side_effects(a))
        || filters.clone().any(|c| impure(c.pred.expr))
        || filters.clone().any(|c| model.evaluator.scope_has_effects(&c.pred.scope))
    {
        Some("the search has effects")
    } else {
        None
    }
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

    fn failed(&self, error: EvalError) -> Result<Levels, EvalError> {
        passed_on(error).map(|why| Levels::Unproven(format!("the search fails: {why}")))
    }
}

/// An ordinary error or refusal, described; any other is passed on.
fn passed_on(error: EvalError) -> Result<String, EvalError> {
    match error.class() {
        ErrorClass::Eval | ErrorClass::Unsupported => Ok(error.to_string()),
        _ => Err(error),
    }
}
