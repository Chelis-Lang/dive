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

/// Expression nesting the occupancy engine's source walk follows before it
/// stops with `bound expression nesting limit`.
pub const DEFAULT_DEPTH_LIMIT: usize = 512;

/// Expression nesting the evaluator follows before it refuses: the default
/// of [`Limits::depth_limit`].
///
/// The Python engine has no named bound: it fails with `RecursionError`, at
/// a depth set by the interpreter's recursion limit (1000 frames in the
/// shipped worker, 2000 under the differential probe) and the tag mix,
/// every nesting level costing it at least one frame. 2048 levels never
/// refuses what either accepts; nesting Python refuses by accident, such as
/// a chain of 600 `~`, is evaluated. Run the engine on [`on_engine_stack`]
/// so that this depth fits on the stack.
pub const EVAL_DEPTH_LIMIT: usize = 2048;

/// The stack the engine needs for [`EVAL_DEPTH_LIMIT`].
///
/// Measured worst case (a quantifier per level, debug build): about 3.75 KB
/// per nesting level, 7.7 MB at the limit; release builds use about a
/// quarter of that. 64 MiB leaves a margin above eight times.
pub const RECOMMENDED_STACK: usize = 64 << 20;

/// Runs `body`, which binds or checks models, on a thread with
/// [`RECOMMENDED_STACK`] of stack, and returns its result.
///
/// ```
/// use dive_symbolic::limits::on_engine_stack;
///
/// assert_eq!(on_engine_stack(|| 6 * 7)?, 42);
/// # Ok::<(), dive_symbolic::Error>(())
/// ```
///
/// # Errors
///
/// A stop when no thread can be started, and [`Error::Bug`] when `body`
/// panics.
pub fn on_engine_stack<T: Send>(body: impl FnOnce() -> T + Send) -> Result<T, Error> {
    std::thread::scope(|scope| {
        let worker = std::thread::Builder::new()
            .name("dive-symbolic".to_owned())
            .stack_size(RECOMMENDED_STACK)
            .spawn_scoped(scope, body)
            .map_err(|_| Error::from(dive_bdd::BddError::ThreadUnavailable))?;
        worker
            .join()
            .map_err(|_| Error::Bug("the engine thread panicked".to_owned()))
    })
}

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
            depth_limit: EVAL_DEPTH_LIMIT,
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
