//! Counterexample reconstruction.
//!
//! The search logs only `(parent, ordinal)` for each new state, in a
//! [`dive_store::predecessor::PredecessorLog`]. A trace is rebuilt by
//! replaying the recorded ordinals with the same generator: the initial
//! predicates are enumerated and the state at the root's ordinal is kept,
//! then each parent's actions are enumerated in order and the successor at
//! the recorded ordinal is kept, with the action that emitted it. The
//! replay runs with memoization off. A replayed state that differs from the
//! state the search expanded is an internal error, never a trace.

use std::sync::Arc;

use dive_core::memo::Memo;
use dive_core::plan::{Action, Code};
use dive_core::{Error, Handle, Machine, Opts, Plan, Sink, Store};
use dive_store::trace::TraceStep;

/// One state of a reconstructed behavior.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TraceState {
    /// The index of the next-state action (in [`Plan::next`]) that
    /// produced it; `None` for an initial state.
    pub action: Option<usize>,
    /// The state's values, as persistent handles of the run's store; empty
    /// handles are unassigned variables.
    pub values: Vec<Handle>,
    /// What the random operators drew, in order, while the generator ran
    /// from the start of the step up to this state's emission: hints for
    /// the independent validator, which checks each against its own
    /// evaluation. Empty for a plan that does not draw.
    pub draws: Vec<Handle>,
}

/// One captured emission.
struct Captured {
    action: usize,
    /// The reported row.
    values: Vec<Handle>,
    /// The actual construction-view row, when it differs.
    views: Vec<Handle>,
    /// The step's draws up to the emission.
    draws: Vec<Handle>,
}

/// Which emission a replay keeps.
#[derive(Clone, Copy)]
enum Want<'a> {
    /// The one at this ordinal.
    Ordinal(u32),
    /// The first with these values, from this action when one is named:
    /// the unlogged last state of a counterexample.
    State(Option<usize>, &'a [Handle]),
    /// Any: the expansion of a deadlocked state emits none, so the whole
    /// of it runs and its draws are logged.
    Any,
}

/// Captures one emission.
struct Capture<'a> {
    want: Want<'a>,
    seen: u32,
    action: usize,
    got: Option<Captured>,
}

/// What one generator run produced: the kept emission, and the length of
/// the draw log after each action that ran to its end.
type Ran = (Option<Captured>, Vec<usize>);

impl Sink for Capture<'_> {
    fn emit(&mut self, m: &mut Machine, _code: &Code) -> Result<(), Error> {
        let found = match self.want {
            Want::Ordinal(want) => self.seen == want,
            Want::State(action, values) => {
                action.is_none_or(|action| action == self.action)
                    && values.len() == m.s1.len()
                    && values
                        .iter()
                        .zip(&m.s1)
                        .all(|(&a, &b)| a.is_empty() == b.is_empty() && m.heap.eq(a, b))
            }
            Want::Any => true,
        };
        if found {
            let mut values = Vec::with_capacity(m.s1.len());
            for &h in &m.s1 {
                values.push(if h.is_empty() { h } else { m.heap.intern(h)? });
            }
            self.got = Some(Captured {
                action: self.action,
                values,
                views: Vec::new(),
                draws: m.random_log.clone().unwrap_or_default(),
            });
            return Err(Error::stop());
        }
        self.seen += 1;
        Ok(())
    }
}

fn run(m: &mut Machine, code: &Code, actions: &[Action], want: Want<'_>) -> Result<Ran, Error> {
    // A drawing plan logs the step's draws for the trace document.
    m.random_log = m.draw.is_some().then(Vec::new);
    let mut sink = Capture {
        want,
        seen: 0,
        action: 0,
        got: None,
    };
    let mut ends = Vec::with_capacity(actions.len());
    for (i, a) in actions.iter().enumerate() {
        sink.action = i;
        let old = m.enter(a.frame);
        for &(slot, v) in &a.preset {
            if let Some(x) = m.frame.get_mut(m.base + slot as usize) {
                *x = v;
            }
        }
        let r = m.run_action(code, a.g, &mut sink);
        m.leave(old);
        match r {
            Ok(()) => ends.push(m.random_log.as_ref().map_or(0, Vec::len)),
            Err(e) if e.kind() == dive_core::ErrorKind::Stop && !m.heap.work_interrupted() => break,
            Err(e) => return Err(e),
        }
    }
    m.heap.reset();
    Ok((sink.got, ends))
}

/// A machine for replay: memoization off.
fn machine(plan: &Plan, store: &Arc<Store>, opts: Opts, warn: bool) -> Machine {
    let keys: Vec<usize> = plan
        .code
        .sites
        .iter()
        .map(dive_core::plan::MemoSite::key_len)
        .collect();
    let opts = Opts {
        memo: false,
        ..opts
    };
    let mut m = Machine::new(Arc::clone(store), plan.vars.len(), opts, Memo::new(&keys));
    m.warn = warn;
    m
}

