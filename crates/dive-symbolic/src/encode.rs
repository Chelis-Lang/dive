//! Lowering assignments to bits.
//!
//! Slice K4 fills this file. Ported from `scripts/symbolic/engine.py`
//! (`encode`, `layout_escape`, `build_initial`, `record_initial`).

use dive_ir::ExprId;

use crate::bdd::Bdd;
use crate::error::Error;
use crate::model::{Assigned, Bits, Cx, Path};
use crate::ordered::OrderedMap;
use crate::pyrepr::Key;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "assignment encoding";

/// The bits of a complete assignment. Base body of the
/// [`encode`](crate::dialect::Dialect::encode) hook.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K4 lands.
pub fn encode(cx: &mut Cx<'_>, assigned: &Assigned, guard: Option<&Bdd>) -> Result<Bits, Error> {
    let _ = (cx, assigned, guard);
    Err(Error::not_ported(AREA))
}

/// Refuses an assignment that leaves the layout, or records its sources
/// while refining. Base body of the
/// [`layout_escape`](crate::dialect::Dialect::layout_escape) hook.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K4 lands.
pub fn layout_escape(
    cx: &mut Cx<'_>,
    path: &Path,
    outside: &OrderedMap<Key, Bdd>,
    guard: Option<&Bdd>,
    reason: &'static str,
) -> Result<(), Error> {
    let _ = (cx, path, outside, guard, reason);
    Err(Error::not_ported(AREA))
}

/// Builds the initial states from the ground witnesses of `Init`. Base
/// body of the [`build_initial`](crate::dialect::Dialect::build_initial)
/// hook.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K4 lands.
pub fn build_initial(cx: &mut Cx<'_>, init: ExprId) -> Result<(), Error> {
    let _ = (cx, init);
    Err(Error::not_ported(AREA))
}

/// Adds one ground `Init` witness. Base body of the
/// [`record_initial`](crate::dialect::Dialect::record_initial) hook.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K4 lands.
pub fn record_initial(cx: &mut Cx<'_>, cube: &Bdd) -> Result<(), Error> {
    let _ = (cx, cube);
    Err(Error::not_ported(AREA))
}
