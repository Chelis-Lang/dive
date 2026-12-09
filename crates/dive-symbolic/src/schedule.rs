//! The forward-image policy.
//!
//! The model keeps the raw actions for counts, deadlock, witnesses,
//! receipts and fixtures. This module decides how a search layer applies
//! them: one action at a time, on one thread, in action order, as the
//! Python engine does. Clustered relations, threads and layer retention are
//! slice X2's, once the rows are pinned.
//!
//! Ported from the image loops of `scripts/symbolic/engine.py` (`check`).

use crate::bdd::Bdd;
use crate::error::Error;
use crate::model::Cx;
use crate::search;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "image scheduling";

/// The union of every action's image of `sources`, taken one action at a
/// time in action order.
///
/// # Errors
///
/// A stop, or the error of building the actions' partitions.
pub fn forward(cx: &mut Cx<'_>, sources: &Bdd) -> Result<Bdd, Error> {
    let mut successors = cx.manager.constant(false);
    for (guard, parts) in search::actions(cx)? {
        let emitted = search::image(cx, sources, &guard, &parts)?;
        successors = cx.manager.or(&successors, &emitted)?;
    }
    Ok(successors)
}
