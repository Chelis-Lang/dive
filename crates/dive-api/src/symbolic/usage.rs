//! The option rules of a symbolic check.
//!
//! [`usage`] is the rule table of `scripts/symbolic/check.py` over the
//! options as a command line gives them, with the worker's messages in the
//! worker's order. A typed [`CheckRequest`] cannot express every
//! combination the table refuses (`--max-orbits` without occupancy, a path
//! bound without `symbolic-path`), and those rules sit between ones it can,
//! so a command line checks its [`Flags`] here, before it builds the
//! request, and gets the worker's message for a doubly invalid command too.
//! [`CheckRequest::validate`] applies the same table to a request.

use super::request::{CheckRequest, Mode, Strategy, UsageError};

/// Which strategy a command line names.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum StrategyKind {
    /// `auto`.
    Auto,
    /// `symbolic`.
    #[default]
    Symbolic,
    /// `occupancy`.
    Occupancy,
    /// `compiled`.
    Compiled,
    /// `finite-induction`.
    FiniteInduction,
    /// `symbolic-path`.
    SymbolicPath,
}

/// The options of a symbolic check as a command line gives them: which were
/// given, and the numbers as written.
///
/// ```
/// use dive_api::symbolic::{self, Flags, StrategyKind};
///
/// let mut flags = Flags::default();
/// flags.strategy = StrategyKind::Compiled;
/// flags.max_orbits = Some(5);
/// flags.recheck = true;
/// let refused = symbolic::usage(&flags).err().map(|error| error.to_string());
/// assert_eq!(
///     refused.as_deref(),
///     Some("--max-orbits requires occupancy and a positive integer")
/// );
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each flag is one independent command-line switch"
)]
pub struct Flags {
    /// `--strategy`.
    pub strategy: StrategyKind,
    /// `--property-proof NAME`.
    pub property_proof: Option<String>,
    /// Whether `--type-invariant` was given.
    pub type_invariant: bool,
    /// Whether `--recheck` was given.
    pub recheck: bool,
    /// `--refine-domains`.
    pub refine_domains: bool,
    /// `--prove-inductive`.
    pub prove_inductive: bool,
    /// The ablation switch `--order-by-path`.
    pub order_by_path: bool,
    /// The ablation switch `--single-partition`.
    pub single_partition: bool,
    /// `--workers N`.
    pub workers: Option<i64>,
    /// `--max-orbits N`.
    pub max_orbits: Option<i64>,
    /// Every `--path-bound N`.
    pub path_bounds: Vec<i64>,
    /// `--k-induction N`.
    pub k_induction: Option<i64>,
    /// Whether `--write-path-receipt` was given.
    pub write_path_receipt: bool,
    /// Whether `--verify-path-receipt` was given.
    pub verify_path_receipt: bool,
    /// Whether `--write-predicate` was given.
    pub write_predicate: bool,
    /// Whether `--verify-predicate` was given.
    pub verify_predicate: bool,
    /// Whether `--trace` was given.
    pub trace: bool,
}

impl From<&CheckRequest> for Flags {
    fn from(request: &CheckRequest) -> Self {
        let mut flags = Self {
            property_proof: match &request.mode {
                Mode::PropertyProof { property } => Some(property.clone()),
                _ => None,
            },
            type_invariant: request.type_invariant.is_some(),
            recheck: request.revisions.len() > 1,
            refine_domains: request.refine_domains,
            prove_inductive: request.mode == Mode::ProveInductive,
            order_by_path: request.ablation.order_by_path,
            single_partition: request.ablation.single_partition,
            write_predicate: request.write_predicate.is_some(),
            verify_predicate: request.verify_predicate.is_some(),
            trace: request.trace.is_some(),
            ..Self::default()
        };
        match &request.strategy {
            Strategy::Auto { workers } => {
                flags.strategy = StrategyKind::Auto;
                flags.workers = Some(i64::from(*workers));
            }
            Strategy::Symbolic => flags.strategy = StrategyKind::Symbolic,
            Strategy::Occupancy { max_orbits } => {
                flags.strategy = StrategyKind::Occupancy;
                flags.max_orbits =
                    max_orbits.map(|orbits| i64::try_from(orbits).unwrap_or(i64::MAX));
            }
            Strategy::Compiled { workers } => {
                flags.strategy = StrategyKind::Compiled;
                flags.workers = Some(i64::from(*workers));
            }
            Strategy::FiniteInduction => flags.strategy = StrategyKind::FiniteInduction,
            Strategy::SymbolicPath {
                bounds,
                k_induction,
                receipt,
            } => {
                flags.strategy = StrategyKind::SymbolicPath;
                flags.path_bounds = bounds.iter().map(|bound| i64::from(*bound)).collect();
                flags.k_induction = k_induction.map(i64::from);
                flags.write_path_receipt = receipt.write.is_some();
                flags.verify_path_receipt = receipt.verify.is_some();
            }
        }
        flags
    }
}

