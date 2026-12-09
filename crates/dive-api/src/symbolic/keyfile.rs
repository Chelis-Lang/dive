//! The local proof key.
//!
//! [`proof_key`] is complete for a request without a key file: no key and a
//! key given as bytes both work, and so does [`ProofKey::FromEnv`] while
//! `DIVE_SYMBOLIC_PROOF_KEY` is unset. Slice Z1 fills the reading of the
//! file that variable names: it qualifies only when it is a regular file
//! owned by the user, readable by nobody else, and exactly 32 bytes. Ported
//! from `scripts/symbolic/obligation_receipt.py` (`local_key`).

use dive_symbolic::Error;

use super::request::ProofKey;

/// The area the refusal names until the key file is ported.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the strategy files call this from K7 on (ADR 0168)"
    )
)]
const AREA: &str = "proof key file";

/// The environment variable that names the key file.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the strategy files call this from K7 on (ADR 0168)"
    )
)]
pub(super) const VARIABLE: &str = "DIVE_SYMBOLIC_PROOF_KEY";

/// The key `source` names, or `None` when there is none.
///
/// # Errors
///
/// A refusal naming the key file when `DIVE_SYMBOLIC_PROOF_KEY` names one,
/// until slice Z1 lands.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the strategy files call this from K7 on (ADR 0168)"
    )
)]
pub(super) fn proof_key(source: &ProofKey) -> Result<Option<Vec<u8>>, Error> {
    match source {
        ProofKey::None => Ok(None),
        ProofKey::Bytes(key) => Ok(Some(key.to_vec())),
        ProofKey::FromEnv => from_file(std::env::var_os(VARIABLE).as_deref()),
    }
}

/// The key in the file at `path`; an unset or empty variable names none.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the strategy files call this from K7 on (ADR 0168)"
    )
)]
fn from_file(path: Option<&std::ffi::OsStr>) -> Result<Option<Vec<u8>>, Error> {
    match path {
        Some(path) if !path.is_empty() => Err(Error::not_ported(AREA)),
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    use dive_symbolic::Error;

    use super::super::request::ProofKey;
    use super::{from_file, proof_key};

    #[test]
    fn no_key_and_a_given_key_need_no_file() -> Result<(), Error> {
        assert_eq!(proof_key(&ProofKey::None)?, None);
        assert_eq!(proof_key(&ProofKey::Bytes([7; 32]))?, Some(vec![7; 32]));
        assert_eq!(from_file(None)?, None);
        assert_eq!(from_file(Some(OsStr::new("")))?, None);
        Ok(())
    }

    #[test]
    fn a_key_file_waits_for_its_slice() {
        assert!(matches!(
            from_file(Some(OsStr::new("/run/user/1000/dive.key"))),
            Err(Error::NotPorted(_))
        ));
    }
}
