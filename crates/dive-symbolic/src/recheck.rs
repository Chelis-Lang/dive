//! Reuse of the previous revision's search.
//!
//! A revision bound in the same manager can reuse the previous closure
//! outright when the relation is unchanged, or its layers when only some
//! guards changed, falling back to a fresh search otherwise.
//!
//! Slice E6 fills this file. Ported from `scripts/symbolic/engine.py`
//! (`same_encoding_and_admission`, `same_relation`, `changed_guards`,
//! `layer_delta`, `deletion_region`, and the reuse paths of `check`).

use crate::error::Error;
use crate::model::{Bound, Cx};
use crate::report::Row;
use crate::witness::Trace;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "multi-revision recheck";

/// Whether the model has the encoding and admitted states of `other`.
/// Base body of the
/// [`same_encoding_and_admission`](crate::dialect::Dialect::same_encoding_and_admission)
/// hook.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice E6 lands.
pub fn same_encoding_and_admission(cx: &mut Cx<'_>, other: &Bound) -> Result<bool, Error> {
    let _ = (cx, other);
    Err(Error::not_ported(AREA))
}

/// Whether the model also has the witnesses of `other`.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice E6 lands.
pub fn same_relation(cx: &mut Cx<'_>, other: &Bound) -> Result<bool, Error> {
    let _ = (cx, other);
    Err(Error::not_ported(AREA))
}

/// Checks the model after `previous`, reusing what still holds.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice E6 lands.
pub fn step(cx: &mut Cx<'_>, previous: &Bound) -> Result<(Row, Option<Trace>), Error> {
    let _ = (cx, previous);
    Err(Error::not_ported(AREA))
}
