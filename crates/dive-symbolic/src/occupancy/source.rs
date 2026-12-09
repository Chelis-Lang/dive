//! Admission to the occupancy strategy.
//!
//! A model whose state is a table from anonymous owners to a status is
//! checked on population vectors: how many owners hold each status.
//!
//! Slice O1 fills this file. Ported from
//! `scripts/symbolic/occupancy_source.py` (`PopulationSource`).

use crate::error::Error;
use crate::input::SymbolicInput;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "occupancy";

/// An admitted population model.
pub struct Source {
    _private: (),
}

/// Admits `input` with the layout invariant `type_name`.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice O1 lands.
pub fn admit(input: &SymbolicInput, type_name: &str) -> Result<Source, Error> {
    let _ = (input, type_name);
    Err(Error::not_ported(AREA))
}
