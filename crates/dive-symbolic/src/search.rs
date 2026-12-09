//! Layered breadth-first search.
//!
//! A fresh search: one layer per depth, each checked for violations before
//! it is expanded, then exact counts over the admitted states. The row and
//! its key order are built here.
//!
//! Slice K6 fills this file. Ported from `scripts/symbolic/engine.py`
//! (`violations`, `image`, the fresh path of `check`, `depth`, `failure`,
//! `success`).

use crate::bdd::Bdd;
use crate::error::Error;
use crate::model::{Cx, Parts};
use crate::report::{Ending, Row};
use crate::witness::Trace;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "layered search";

/// The violations among `states`, in report order: each invariant, then
/// deadlock.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K6 lands.
pub fn violations(cx: &mut Cx<'_>, states: &Bdd) -> Result<Vec<(Ending, Bdd)>, Error> {
    let _ = (cx, states);
    Err(Error::not_ported(AREA))
}

/// The image of `states` under one action.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K6 lands.
pub fn image(cx: &mut Cx<'_>, states: &Bdd, guard: &Bdd, parts: &Parts) -> Result<Bdd, Error> {
    let _ = (cx, states, guard, parts);
    Err(Error::not_ported(AREA))
}

/// The depth TLC reports for these layers.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K6 lands.
pub fn depth(cx: &mut Cx<'_>, layers: &[Bdd]) -> Result<usize, Error> {
    let _ = (cx, layers);
    Err(Error::not_ported(AREA))
}

/// Checks the model from scratch: the row, and a counterexample candidate
/// when there is one.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K6 lands.
pub fn step(cx: &mut Cx<'_>) -> Result<(Row, Option<Trace>), Error> {
    let _ = cx;
    Err(Error::not_ported(AREA))
}
