//! Every format string the engine reads or writes, and the identity it signs
//! receipts with, in one place.
//!
//! The strings are the ones the Python engine uses today. A format changes
//! here and nowhere else.

/// The bound safety question ([`InputFormat::Safety`](crate::InputFormat)).
pub const INPUT: &str = "dive-symbolic-input-v2";
/// The orbit-proof question ([`InputFormat::OrbitProof`](crate::InputFormat)).
pub const ORBIT_INPUT: &str = "dive-orbit-proof-input-v1";
/// Rows of the symbolic, compiled and auto strategies.
pub const REPORT: &str = "dive-symbolic-report-v1";
/// Rows of a property proof.
pub const PROPERTY_PROOF: &str = "dive-property-proof-v1";
/// Rows of the occupancy strategy.
pub const OCCUPANCY_REPORT: &str = "dive-occupancy-report-v1";
/// The occupancy strategy's support predicate.
pub const OCCUPANCY_SUPPORT: &str = "dive-occupancy-support-v1";
/// Rows of finite induction.
pub const FINITE_INDUCTION_REPORT: &str = "dive-finite-induction-report-v1";
/// The finite-induction certificate.
pub const FINITE_INDUCTION_CERTIFICATE: &str = "dive-finite-induction-certificate-v1";
/// The receipt of a symbolic-path query.
pub const PATH_RECEIPT: &str = "dive-symbolic-path-receipt-v1";
/// A transferred Boolean state predicate, as a node list.
pub const PREDICATE: &str = dive_bdd::PREDICATE_FORMAT;
/// The whole-values predicate.
pub const WHOLE_PREDICATE: &str = "dive-whole-values-predicate-v1";
/// The namespace of a closure receipt.
pub const CLOSURE_OBLIGATIONS: &str = "dive-closure-obligations-v1";
/// The named-induction certificate.
pub const NAMED_INDUCTION: &str = "source-named-induction-v1";
/// Rows of `source_obligations`.
pub const SOURCE_OBLIGATIONS: &str = "dive-source-obligations-v1";
/// The obligation cache file.
pub const OBLIGATION_CACHE: &str = "source-obligation-cache-v1";
/// The reachability replay fixture.
pub const REPLAY: &str = "dive-symbolic-replay-v1";
/// The trace document a counterexample candidate is written as.
pub const TRACE: &str = "dive-trace";
/// The version of [`TRACE`].
pub const TRACE_VERSION: u32 = 1;

/// The checking implementation that receipts, seals and caches are bound to.
/// An artifact signed by another implementation, the Python engine included,
/// does not authenticate.
pub const IMPLEMENTATION: &str = concat!("dive-symbolic ", env!("CARGO_PKG_VERSION"));

/// The capabilities callers may probe for.
pub const CAPABILITIES: &[&str] = &["named-predicate-repair-v1"];

#[cfg(test)]
mod tests {
    #[test]
    fn predicate_format_is_the_node_list_of_dive_bdd() {
        assert_eq!(super::PREDICATE, "finite-state-predicate-v1");
        assert!(super::IMPLEMENTATION.starts_with("dive-symbolic "));
    }
}