fn refuse(message: &str) -> Result<(), UsageError> {
    Err(UsageError::new(message))
}

/// Checks the combination of options: the first rule `flags` breaks, in the
/// worker's order.
///
/// # Errors
///
/// The broken rule, with the worker's message.
#[allow(
    clippy::too_many_lines,
    reason = "one table, rule for rule with check.py"
)]
pub fn usage(flags: &Flags) -> Result<(), UsageError> {
    let strategy = flags.strategy;
    let ablation = flags.order_by_path || flags.single_partition;
    let predicate = flags.write_predicate || flags.verify_predicate;
    // Python tests these two for truth, so a zero does not count as given.
    let orbits = flags.max_orbits.is_some_and(|orbits| orbits != 0);
    let proof = flags
        .property_proof
        .as_deref()
        .is_some_and(|name| !name.is_empty());

    // What the worker's argument parser rejects before any rule runs.
    if flags
        .workers
        .is_some_and(|workers| !(1..=8).contains(&workers))
    {
        return refuse("--workers expects an integer from 1 to 8");
    }
    if flags.property_proof.is_some() && strategy != StrategyKind::Symbolic {
        return refuse("--property-proof cannot be combined with another strategy");
    }

    if strategy == StrategyKind::FiniteInduction
        && (flags.type_invariant
            || flags.recheck
            || flags.refine_domains
            || flags.prove_inductive
            || ablation
            || flags.workers.is_some()
            || orbits)
    {
        return refuse(
            "finite induction accepts only a fresh finite safety question or a portable predicate",
        );
    }
    if strategy == StrategyKind::SymbolicPath {
        if flags.path_bounds.is_empty() || flags.path_bounds.iter().any(|bound| *bound < 0) {
            return refuse("symbolic-path requires a nonnegative --path-bound");
        }
        if flags.k_induction.is_some_and(|length| length < 1) {
            return refuse("--k-induction must be positive");
        }
        if flags.recheck || flags.refine_domains || flags.prove_inductive || predicate || ablation {
            return refuse("symbolic-path uses one source relation and its configured invariants");
        }
    } else if !flags.path_bounds.is_empty()
        || flags.k_induction.is_some()
        || flags.write_path_receipt
        || flags.verify_path_receipt
    {
        return refuse("path bounds, k-induction and path receipts require symbolic-path");
    }
    if strategy == StrategyKind::Auto
        && (flags.trace
            || flags.recheck
            || flags.refine_domains
            || flags.prove_inductive
            || predicate
            || orbits
            || ablation)
    {
        return refuse("auto selects an exhaustive check of a single original configuration");
    }
    if flags.prove_inductive && predicate {
        return refuse("direct induction and portable predicate checking require separate runs");
    }
    if flags.write_predicate
        && flags.verify_predicate
        && !proof
        && strategy != StrategyKind::FiniteInduction
    {
        return refuse("checking and repairing a portable predicate requires --property-proof");
    }
    if flags.property_proof.as_deref() == Some("") {
        return refuse("--property-proof requires a nonempty invariant name");
    }
    if proof && (flags.refine_domains || flags.prove_inductive || ablation) {
        return refuse("property proof chooses its own finite closure and induction checks");
    }
    if proof && flags.recheck && predicate {
        return refuse("a portable property predicate belongs to a single revision");
    }
    if flags
        .max_orbits
        .is_some_and(|orbits| strategy != StrategyKind::Occupancy || orbits < 1)
    {
        return refuse("--max-orbits requires occupancy and a positive integer");
    }
    if strategy == StrategyKind::Occupancy && (flags.recheck || flags.refine_domains || ablation) {
        return refuse("occupancy does not accept BDD layout or --recheck options");
    }
    if flags.workers.is_some() && !matches!(strategy, StrategyKind::Compiled | StrategyKind::Auto) {
        return refuse("--workers requires compiled checking");
    }
    if strategy == StrategyKind::Compiled
        && (flags.recheck || flags.refine_domains || ablation || flags.prove_inductive || predicate)
    {
        return refuse("compiled checking accepts one fresh finite safety check");
    }
    Ok(())
}

