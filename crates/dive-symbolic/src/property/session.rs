//! The property-proof loop.
//!
//! Slice R2 fills this file. Ported from `scripts/symbolic/property_proof.py`
//! (`check_revisions`).

use crate::error::Error;
use crate::input::SymbolicInput;
use crate::probe::Probe;
use crate::session::{Options, Session, Step};

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "property proof";

/// What a property proof carries from one revision to the next.
#[derive(Default)]
pub struct State {
    _private: (),
}

/// Proves `property` for one revision.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice R2 lands.
pub fn step(
    session: &mut Session,
    input: &SymbolicInput,
    options: &Options,
    property: &str,
    probe: &mut dyn Probe,
) -> Result<Step, Error> {
    let _ = (session, input, options, property, probe);
    Err(Error::not_ported(AREA))
}
