//! Predicate files.
//!
//! A closed set of states travels as a node list
//! (`finite-state-predicate-v1`). The receiver never trusts it: it checks
//! the predicate for induction against its own relation. The engine works
//! on bytes; `dive-api` reads and publishes the file.
//!
//! Slice E5 fills this file. Ported from `scripts/symbolic/induction.py`
//! (`encode`, `store`, `read`, `decode`, `load`) and the predicate branch of
//! `engine.py`'s `check_revisions`.

use crate::bdd::Bdd;
use crate::error::Error;
use crate::model::Cx;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "predicate files";

/// The largest predicate file, in bytes.
pub const MAX_BYTES: usize = 16 << 20;

/// The most nodes a predicate may have.
pub const MAX_NODES: usize = 100_000;

/// The predicate in the bytes of a predicate file.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice E5 lands.
pub fn load(cx: &mut Cx<'_>, bytes: &[u8]) -> Result<Bdd, Error> {
    let _ = (cx, bytes);
    Err(Error::not_ported(AREA))
}

/// The bytes of the predicate file for `states`.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice E5 lands.
pub fn store(cx: &mut Cx<'_>, states: &Bdd) -> Result<Vec<u8>, Error> {
    let _ = (cx, states);
    Err(Error::not_ported(AREA))
}

/// Checks a predicate for induction: the one in `verify`, or with none the
/// conjunction of the configured invariants. Returns the obligation that
/// failed.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice E5 lands.
pub fn step(cx: &mut Cx<'_>, verify: Option<&[u8]>) -> Result<Option<String>, Error> {
    let _ = (cx, verify);
    Err(Error::not_ported(AREA))
}
