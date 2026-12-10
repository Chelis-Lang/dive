//! Forward images for exhaustive search. Clustered relations are temporary
//! inputs to expansion; counts, deadlock, witnesses and proofs use raw actions.

use dive_bdd::{BddError, BddManager, ImageAction};

use crate::bdd::Bdd;
use crate::error::{Error, StopReason};
use crate::model::Cx;
use crate::search;

/// The limit used by the recorded replay comparison (ADR 0167).
const CLUSTER_NODES: usize = 10_000;
/// The most nodes held by the manager before a one-shot search drops its history.
const HISTORY_NODES: usize = 1 << 20;

/// The native expansion actions for one bound model and check.
#[derive(Default)]
pub(crate) struct Forward {
    actions: Option<Vec<ImageAction<Bdd>>>,
    clustered: bool,
    raw_only: bool,
}

impl Forward {
    /// Apply the same raw relation on every layer. Cache just the native
    /// expansion form, and drop it before retrying an image at the node limit.
    pub(crate) fn image(&mut self, cx: &mut Cx<'_>, sources: &Bdd) -> Result<Bdd, Error> {
        if self.raw_only {
            return forward(cx, sources);
        }
        if self.actions.is_none() {
            let raw = search::actions(cx)?
                .into_iter()
                .map(|(guard, parts)| ImageAction {
                    guard,
                    parts: parts.to_vec(),
                })
                .collect::<Vec<_>>();
            self.actions = if cx.model.single_partition {
                Some(raw)
            } else {
                match cx.manager.native_mut().cluster(&raw, CLUSTER_NODES) {
                    Ok(clustered) => {
                        self.clustered = true;
                        Some(clustered)
                    }
                    Err(BddError::NodeBudgetExceeded { .. }) => Some(raw),
                    Err(error) => return Err(error.into()),
                }
            };
        }
        let actions = self.actions.as_deref().unwrap_or_default();
        match cx.manager.image(sources, actions, cx.image_threads.max(1)) {
            Err(Error::Stopped(StopReason::NodeBudget { .. })) if self.clustered => {
                self.actions = None;
                self.clustered = false;
                self.raw_only = true;
                cx.manager.collect_garbage();
                forward(cx, sources)
            }
            result => result,
        }
    }
}

/// The raw union of every action's image, in action order.
/// # Errors
/// A stop, or the error of building the actions' partitions.
pub fn forward(cx: &mut Cx<'_>, sources: &Bdd) -> Result<Bdd, Error> {
    let mut successors = cx.manager.constant(false);
    for (guard, parts) in search::actions(cx)? {
        let emitted = search::image(cx, sources, &guard, &parts)?;
        successors = cx.manager.or(&successors, &emitted)?;
    }
    Ok(successors)
}

/// A one-shot check keeps its layers until they compete with the diagrams
/// it needs for the search. A retained revision or a probe keeps them all.
pub(crate) fn history_budget(cx: &Cx<'_>) -> Option<usize> {
    if !cx.adaptive_layers || cx.probe.enabled() {
        return None;
    }
    let cap = cx
        .limits
        .node_budget
        .map_or(HISTORY_NODES, |nodes| HISTORY_NODES.min((nodes / 2).max(1)));
    Some(cap)
}
