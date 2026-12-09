//! Whole values: one finite alphabet per state variable.
//!
//! Where the bit-level layout refuses a model, a variable can be encoded
//! as one scalar over the values it can take, found by a fixed point over
//! the assignments.
//!
//! Slice W1 fills this file. Ported from `scripts/symbolic/finite_values.py`
//! (`as_set`, `union_members`, `powerset`, `order`, `infer_alphabets`).

use crate::error::Error;
use crate::pyrepr::Key;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "whole-values model";

/// Every subset of `members`, as keys.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice W1 lands.
pub fn powerset(members: &[Key]) -> Result<Vec<Key>, Error> {
    let _ = members;
    Err(Error::not_ported(AREA))
}
