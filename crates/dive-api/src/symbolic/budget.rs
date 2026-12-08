//! The budget of a check as engine limits: the deadline, `--max-memory` as
//! a node budget, and the cancel flag.
//!
//! Slice X1 fills this file. Ported from `scripts/symbolic/check.py`
//! (`supervise`) and `worker_process.py` (`limit_memory`).

#![allow(
    dead_code,
    reason = "the strategies call this once slice X1 lands (ADR 0168)"
)]

use dive_symbolic::{Error, Limits};

use super::request::Budget;

/// The area the refusal names until this file is ported.
const AREA: &str = "resource budget";

/// The engine limits of `budget`. The deadline starts now.
pub(super) fn limits(budget: &Budget) -> Result<Limits, Error> {
    let _ = budget;
    Err(Error::not_ported(AREA))
}
