//! Exact counts and content identities of diagrams.
//!
//! A state count is taken over the current-state bits only and is exact at
//! any width. Under index symmetry the distinct and generated counts are
//! orbit counts by Burnside's lemma. A content identity is a hash of a
//! diagram's structure that does not depend on the manager's history;
//! receipts and caches are keyed by it.
//!
//! Slice F3 fills this file. Ported from `scripts/symbolic/finite_relation.py`
//! (`state_count`, `counts`) and the identity hashes of
//! `obligation_receipt.py` and `verified_obligations.py`.

use num_bigint::BigUint;

use crate::bdd::Bdd;
use crate::error::Error;
use crate::model::{Counts, Cx};

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "exact counts";

/// The number of current-state assignments in `root`.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice F3 lands.
pub fn state_count(cx: &mut Cx<'_>, root: &Bdd) -> Result<BigUint, Error> {
    let _ = (cx, root);
    Err(Error::not_ported(AREA))
}

/// The distinct and generated counts of `states`. Base body of the
/// [`counts`](crate::dialect::Dialect::counts) hook.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice F3 lands.
pub fn counts(
    cx: &mut Cx<'_>,
    states: &Bdd,
    symmetry: bool,
    initial_generated: &BigUint,
) -> Result<Counts, Error> {
    let _ = (cx, states, symmetry, initial_generated);
    Err(Error::not_ported(AREA))
}

/// The content identity of `root`, as lower-case hex.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice F3 lands.
pub fn content_identity(cx: &mut Cx<'_>, root: &Bdd) -> Result<String, Error> {
    let _ = (cx, root);
    Err(Error::not_ported(AREA))
}
