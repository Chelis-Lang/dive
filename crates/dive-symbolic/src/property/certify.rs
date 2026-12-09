//! Certifying a candidate predicate.
//!
//! Slice R2 fills this file. Ported from `scripts/symbolic/property_proof.py`
//! (`certify`, `support`).

use crate::bdd::Bdd;
use crate::error::Error;
use crate::model::Cx;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "property proof";

/// The obligation `states` fails, if any: `Init inclusion`, the property's
/// name, or `Next closure`.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice R2 lands.
pub fn certify(cx: &mut Cx<'_>, states: &Bdd) -> Result<Option<String>, Error> {
    let _ = (cx, states);
    Err(Error::not_ported(AREA))
}
