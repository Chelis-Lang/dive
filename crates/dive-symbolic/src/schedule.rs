//! The forward-image policy.
//!
//! The model keeps the raw actions for counts, deadlock, witnesses,
//! receipts and fixtures. This module decides how a search layer applies
//! them: one action at a time at first; clustered relations, threads and
//! layer retention once the rows are pinned.
//!
//! Slice K6 (one action at a time) and X2 fills this file. Ported from the
//! image loops of `scripts/symbolic/engine.py` (`check`).

use crate::bdd::Bdd;
use crate::error::Error;
use crate::model::Cx;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "image scheduling";

/// The union of every action's image of `sources`.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K6 lands.
pub fn forward(cx: &mut Cx<'_>, sources: &Bdd) -> Result<Bdd, Error> {
    let _ = (cx, sources);
    Err(Error::not_ported(AREA))
}
