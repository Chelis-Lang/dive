//! The `auto` selection rule.
//!
//! Occupancy for the first invariant that admits it, else the first
//! invariant that binds a finite layout, compiled when the layout is in
//! the packed window. With none, the caller runs Core. Selection never
//! runs Core itself.
//!
//! Slice A1 fills this file. Ported from `scripts/symbolic/auto.py`
//! (`select`).

use crate::error::Error;
use crate::input::SymbolicInput;
use crate::limits::Limits;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "auto selection";

/// The representation `auto` chose.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Selection {
    /// The occupancy strategy, with this layout invariant.
    Occupancy {
        /// The invariant.
        invariant: String,
    },
    /// The compiled strategy, with this layout invariant.
    Compiled {
        /// The invariant.
        invariant: String,
    },
    /// The symbolic engine, with this layout invariant.
    Symbolic {
        /// The invariant.
        invariant: String,
    },
    /// The whole-values model, with this layout invariant.
    WholeValues {
        /// The invariant.
        invariant: String,
    },
    /// No finite representation admits the request.
    Core {
        /// Why.
        reason: String,
    },
}

/// Chooses a representation for `input`.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice A1 lands.
pub fn select(input: &SymbolicInput, limits: &Limits) -> Result<Selection, Error> {
    let _ = (input, limits);
    Err(Error::not_ported(AREA))
}
