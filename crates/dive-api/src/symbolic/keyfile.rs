//! The local proof key.
//!
//! A key file qualifies only when it is a regular file owned by the user,
//! readable by nobody else, and exactly 32 bytes.
//!
//! Slice Z1 fills this file. Ported from
//! `scripts/symbolic/obligation_receipt.py` (`local_key`).

#![allow(
    dead_code,
    reason = "the strategies call this once slice Z1 lands (ADR 0168)"
)]

use dive_symbolic::Error;

use super::request::ProofKey;

/// The area the refusal names until this file is ported.
const AREA: &str = "proof key file";

/// The key `source` names, or `None` when there is none.
pub(super) fn proof_key(source: &ProofKey) -> Result<Option<Vec<u8>>, Error> {
    let _ = source;
    Err(Error::not_ported(AREA))
}
