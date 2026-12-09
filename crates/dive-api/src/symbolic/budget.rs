//! The budget of a check as engine limits: the cancel flag, the deadline
//! and `--max-memory`.
//!
//! [`limits`] is complete for a budget without a memory limit: a strategy
//! calls it, hands [`Watch::limits`] to the engine and passes every engine
//! error through [`Watch::reason`], so a deadline is reported as
//! `time limit` and an interrupt as `interrupted`. Slice X1 fills the
//! conversion of `--max-memory` to a node budget. Ported from
//! `scripts/symbolic/check.py` (`supervise`) and `worker_process.py`
//! (`limit_memory`).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use dive_symbolic::{Error, Limits, StopReason};

use super::request::Budget;

/// The area the refusal names until the memory budget is ported.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the strategy files call this from K7 on (ADR 0168)"
    )
)]
const AREA: &str = "memory budget";

/// The stop reason of a deadline, as the Python worker words it.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the strategy files call this from K7 on (ADR 0168)"
    )
)]
pub(super) const TIME_LIMIT: &str = "time limit";

/// The limits of one check and why it stopped.
#[derive(Debug)]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the strategy files call this from K7 on (ADR 0168)"
    )
)]
pub(super) struct Watch {
    limits: Limits,
    timed_out: Arc<AtomicBool>,
}

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the strategy files call this from K7 on (ADR 0168)"
    )
)]
impl Watch {
    /// The limits to run the engine under.
    pub(super) fn limits(&self) -> &Limits {
        &self.limits
    }

    /// Whether the deadline has passed.
    pub(super) fn timed_out(&self) -> bool {
        self.timed_out.load(Ordering::Relaxed)
    }

    /// `error` with a stop worded by its cause: the engine reports every
    /// stop of the cancel hook as an interrupt, and the deadline's is a
    /// `time limit`.
    pub(super) fn reason(&self, error: Error) -> Error {
        match error {
            Error::Stopped(StopReason::Cancelled) if self.timed_out() => {
                Error::Stopped(StopReason::Budget(TIME_LIMIT.to_owned()))
            }
            other => other,
        }
    }
}

/// The engine limits of `budget`. The deadline starts now.
///
/// # Errors
///
/// A refusal naming the memory budget when `max_memory` is set, until slice
/// X1 lands.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the strategy files call this from K7 on (ADR 0168)"
    )
)]
pub(super) fn limits(budget: &Budget) -> Result<Watch, Error> {
    if budget.max_memory.is_some() {
        return Err(Error::not_ported(AREA));
    }
    let timed_out = Arc::new(AtomicBool::new(false));
    let mut limits = Limits::default();
    let cancel = budget.cancel.clone();
    let deadline = budget
        .time_limit
        .and_then(|limit| Instant::now().checked_add(limit));
    if cancel.is_some() || deadline.is_some() {
        let fired = Arc::clone(&timed_out);
        limits = limits.with_cancel(Arc::new(move || {
            if cancel
                .as_ref()
                .is_some_and(|flag| flag.load(Ordering::Relaxed))
            {
                return true;
            }
            if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
                fired.store(true, Ordering::Relaxed);
            }
            fired.load(Ordering::Relaxed)
        }));
    }
    Ok(Watch { limits, timed_out })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use dive_symbolic::{Error, Row, StopReason};

    use super::super::request::Budget;
    use super::limits;

    fn stop(watch: &super::Watch) -> Option<String> {
        let error = watch.limits().check().err()?;
        Row::terminal(&watch.reason(error)).dumps().ok()
    }

    #[test]
    fn no_budget_never_stops() -> Result<(), Error> {
        let watch = limits(&Budget::default())?;
        assert!(!watch.limits().cancelled() && !watch.timed_out());
        assert_eq!(stop(&watch), None);
        Ok(())
    }

    #[test]
    fn a_deadline_is_a_time_limit_and_a_flag_is_an_interrupt() -> Result<(), Error> {
        let budget = Budget {
            time_limit: Some(Duration::ZERO),
            ..Budget::default()
        };
        let watch = limits(&budget)?;
        assert_eq!(
            stop(&watch).as_deref(),
            Some(r#"{"verdict": "stopped", "reason": "time limit"}"#)
        );

        let flag = Arc::new(AtomicBool::new(false));
        let budget = Budget {
            time_limit: Some(Duration::from_secs(3600)),
            cancel: Some(Arc::clone(&flag)),
            ..Budget::default()
        };
        let watch = limits(&budget)?;
        assert_eq!(stop(&watch), None);
        flag.store(true, Ordering::Relaxed);
        assert_eq!(
            stop(&watch).as_deref(),
            Some(r#"{"verdict": "stopped", "reason": "interrupted"}"#)
        );
        let kept = watch.reason(Error::Stopped(StopReason::NodeBudget { budget: 1 }));
        assert_eq!(kept.to_string(), "memory exhausted");
        Ok(())
    }

    #[test]
    fn a_memory_budget_waits_for_its_slice() {
        let budget = Budget {
            max_memory: Some(1 << 30),
            ..Budget::default()
        };
        assert!(matches!(limits(&budget), Err(Error::NotPorted(_))));
    }
}
