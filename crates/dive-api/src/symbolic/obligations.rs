//! Source obligations: the proof obligations of a named candidate, checked
//! on the finite relation of the source.
//!
//! Slice N1 fills this file. Ported from
//! `scripts/symbolic/source_obligations.py` (the `bdd` backend) and
//! `check_named_induction.py`.

use dive_symbolic::{Error, Row};

use super::request::ObligationRequest;

/// The area the refusal names until this file is ported.
const AREA: &str = "source obligations";

/// The `dive-source-obligations-v1` report of `request`. A refusal or a
/// failure is a report too.
///
/// ```
/// use dive_api::symbolic::{self, ObligationRequest, Revision};
///
/// let request = ObligationRequest::new(Revision::new("Spec.tla", "Spec.cfg"));
/// let report = symbolic::source_obligations(&request);
/// assert_eq!(
///     report.dumps().ok().as_deref(),
///     Some(r#"{"verdict": "unsupported", "reason": "not ported to the Rust engine: source obligations"}"#)
/// );
/// ```
#[must_use]
pub fn source_obligations(request: &ObligationRequest) -> Row {
    let _ = request;
    Row::terminal(&Error::not_ported(AREA))
}
