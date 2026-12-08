//! The files of a check: capped reads, atomic publication and the rule
//! that outputs and checked inputs are separate paths.
//!
//! Slice K7 fills this file. Ported from the predicate and trace publication
//! of `scripts/symbolic/engine.py` and the path rule of `check.py`.

#![allow(
    dead_code,
    reason = "the strategies call this once slice K7 lands (ADR 0168)"
)]

use std::path::Path;

use dive_symbolic::Error;

/// The area the refusal names until this file is ported.
const AREA: &str = "check files";

/// The bytes of `path`, at most `limit` and one more, so that an oversized
/// file is refused by name and never read whole.
pub(super) fn read_capped(path: &Path, limit: usize) -> Result<Vec<u8>, Error> {
    let _ = (path, limit);
    Err(Error::not_ported(AREA))
}

/// Replaces `path` with `bytes` atomically.
pub(super) fn publish(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    let _ = (path, bytes);
    Err(Error::not_ported(AREA))
}
