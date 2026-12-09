//! Index symmetry: equivariance of the bound model.
//!
//! When every permuted atom only indexes functions, symmetry is a swap of
//! bit roles. The check proves `Init`, the constraint, the invariants and
//! the multiset of action witnesses invariant under each adjacent swap.
//!
//! Slice K5 fills this file. Ported from `scripts/symbolic/engine.py`
//! (`check_equivariance`).

use crate::bdd::Bdd;
use crate::error::Error;
use crate::model::{Bits, Cx};

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "index symmetry";

/// Refuses a model that is not equivariant.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K5 lands.
pub fn check_equivariance(cx: &mut Cx<'_>, updates: &[(Bdd, Bits)]) -> Result<(), Error> {
    let _ = (cx, updates);
    Err(Error::not_ported(AREA))
}
