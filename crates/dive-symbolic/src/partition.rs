//! Relation partitions of an effect.
//!
//! An effect's assignments are grouped by ordering group and scheduled so
//! that a group is applied before any bit it reads is overwritten.
//!
//! Slice K5 fills this file. Ported from `scripts/symbolic/engine.py`
//! (`partitions`, `effect_parts`, `actions`) and `finite_relation.py`
//! (`assignment`).

use crate::bdd::Bdd;
use crate::error::Error;
use crate::model::{Cx, Effect, Parts};

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "relation partitions";

/// The partitions of one effect.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K5 lands.
pub fn partitions(
    cx: &mut Cx<'_>,
    effect: &Effect,
    single_partition: bool,
) -> Result<Parts, Error> {
    let _ = (cx, effect, single_partition);
    Err(Error::not_ported(AREA))
}

/// The partitions of `effect`, built once per model.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K5 lands.
pub fn effect_parts(cx: &mut Cx<'_>, effect: &Effect) -> Result<Parts, Error> {
    let _ = (cx, effect);
    Err(Error::not_ported(AREA))
}

/// Every action: its guard and partitions.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K5 lands.
pub fn actions(cx: &mut Cx<'_>) -> Result<Vec<(Bdd, Parts)>, Error> {
    let _ = cx;
    Err(Error::not_ported(AREA))
}
