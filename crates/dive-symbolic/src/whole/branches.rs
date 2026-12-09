//! Witness enumeration over whole values.
//!
//! Slice W1 fills this file. Ported from `scripts/symbolic/finite_values.py`
//! (`branches`, `check_init_order`, `check_initial_choices`, `initial_states`,
//! `successor_obligations`).

use super::Model;
use crate::bdd::Bdd;
use crate::error::Error;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "whole-values model";

/// The initial states.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice W1 lands.
pub fn initial_states(model: &mut Model) -> Result<Bdd, Error> {
    let _ = model;
    Err(Error::not_ported(AREA))
}
