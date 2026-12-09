//! Occupancy support predicates.
//!
//! The closed set of an occupancy search is a set of support masks: which
//! statuses are occupied.
//!
//! Slice O1 fills this file. Ported from
//! `scripts/symbolic/occupancy_predicate.py`.

use super::source::Source;
use crate::error::Error;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "occupancy";

/// Support masks: bit `i` is set when status `i` is occupied.
pub type Masks = Vec<u128>;

/// The support closure of the initial states.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice O1 lands.
pub fn closure(source: &Source) -> Result<Masks, Error> {
    let _ = source;
    Err(Error::not_ported(AREA))
}

/// The obligation `masks` fails, if any.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice O1 lands.
pub fn verify(source: &Source, masks: &[u128]) -> Result<Option<String>, Error> {
    let _ = (source, masks);
    Err(Error::not_ported(AREA))
}

/// The bytes of the support file for `masks`.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice O1 lands.
pub fn store(source: &Source, masks: &[u128]) -> Result<Vec<u8>, Error> {
    let _ = (source, masks);
    Err(Error::not_ported(AREA))
}

/// The masks in the bytes of a support file.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice O1 lands.
pub fn load(source: &Source, bytes: &[u8]) -> Result<Masks, Error> {
    let _ = (source, bytes);
    Err(Error::not_ported(AREA))
}
