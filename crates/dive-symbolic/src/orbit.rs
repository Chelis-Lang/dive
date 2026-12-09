//! Orbit proofs.
//!
//! The orbit-proof question ([`InputFormat::OrbitProof`](crate::InputFormat))
//! leaves constants unbound and carries the configured `[][A]_v`
//! properties as step predicates. The proof certifies a carrier symmetry
//! of the source relation.
//!
//! Slice Q3 fills this file. Ported from `scripts/symbolic/orbit_proof.py`.

use crate::bdd::Manager;
use crate::error::Error;
use crate::input::SymbolicInput;
use crate::limits::Limits;
use crate::probe::Probe;
use crate::report::Row;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "orbit proof";

/// The orbit-proof report of `input`.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice Q3 lands.
pub fn prove(
    manager: &mut Manager,
    input: &SymbolicInput,
    limits: &Limits,
    probe: &mut dyn Probe,
) -> Result<Row, Error> {
    let _ = (manager, input, limits, probe);
    Err(Error::not_ported(AREA))
}
