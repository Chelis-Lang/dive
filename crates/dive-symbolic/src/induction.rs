//! The induction check.
//!
//! `Init => P`, `P /\ Constraint /\ Next => P'`, and `P` implies each
//! requested safety obligation.
//!
//! Slice E5 fills this file. Ported from `scripts/symbolic/induction.py`
//! (`verify`).

use crate::bdd::Bdd;
use crate::error::Error;
use crate::model::Cx;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "induction check";

/// The obligation `states` fails, if any: `Init inclusion`, an invariant's
/// name, or `Next closure`.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice E5 lands.
pub fn verify(cx: &mut Cx<'_>, states: &Bdd) -> Result<Option<String>, Error> {
    let _ = (cx, states);
    Err(Error::not_ported(AREA))
}