/// Runs the generator of one step: `Init` without a source, else `Next`
/// from `source` at depth `depth`. `identity` is the source's reported row,
/// the key of its random stream.
fn step(
    m: &mut Machine,
    plan: &Plan,
    source: Option<(&[Handle], &[Handle])>,
    depth: usize,
    want: Want<'_>,
) -> Result<Ran, Error> {
    if let Some((source, identity)) = source {
        m.s0.copy_from_slice(source);
        crate::start_stream(m, plan, Some(identity))?;
        // The predecessor's level (initial states are level 1).
        m.level = i64::try_from(depth).unwrap_or(i64::MAX);
        run(m, &plan.code, &plan.next, want)
    } else {
        crate::start_stream(m, plan, None)?;
        m.level = 0;
        run(m, &plan.code, &plan.init, want)
    }
}

/// Replays `path` (root first) and returns its states.
///
/// # Errors
/// An internal error when the replay does not reach a recorded ordinal, or
/// an evaluation error the replay raised.
pub fn replay(
    plan: &Plan,
    store: &Arc<Store>,
    opts: Opts,
    warn: bool,
    path: &[TraceStep],
) -> Result<Vec<TraceState>, Error> {
    Replay {
        plan,
        store,
        opts,
        warn,
        cancel: &|| false,
        control: None,
    }
    .replay(path)
}

pub(super) struct Replay<'a> {
    pub(super) plan: &'a Plan,
    pub(super) store: &'a Arc<Store>,
    pub(super) opts: Opts,
    pub(super) warn: bool,
    pub(super) cancel: &'a dyn Fn() -> bool,
    pub(super) control: Option<&'a Arc<dyn dive_core::eval::WorkControl>>,
}

impl Replay<'_> {
    pub(super) fn checkpoint(&self) -> Result<(), Error> {
        if (self.cancel)() {
            return Err(Error::stop());
        }
        Ok(())
    }

    fn machine(&self) -> Machine {
        let mut machine = machine(self.plan, self.store, self.opts, self.warn);
        machine.set_work_control(self.control.cloned());
        machine
    }

    pub(super) fn replay(&self, path: &[TraceStep]) -> Result<Vec<TraceState>, Error> {
        self.checkpoint()?;
        let mut m = self.machine();
        let mut out: Vec<TraceState> = Vec::with_capacity(path.len());
        let mut source_views = Vec::new();
        for at in path {
            self.checkpoint()?;
            let source = out.last().map(|prev| {
                let row = if source_views.is_empty() {
                    &prev.values[..]
                } else {
                    &source_views[..]
                };
                (row, &prev.values[..])
            });
            let (got, _) = step(
                &mut m,
                self.plan,
                source,
                out.len(),
                Want::Ordinal(at.ordinal),
            )?;
            let Some(got) = got else {
                return Err(Error::internal(format!(
                    "trace replay did not reach ordinal {} of state {}",
                    at.ordinal, at.id
                )));
            };
            source_views = got.views;
            out.push(TraceState {
                action: (!out.is_empty()).then_some(got.action),
                values: got.values,
                draws: got.draws,
            });
        }
        Ok(out)
    }

    /// The draws of the unlogged last state of a counterexample.
    pub(super) fn last_draws(
        &self,
        before: &[TraceState],
        action: Option<usize>,
        values: &[Handle],
    ) -> Result<Vec<Handle>, Error> {
        if !self.plan.effects.draws {
            return Ok(Vec::new());
        }
        self.checkpoint()?;
        let mut m = self.machine();
        let source = before
            .last()
            .map(|prev| (&prev.values[..], &prev.values[..]));
        // An initial state carries no action index.
        let action = action.filter(|_| source.is_some());
        step(
            &mut m,
            self.plan,
            source,
            before.len(),
            Want::State(action, values),
        )?
        .0
        .map(|got| got.draws)
        .ok_or_else(|| {
            Error::internal("trace replay did not regenerate the last state of a drawing plan")
        })
    }

    /// The draws of the deadlocking expansion in action order.
    pub(super) fn expansion_draws(&self, states: &[TraceState]) -> Result<Vec<Vec<Handle>>, Error> {
        let Some(last) = states.last().filter(|_| self.plan.effects.draws) else {
            return Ok(Vec::new());
        };
        self.checkpoint()?;
        let mut m = self.machine();
        let source = Some((&last.values[..], &last.values[..]));
        let (got, ends) = step(&mut m, self.plan, source, states.len(), Want::Any)?;
        if got.is_some() {
            return Err(Error::internal(
                "trace replay generated a successor of a deadlocked state",
            ));
        }
        let log = m.random_log.take().unwrap_or_default();
        if log.is_empty() {
            return Ok(Vec::new());
        }
        let mut from = 0;
        Ok(ends
            .into_iter()
            .map(|end| {
                let action = log.get(from..end).unwrap_or_default().to_vec();
                from = end;
                action
            })
            .collect())
    }
}
