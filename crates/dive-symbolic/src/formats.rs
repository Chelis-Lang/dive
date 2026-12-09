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

/// The single source of [`EPOCH`], so that [`IMPLEMENTATION`] can spell it.
macro_rules! epoch {
    () => {
        1
    };
}

/// The identity epoch of the code that discharges obligations.
///
/// A receipt, seal or obligation cache records that this engine discharged
/// some obligations; a later run trusts it instead of discharging them
/// again. That is sound only while the code that discharged them is
/// unchanged, and builds from `main` between two releases share a crate
/// version. Every change to a file under [`EPOCH_COVERS`] therefore bumps
/// the epoch and records the new [`EPOCH_SOURCES`]; a test fails until it
/// does. Bumping discards every stored receipt, seal and cache, which costs
/// one full check and is never wrong.
pub const EPOCH: u32 = epoch!();

/// The checking implementation that receipts, seals and caches are bound to:
/// the crate version and the [`EPOCH`]. An artifact signed by another
/// implementation, another epoch or the Python engine does not
/// authenticate, and its obligations are discharged again.
pub const IMPLEMENTATION: &str = concat!(
    "dive-symbolic ",
    env!("CARGO_PKG_VERSION"),
    " epoch ",
    epoch!()
);

/// The sources [`EPOCH`] covers, relative to the workspace root; a path
/// ending in `/` covers every file below it. They are the decision diagrams
/// themselves and the code that hashes, signs, discharges and checks the
/// obligations an artifact can vouch for. The relation an obligation is
/// about is bound by content (its diagrams' identities), so the evaluator,
/// binder and layout inference are not listed. A slice that moves discharge
/// code into a new file adds the file here.
pub const EPOCH_COVERS: &[&str] = &[
    "crates/dive-bdd/src/",
    "crates/dive-symbolic/src/bdd.rs",
    "crates/dive-symbolic/src/count.rs",
    "crates/dive-symbolic/src/pyjson.rs",
    "crates/dive-symbolic/src/seal.rs",
    "crates/dive-symbolic/src/induction.rs",
    "crates/dive-symbolic/src/predicate.rs",
    "crates/dive-symbolic/src/named.rs",
    "crates/dive-symbolic/src/path.rs",
    "crates/dive-symbolic/src/property/certify.rs",
    "crates/dive-symbolic/src/property/closure.rs",
    "crates/dive-symbolic/src/property/session.rs",
    "crates/dive-symbolic/src/whole/seal.rs",
    "crates/dive-symbolic/src/whole/predicate.rs",
    "crates/dive-api/src/symbolic/finite.rs",
];

/// The digest of the files under [`EPOCH_COVERS`] at this [`EPOCH`]:
/// `seal::digest` of the `[path, text]` pairs in path order.
/// `crates/dive-symbolic/tests/formats.rs` recomputes it and prints the new
/// value when a covered file changes.
pub const EPOCH_SOURCES: &str = "300ae40e714cfdc8690e96006e178961373720d01328f79efa6f6aa4f1995168";

/// The capabilities callers may probe for: the names the Python worker's
/// installation listed under `libexec/dive-symbolic/capabilities/`.
pub const CAPABILITIES: &[&str] = &["named-predicate-repair-v1"];

#[cfg(test)]
mod tests {
    #[test]
    fn predicate_format_is_the_node_list_of_dive_bdd() {
        assert_eq!(super::PREDICATE, "finite-state-predicate-v1");
    }

    #[test]
    fn the_implementation_names_the_version_and_the_epoch() {
        assert_eq!(
            super::IMPLEMENTATION,
            format!(
                "dive-symbolic {} epoch {}",
                env!("CARGO_PKG_VERSION"),
                super::EPOCH
            )
        );
    }
}
