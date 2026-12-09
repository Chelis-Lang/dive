//! Layered breadth-first search.
//!
//! A fresh search: one layer per depth, each checked for violations before
//! it is expanded, then exact counts over the admitted states. The row and
//! its key order are built here.
//!
//! Each layer expands the admitted part of the frontier, or every admitted
//! state reached so far when that diagram has strictly fewer nodes: the
//! successors of earlier layers are already reached, so both give the same
//! next frontier. Excluded emissions (states outside the `CONSTRAINT`) stay
//! in the layers for witnesses and are never expanded.
//!
//! Ported from `scripts/symbolic/engine.py` (`violations`, `image`, the
//! fresh path of `check`, `depth`, `failure`, `success`). Slice K6a fills
//! the search and its counts; witness decoding and the probe's layer events
//! are slice K6b's.

use crate::bdd::{Bdd, Manager};
use crate::dialect;
use crate::error::{Error, require};
use crate::model::{Complete, Cx, Parts};
use crate::partition;
use crate::pyjson::Json;
use crate::report::{Count, Ending, Row};
use crate::schedule;
use crate::witness::Trace;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "layered search";

/// Which set a layer expanded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    /// The admitted part of the new frontier.
    Frontier,
    /// Every admitted state reached so far, because its diagram is strictly
    /// smaller.
    Reached,
}

impl Source {
    /// The name the replay fixtures use: `frontier` or `reached`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Frontier => "frontier",
            Self::Reached => "reached",
        }
    }
}

/// One expansion of the layered search, as it begins.
#[derive(Clone, Copy, Debug)]
pub struct Expansion<'a> {
    /// The layer being expanded, counted from 1 for the initial states.
    pub depth: usize,
    /// The layer: the states first reached at this depth.
    pub frontier: &'a Bdd,
    /// Every state reached so far, the layer included.
    pub reached: &'a Bdd,
    /// The set chosen for expansion.
    pub source: Source,
    /// The nodes of the chosen set's diagram.
    pub source_nodes: usize,
}

/// How a layered search ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// A layer holds a violation.
    Violation {
        /// The layers up to and including the violating one.
        layers: Vec<Bdd>,
        /// The violating states of the last layer.
        target: Bdd,
        /// What they violate.
        ending: Ending,
    },
    /// The search closed without a violation. The model's
    /// [`complete`](crate::model::Model::complete) holds the result.
    Closed,
}

/// Every action of the model: the guard of each merged witness with its
/// effect's partitions, the Python engine's `self.actions`.
///
/// A model whose `effect_parts` are already built reads them; otherwise
/// [`partition::actions`] builds them.
///
/// # Errors
///
/// [`Error::Bug`] for an effect without partitions, or
/// [`partition::actions`]'s error.
pub fn actions(cx: &mut Cx<'_>) -> Result<Vec<(Bdd, Parts)>, Error> {
    let Some(parts) = &cx.model.effect_parts else {
        return partition::actions(cx);
    };
    cx.model
        .action_effects
        .iter()
        .map(|(guard, effect)| {
            parts
                .get(effect)
                .map(|parts| (guard.clone(), parts.clone()))
                .ok_or_else(|| Error::Bug("an effect without partitions".to_owned()))
        })
        .collect()
}

/// The violations among `states`, in report order: each invariant, then
/// deadlock. Each comes with the states that show it.
///
/// # Errors
///
/// [`Error::Grow`] when an admitted state emits a member outside a narrowed
/// field, the refusal `reachable source emits an assignment outside finite
/// layout`, or a stop.
pub fn violations(cx: &mut Cx<'_>, states: &Bdd) -> Result<Vec<(Ending, Bdd)>, Error> {
    scan(cx, states, false)
}

/// The first of [`violations`], computing no further: Python's
/// `next(self.violations(states), None)`.
///
/// # Errors
///
/// As [`violations`].
pub fn first_violation(cx: &mut Cx<'_>, states: &Bdd) -> Result<Option<(Ending, Bdd)>, Error> {
    Ok(scan(cx, states, true)?.into_iter().next())
}

