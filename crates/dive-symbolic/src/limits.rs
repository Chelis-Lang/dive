//! Budgets and cancellation for one engine session.
//!
//! The engine has no clock and catches no signal. A caller that wants a
//! deadline or an interrupt passes a [`CancelHook`]; a caller that wants a
//! memory bound passes a node budget and a memory estimate. `dive-api` turns
//! `--time-limit` and `--max-memory` into these.

use std::fmt;

pub use dive_bdd::{CancelHook, Config};

use crate::error::{Error, StopReason};

/// Memory a manager plans for when the caller gives no estimate, in bytes.
/// The Python engine gives CUDD the same figure.
pub const DEFAULT_MEMORY_ESTIMATE: usize = 512 << 20;

/// Expression nesting the evaluator follows before it refuses.
pub const DEFAULT_DEPTH_LIMIT: usize = 512;

/// Budgets and the cancel hook of one session.
///
/// ```
/// use std::sync::Arc;
/// use dive_symbolic::Limits;
///
/// let limits = Limits::default().with_node_budget(1 << 20).with_cancel(Arc::new(|| true));
/// assert_eq!(limits.config().node_budget, Some(1 << 20));
/// assert!(limits.check().is_err());
/// ```
#[derive(Clone)]
#[non_exhaustive]
pub struct Limits {
    /// The largest number of decision nodes a manager may hold.
    pub node_budget: Option<usize>,
    /// Memory a manager may plan to use, in bytes.
    pub memory_estimate: usize,
    /// Polled inside long operations and between stages.
    pub cancel: Option<CancelHook>,
    /// Expression nesting the evaluator follows before it refuses.
    pub depth_limit: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            node_budget: None,
            memory_estimate: DEFAULT_MEMORY_ESTIMATE,
            cancel: None,
            depth_limit: DEFAULT_DEPTH_LIMIT,
        }
    }
}

impl Limits {
    /// Limit each manager to `nodes` decision nodes.
    #[must_use]
    pub fn with_node_budget(mut self, nodes: usize) -> Self {
        self.node_budget = Some(nodes);
        self
    }

    /// Plan each manager for about `bytes` of memory.
    #[must_use]
    pub fn with_memory_estimate(mut self, bytes: usize) -> Self {
        self.memory_estimate = bytes;
        self
    }

    /// Poll `hook` inside long operations and between stages.
    #[must_use]
    pub fn with_cancel(mut self, hook: CancelHook) -> Self {
        self.cancel = Some(hook);
        self
    }

    /// Refuse expressions nested deeper than `depth`.
    #[must_use]
    pub fn with_depth_limit(mut self, depth: usize) -> Self {
        self.depth_limit = depth;
        self
    }

    /// The manager configuration these limits ask for.
    ///
    /// ```
    /// use dive_symbolic::Limits;
    ///
    /// let config = Limits::default().config();
    /// assert_eq!(config.memory_estimate, Some(512 << 20));
    /// assert_eq!(config.node_budget, None);
    /// ```
    #[must_use]
    pub fn config(&self) -> Config {
        let mut config = Config::default().with_memory_estimate(self.memory_estimate);
        if let Some(nodes) = self.node_budget {
            config = config.with_node_budget(nodes);
        }
        if let Some(hook) = &self.cancel {
            config = config.with_cancel(hook.clone());
        }
        config
    }

    /// Whether the cancel hook has fired.
    #[must_use]
    pub fn cancelled(&self) -> bool {
        self.cancel.as_ref().is_some_and(|hook| hook())
    }

    /// Stops the run if the cancel hook has fired.
    ///
    /// # Errors
    ///
    /// [`Error::Stopped`] with [`StopReason::Cancelled`].
    pub fn check(&self) -> Result<(), Error> {
        if self.cancelled() {
            Err(Error::Stopped(StopReason::Cancelled))
        } else {
            Ok(())
        }
    }
}

impl fmt::Debug for Limits {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Limits")
            .field("node_budget", &self.node_budget)
            .field("memory_estimate", &self.memory_estimate)
            .field("cancel", &self.cancel.is_some())
            .field("depth_limit", &self.depth_limit)
            .finish()
    }
}