/// The rules for a typed request.
pub(super) fn request(request: &CheckRequest) -> Result<(), UsageError> {
    if request.revisions.is_empty() {
        return refuse("missing TLA+ module");
    }
    usage(&Flags::from(request))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::super::request::{CheckRequest, Mode, PathReceipt, Revision, Strategy};
    use super::{Flags, StrategyKind, usage};

    fn request(strategy: Strategy) -> CheckRequest {
        CheckRequest::new(PathBuf::from("M.tla"), PathBuf::from("M.cfg"), strategy)
    }

    fn refusal(request: &CheckRequest) -> Option<String> {
        request.validate().err().map(|error| error.to_string())
    }

    fn broken(flags: &Flags) -> Option<String> {
        usage(flags).err().map(|error| error.to_string())
    }

    #[test]
    fn plain_requests_pass() {
        for strategy in [
            Strategy::auto(1),
            Strategy::Symbolic,
            Strategy::occupancy(Some(10)),
            Strategy::compiled(8),
            Strategy::FiniteInduction,
            Strategy::symbolic_path(vec![0, 4], Some(2), PathReceipt::default()),
        ] {
            assert_eq!(refusal(&request(strategy)), None);
        }
    }

    #[test]
    fn each_strategy_refuses_what_the_worker_refuses() {
        let mut finite = request(Strategy::FiniteInduction);
        finite.type_invariant = Some("TypeOK".to_owned());
        assert_eq!(
            refusal(&finite).as_deref(),
            Some(
                "finite induction accepts only a fresh finite safety question or a portable predicate"
            )
        );

        let path = request(Strategy::symbolic_path(
            Vec::new(),
            None,
            PathReceipt::default(),
        ));
        assert_eq!(
            refusal(&path).as_deref(),
            Some("symbolic-path requires a nonnegative --path-bound")
        );
        let path = request(Strategy::symbolic_path(
            vec![1],
            Some(0),
            PathReceipt::default(),
        ));
        assert_eq!(
            refusal(&path).as_deref(),
            Some("--k-induction must be positive")
        );

        let mut auto = request(Strategy::auto(1));
        auto.trace = Some(PathBuf::from("trace.json"));
        assert_eq!(
            refusal(&auto).as_deref(),
            Some("auto selects an exhaustive check of a single original configuration")
        );
        assert_eq!(
            refusal(&request(Strategy::auto(9))).as_deref(),
            Some("--workers expects an integer from 1 to 8")
        );

        let mut occupancy = request(Strategy::occupancy(Some(0)));
        assert_eq!(
            refusal(&occupancy).as_deref(),
            Some("--max-orbits requires occupancy and a positive integer")
        );
        occupancy.strategy = Strategy::occupancy(None);
        occupancy.revisions.push(Revision::new("N.tla", "N.cfg"));
        assert_eq!(
            refusal(&occupancy).as_deref(),
            Some("occupancy does not accept BDD layout or --recheck options")
        );

        let mut compiled = request(Strategy::compiled(2));
        compiled.refine_domains = true;
        assert_eq!(
            refusal(&compiled).as_deref(),
            Some("compiled checking accepts one fresh finite safety check")
        );
        compiled.revisions.clear();
        assert_eq!(refusal(&compiled).as_deref(), Some("missing TLA+ module"));
    }

    #[test]
    fn predicate_and_property_rules_keep_the_workers_order() {
        let mut both = request(Strategy::Symbolic);
        both.write_predicate = Some(PathBuf::from("out.json"));
        both.verify_predicate = Some(PathBuf::from("in.json"));
        assert_eq!(
            refusal(&both).as_deref(),
            Some("checking and repairing a portable predicate requires --property-proof")
        );
        both.mode = Mode::PropertyProof {
            property: String::new(),
        };
        assert_eq!(
            refusal(&both).as_deref(),
            Some("checking and repairing a portable predicate requires --property-proof")
        );
        both.verify_predicate = None;
        assert_eq!(
            refusal(&both).as_deref(),
            Some("--property-proof requires a nonempty invariant name")
        );
        both.verify_predicate = Some(PathBuf::from("in.json"));
        both.mode = Mode::PropertyProof {
            property: "Safe".to_owned(),
        };
        assert_eq!(refusal(&both), None);
        both.revisions.push(Revision::new("N.tla", "N.cfg"));
        assert_eq!(
            refusal(&both).as_deref(),
            Some("a portable property predicate belongs to a single revision")
        );
        both.ablation.order_by_path = true;
        assert_eq!(
            refusal(&both).as_deref(),
            Some("property proof chooses its own finite closure and induction checks")
        );
        both.strategy = Strategy::compiled(1);
        assert_eq!(
            refusal(&both).as_deref(),
            Some("--property-proof cannot be combined with another strategy")
        );
    }

    /// Combinations only a command line can write, between rules a request
    /// can break: the first broken rule in check.py's order wins.
    #[test]
    fn doubly_invalid_commands_keep_the_workers_precedence() {
        let mut flags = Flags {
            strategy: StrategyKind::Compiled,
            max_orbits: Some(5),
            recheck: true,
            ..Flags::default()
        };
        assert_eq!(
            broken(&flags).as_deref(),
            Some("--max-orbits requires occupancy and a positive integer")
        );
        flags.max_orbits = None;
        assert_eq!(
            broken(&flags).as_deref(),
            Some("compiled checking accepts one fresh finite safety check")
        );

        let flags = Flags {
            max_orbits: Some(5),
            prove_inductive: true,
            write_predicate: true,
            ..Flags::default()
        };
        assert_eq!(
            broken(&flags).as_deref(),
            Some("direct induction and portable predicate checking require separate runs")
        );

        let mut flags = Flags {
            workers: Some(2),
            path_bounds: vec![3],
            ..Flags::default()
        };
        assert_eq!(
            broken(&flags).as_deref(),
            Some("path bounds, k-induction and path receipts require symbolic-path")
        );
        flags.path_bounds.clear();
        assert_eq!(
            broken(&flags).as_deref(),
            Some("--workers requires compiled checking")
        );
        flags.strategy = StrategyKind::FiniteInduction;
        assert_eq!(
            broken(&flags).as_deref(),
            Some(
                "finite induction accepts only a fresh finite safety question or a portable predicate"
            )
        );

        let flags = Flags {
            strategy: StrategyKind::SymbolicPath,
            path_bounds: vec![2, -1],
            k_induction: Some(0),
            ..Flags::default()
        };
        assert_eq!(
            broken(&flags).as_deref(),
            Some("symbolic-path requires a nonnegative --path-bound")
        );

        // `--max-orbits 0` is not "given" to the rules that test for truth.
        let flags = Flags {
            strategy: StrategyKind::Auto,
            max_orbits: Some(0),
            ..Flags::default()
        };
        assert_eq!(
            broken(&flags).as_deref(),
            Some("--max-orbits requires occupancy and a positive integer")
        );
    }
}
