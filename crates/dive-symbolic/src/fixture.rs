//! Reachability replay fixtures.
//!
//! A bound model exported as a `dive-symbolic-replay-v1` document: the
//! initial states, constraint, properties and action partitions as shared
//! node lists. The fixture must equal the Python exporter's node for node,
//! which checks the whole bind without running a search.
//!
//! Slice K5 fills this file. Ported from `scripts/symbolic/export_replay.py`
//! (`bits_problem`, `Encoder`, `encode`).

use crate::error::Error;
use crate::model::Cx;
use crate::pyjson::Json;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "replay fixture export";

/// The replay document of the bound model.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K5 lands.
pub fn export(cx: &mut Cx<'_>) -> Result<Json, Error> {
    let _ = cx;
    Err(Error::not_ported(AREA))
}
