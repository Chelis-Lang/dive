//! The `property` dialect.
//!
//! A property proof binds one configured invariant over the labelled
//! relation and widens the fragment: tuples, Cartesian products, subset
//! binders, `Nat` and `Int` membership, function-valued `Init` choices and
//! state-level guards evaluated as one Boolean.
//!
//! Slice R1 fills this file. Ported from `scripts/symbolic/property_proof.py`
//! (`PropertyModel`, `bind_property`).

use crate::bdd::Manager;
use crate::error::Error;
use crate::input::SymbolicInput;
use crate::limits::Limits;
use crate::model::Bound;
use crate::probe::Probe;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "property proof";

/// Binds `input` for a proof of `property`, growing an inferred layout
/// until no enabled assignment leaves it.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice R1 lands.
pub fn bind_property(
    manager: &mut Manager,
    input: &SymbolicInput,
    layout: Option<&str>,
    property: &str,
    limits: &Limits,
    probe: &mut dyn Probe,
) -> Result<Bound, Error> {
    let _ = (manager, input, layout, property, limits, probe);
    Err(Error::not_ported(AREA))
}