/// The body of `violations`, a generator in Python: the admission checks
/// run first, then each violation as it is asked for.
fn scan(cx: &mut Cx<'_>, states: &Bdd, first: bool) -> Result<Vec<(Ending, Bdd)>, Error> {
    let constraint = cx.model.constraint.clone();
    let admitted = cx.manager.and(states, &constraint)?;
    let mut missing = Vec::new();
    for (coord, predicate) in cx.model.missing.iter() {
        let emitted = cx.manager.and(&admitted, predicate)?;
        if !cx.manager.is_false(&emitted) {
            missing.push(coord.clone());
        }
    }
    if !missing.is_empty() {
        return Err(Error::Grow(missing));
    }
    let invalid = cx.manager.and(&admitted, &cx.model.invalid_sources)?;
    require(
        cx.manager.is_false(&invalid),
        "reachable source emits an assignment outside finite layout",
    )?;

    let mut found = Vec::new();
    for (name, property) in &cx.model.properties {
        let bad = cx.manager.not(property)?;
        let shown = cx.manager.and(states, &bad)?;
        if !cx.manager.is_false(&shown) {
            found.push((Ending::Invariant { name: name.clone() }, bad));
            if first {
                return Ok(found);
            }
        }
    }
    if cx.model.doc.check_deadlock {
        let guards = actions(cx)?;
        let enabled = cx.manager.any(guards.iter().map(|(guard, _)| guard))?;
        let disabled = cx.manager.not(&enabled)?;
        let bad = cx.manager.and(&constraint, &disabled)?;
        let shown = cx.manager.and(states, &bad)?;
        if !cx.manager.is_false(&shown) {
            found.push((Ending::Deadlock, bad));
        }
    }
    Ok(found)
}

/// The image of `states` under one action: the guard, then each partition's
/// relation with its current bits quantified away and its next bits renamed
/// back, in order.
///
/// # Errors
///
/// A stop, or [`Error::Bug`] for an undeclared variable.
pub fn image(cx: &mut Cx<'_>, states: &Bdd, guard: &Bdd, parts: &Parts) -> Result<Bdd, Error> {
    let mut result = cx.manager.and(states, guard)?;
    for part in parts.iter() {
        let quantified = cx
            .manager
            .and_exists(&result, &part.relation, &part.quantify)?;
        result = cx.manager.rename(&quantified, &part.rename)?;
    }
    Ok(result)
}

/// The depth TLC reports for these layers: their number, less one when the
/// last holds only excluded emissions, and at least 1.
///
/// # Errors
///
/// A stop, or [`Error::Bug`] for no layers (`Init` is never empty).
pub fn depth(cx: &mut Cx<'_>, layers: &[Bdd]) -> Result<usize, Error> {
    let last = layers
        .last()
        .ok_or_else(|| Error::Bug("a search without layers".to_owned()))?;
    let admitted = cx.manager.and(last, &cx.model.constraint)?;
    let excluded = usize::from(cx.manager.is_false(&admitted));
    Ok((layers.len() - excluded).max(1))
}

