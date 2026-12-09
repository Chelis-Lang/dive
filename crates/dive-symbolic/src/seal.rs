//! Receipts, seals and the obligation cache.
//!
//! With a local proof key, a checked predicate carries a receipt of the
//! transition obligations it discharged, so a later check of the same
//! predicate against the same relation can skip them. A receipt is an HMAC
//! over the canonical JSON of its context, which includes
//! [`formats::IMPLEMENTATION`](crate::formats::IMPLEMENTATION). The key
//! arrives as bytes; nothing here reads a file.
//!
//! Slice Z1 fills this file. Ported from
//! `scripts/symbolic/obligation_receipt.py` and `verified_obligations.py`.

use crate::error::Error;
use crate::pyjson::Json;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "receipts and seals";

/// The HMAC-SHA-256 of `context` under `key`, as lower-case hex.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice Z1 lands.
pub fn sign(key: &[u8], context: &Json) -> Result<String, Error> {
    let _ = (key, context);
    Err(Error::not_ported(AREA))
}

/// Whether `signature` is the seal of `context` under `key`.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice Z1 lands.
pub fn verify(key: &[u8], context: &Json, signature: &str) -> Result<bool, Error> {
    let _ = (key, context, signature);
    Err(Error::not_ported(AREA))
}
