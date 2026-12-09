//! The `SPECIFICATION` shape check.
//!
//! A configuration that names a specification is admitted only when the
//! formula is `Init /\ [][Next]_v` with `v` covering every state variable:
//! the implicit stutter then preserves every state invariant.
//!
//! Slice K2 fills this file. Ported from `scripts/symbolic/engine.py`
//! (`check_specification`).

use crate::error::Error;
use crate::model::Cx;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "specification check";

/// Refuses a specification of any other shape.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K2 lands.
pub fn check_specification(cx: &mut Cx<'_>, name: &str) -> Result<(), Error> {
    let _ = (cx, name);
    Err(Error::not_ported(AREA))
}
