//! The property-proof loop.
//!
//! Slice R2 fills this file. Ported from `scripts/symbolic/property_proof.py`
//! (`check_revisions`).

use crate::bdd::Manager;
use crate::error::Error;
use crate::input::SymbolicInput;
use crate::probe::Probe;
use crate::session::{Options, Session, Step};

use super::model;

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
/// The bind's refusals, then [`Error::NotPorted`] until slice R2 lands.
pub fn step(
    session: &mut Session,
    input: &SymbolicInput,
    options: &Options,
    property: &str,
    probe: &mut dyn Probe,
) -> Result<Step, Error> {
    // R1 binds the model (with its probe frame); R2 replaces the rest.
    if session.manager.is_none() {
        session.manager = Some(Manager::new(&session.limits)?);
    }
    let Some(manager) = session.manager.as_mut() else {
        return Err(Error::Bug("the session has no manager".to_owned()));
    };
    let layout = options.type_invariant.as_deref();
    model::bind_property(manager, input, layout, property, &session.limits, probe)?;
    Err(Error::not_ported(AREA))
}
