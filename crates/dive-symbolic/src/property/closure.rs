//! Projected closure.
//!
//! Slice R2 fills this file. Ported from `scripts/symbolic/property_proof.py`
//! (`closure`).

use crate::bdd::Bdd;
use crate::error::Error;
use crate::model::Cx;
use crate::witness::Trace;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "property proof";

/// The outcome of a projected closure.
#[derive(Clone, Debug, PartialEq)]
pub enum Closure {
    /// The closed set and the number of sweeps it took.
    Closed {
        /// The closed set.
        states: Bdd,
        /// The sweeps.
        sweeps: u64,
    },
    /// A counterexample candidate, rebuilt on the unprojected relation.
    Violated {
        /// The candidate.
        trace: Trace,
        /// The sweeps before it was found.
        sweeps: u64,
    },
}

/// The closure of the initial states over the bits the property depends
/// on.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice R2 lands.
pub fn closure(cx: &mut Cx<'_>) -> Result<Closure, Error> {
    let _ = cx;
    Err(Error::not_ported(AREA))
}