/// Runs the layered search from the initial states. `observe` sees each
/// expansion before its images are taken.
///
/// On [`Outcome::Closed`] the model's `complete` holds every state reached,
/// the layers and the counts of the admitted states.
///
/// # Errors
///
/// A violation scan's error, a stop, or `observe`'s error.
pub fn layered(
    cx: &mut Cx<'_>,
    observe: &mut dyn FnMut(&Manager, &Expansion<'_>) -> Result<(), Error>,
) -> Result<Outcome, Error> {
    cx.model.complete = None;
    let constraint = cx.model.constraint.clone();
    let mut reached = cx.model.initial.clone();
    let mut frontier = reached.clone();
    let mut layers = Vec::new();
    while !cx.manager.is_false(&frontier) {
        layers.push(frontier.clone());
        if let Some((ending, bad)) = first_violation(cx, &frontier)? {
            let target = cx.manager.and(&frontier, &bad)?;
            return Ok(Outcome::Violation {
                layers,
                target,
                ending,
            });
        }
        let mut sources = cx.manager.and(&frontier, &constraint)?;
        let admitted = cx.manager.and(&reached, &constraint)?;
        let mut source = Source::Frontier;
        let mut source_nodes = cx.manager.dag_size(&sources)?;
        let admitted_nodes = cx.manager.dag_size(&admitted)?;
        if admitted_nodes < source_nodes {
            sources = admitted;
            source = Source::Reached;
            source_nodes = admitted_nodes;
        }
        observe(
            cx.manager,
            &Expansion {
                depth: layers.len(),
                frontier: &frontier,
                reached: &reached,
                source,
                source_nodes,
            },
        )?;
        let successors = schedule::forward(cx, &sources)?;
        let unseen = cx.manager.not(&reached)?;
        frontier = cx.manager.and(&successors, &unseen)?;
        reached = cx.manager.or(&reached, &frontier)?;
    }
    let admitted = cx.manager.and(&reached, &constraint)?;
    let symmetry = cx.model.symmetry;
    let initial_generated = cx.model.initial_generated.clone();
    let counts = dialect::counts(cx, &admitted, symmetry, &initial_generated)?;
    cx.model.complete = Some(Complete {
        reached,
        layers,
        counts,
    });
    Ok(Outcome::Closed)
}

/// The row of a counterexample and its candidate trace.
///
/// # Errors
///
/// The witness reconstruction's error.
pub fn failure(
    cx: &mut Cx<'_>,
    layers: &[Bdd],
    target: &Bdd,
    ending: &Ending,
    reused: bool,
) -> Result<(Row, Option<Trace>), Error> {
    let mut row = Row::new();
    row.insert("verdict", ending.verdict())
        .insert("depth", layers.len())
        .insert("ending", ending.to_json())
        .insert("reused", reused);
    let trace = dialect::witness(cx, layers, target, ending)?;
    Ok((row, Some(trace)))
}

/// The row of a search that found no violation, over the admitted
/// `reached` states.
///
/// # Errors
///
/// [`Error::Bug`] for a handle of another manager.
pub fn success(
    cx: &mut Cx<'_>,
    depth: usize,
    reached: &Bdd,
    distinct: Count,
    generated: Count,
    reused: bool,
) -> Result<Row, Error> {
    let nodes = cx.manager.dag_size(reached)?;
    let invariants: Vec<Json> = cx
        .model
        .properties
        .iter()
        .map(|(name, _)| Json::from(name.as_str()))
        .collect();
    let mut row = Row::new();
    row.insert("verdict", "success")
        .insert("distinct", distinct)
        .insert("generated", generated)
        .insert("depth", depth)
        .insert("reused", reused)
        .insert("reachable_bdd_nodes", nodes)
        .insert("invariants", Json::Array(invariants));
    Ok(row)
}

/// Checks the model from scratch: the row, and a counterexample candidate
/// when there is one.
///
/// # Errors
///
/// A violation scan's error, a stop, or the witness reconstruction's error.
pub fn step(cx: &mut Cx<'_>) -> Result<(Row, Option<Trace>), Error> {
    step_observed(cx, &mut |_, _| Ok(()))
}

/// [`step`], with `observe` seeing each expansion as [`layered`] does.
///
/// # Errors
///
/// As [`step`], or `observe`'s error.
pub fn step_observed(
    cx: &mut Cx<'_>,
    observe: &mut dyn FnMut(&Manager, &Expansion<'_>) -> Result<(), Error>,
) -> Result<(Row, Option<Trace>), Error> {
    // A probe sees the layers once the check returns, as the Python probe's
    // `check` reports them.
    match layered(cx, observe)? {
        Outcome::Violation {
            layers,
            target,
            ending,
        } => {
            let result = failure(cx, &layers, &target, &ending, false)?;
            crate::probe::search::layers(cx, &layers)?;
            Ok(result)
        }
        Outcome::Closed => {
            let Some(complete) = cx.model.complete.clone() else {
                return Err(Error::Bug("a closed search without a result".to_owned()));
            };
            let depth = depth(cx, &complete.layers)?;
            let admitted = cx.manager.and(&complete.reached, &cx.model.constraint)?;
            let row = success(
                cx,
                depth,
                &admitted,
                Count(complete.counts.distinct),
                Count(complete.counts.generated),
                false,
            )?;
            crate::probe::search::layers(cx, &complete.layers)?;
            Ok((row, None))
        }
    }
}
