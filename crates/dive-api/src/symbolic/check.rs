//! The entry points of a symbolic check: the rule table and the dispatch.
//!
//! [`rules`] is the option table of `scripts/symbolic/check.py`, with its
//! messages and its order. The dispatch in [`check`] names one file per
//! strategy; a slice that ports a strategy fills that file and leaves this
//! one alone. Slice K7 adds the path-aliasing rule, which reads the file
//! system, and pins the whole table against the Python worker.

use dive_symbolic::{Error, Row, SymbolicInput};

use super::request::{
    CheckOptions, CheckRequest, Mode, Outcome, Status, Strategy, Unsupported, UsageError,
};
use super::strategy;

/// The area the in-memory check is refused under until it is ported.
const IN_MEMORY: &str = "in-memory check";

fn usage(message: &str) -> Result<(), UsageError> {
    Err(UsageError::new(message))
}

/// The option rules, first failure first.
pub(super) fn rules(request: &CheckRequest) -> Result<(), UsageError> {
    let recheck = request.revisions.len() > 1;
    let refine = request.refine_domains;
    let inductive = request.mode == Mode::ProveInductive;
    let property = match &request.mode {
        Mode::PropertyProof { property } => Some(property.as_str()),
        _ => None,
    };
    let ablation = request.ablation.order_by_path || request.ablation.single_partition;
    let write = request.write_predicate.is_some();
    let verify = request.verify_predicate.is_some();
    let strategy = &request.strategy;

    // What the worker's argument parser rejects before any rule runs.
    if request.revisions.is_empty() {
        return usage("missing TLA+ module");
    }
    if let Strategy::Auto { workers } | Strategy::Compiled { workers } = strategy
        && !(1..=8).contains(workers)
    {
        return usage("--workers expects an integer from 1 to 8");
    }
    if property.is_some() && *strategy != Strategy::Symbolic {
        return usage("--property-proof cannot be combined with another strategy");
    }

    if *strategy == Strategy::FiniteInduction
        && (request.type_invariant.is_some() || recheck || refine || inductive || ablation)
    {
        return usage(
            "finite induction accepts only a fresh finite safety question or a portable predicate",
        );
    }
    if let Strategy::SymbolicPath {
        bounds,
        k_induction,
        ..
    } = strategy
    {
        if bounds.is_empty() {
            return usage("symbolic-path requires a nonnegative --path-bound");
        }
        if *k_induction == Some(0) {
            return usage("--k-induction must be positive");
        }
        if recheck || refine || inductive || write || verify || ablation {
            return usage("symbolic-path uses one source relation and its configured invariants");
        }
    }
    if matches!(strategy, Strategy::Auto { .. })
        && (request.trace.is_some()
            || recheck
            || refine
            || inductive
            || write
            || verify
            || ablation)
    {
        return usage("auto selects an exhaustive check of a single original configuration");
    }
    if inductive && (write || verify) {
        return usage("direct induction and portable predicate checking require separate runs");
    }
    if write && verify && property.is_none() && *strategy != Strategy::FiniteInduction {
        return usage("checking and repairing a portable predicate requires --property-proof");
    }
    if property == Some("") {
        return usage("--property-proof requires a nonempty invariant name");
    }
    if property.is_some() && (refine || ablation) {
        return usage("property proof chooses its own finite closure and induction checks");
    }
    if property.is_some() && recheck && (write || verify) {
        return usage("a portable property predicate belongs to a single revision");
    }
    if let Strategy::Occupancy { max_orbits } = strategy {
        if *max_orbits == Some(0) {
            return usage("--max-orbits requires occupancy and a positive integer");
        }
        if recheck || refine || ablation {
            return usage("occupancy does not accept BDD layout or --recheck options");
        }
    }
    if matches!(strategy, Strategy::Compiled { .. })
        && (recheck || refine || ablation || inductive || write || verify)
    {
        return usage("compiled checking accepts one fresh finite safety check");
    }
    Ok(())
}

/// Runs a symbolic check.
///
/// Every result row goes to `rows` as it is produced; the command line
/// prints each as one line of JSON ([`Row::dumps`]). An engine refusal,
/// stop or failure is a row too, and the outcome carries its status.
///
/// Until the port of the engine lands (ADR 0168), every strategy ends as
/// [`Status::Unsupported`] with a row that names the part not ported.
///
/// ```
/// use dive_api::symbolic::{self, CheckRequest, Outcome, Status, Strategy};
///
/// let request = CheckRequest::new("Spec.tla".into(), "Spec.cfg".into(), Strategy::Symbolic);
/// let mut printed = Vec::new();
/// let outcome = symbolic::check(&request, &mut |row| printed.extend(row.dumps()))?;
/// assert_eq!(outcome, Outcome::Done(Status::Unsupported));
/// assert_eq!(
///     printed,
///     [r#"{"verdict": "unsupported", "reason": "not ported to the Rust engine: symbolic strategy"}"#]
/// );
/// # Ok::<(), symbolic::UsageError>(())
/// ```
///
/// # Errors
///
/// A [`UsageError`] when the request combines options the checker does not
/// accept together. No row is delivered.
pub fn check(request: &CheckRequest, rows: &mut dyn FnMut(&Row)) -> Result<Outcome, UsageError> {
    request.validate()?;
    let result = match (&request.strategy, &request.mode) {
        (Strategy::Auto { .. }, _) => strategy::auto::run(request, rows),
        (Strategy::Symbolic, Mode::PropertyProof { .. }) => strategy::property::run(request, rows),
        (Strategy::Symbolic, _) => strategy::symbolic::run(request, rows),
        (Strategy::Occupancy { .. }, _) => strategy::occupancy::run(request, rows),
        (Strategy::Compiled { .. }, _) => strategy::compiled::run(request, rows),
        (Strategy::FiniteInduction, _) => strategy::finite_induction::run(request, rows),
        (Strategy::SymbolicPath { .. }, _) => strategy::path::run(request, rows),
    };
    Ok(result.unwrap_or_else(|error| {
        rows(&Row::terminal(&error));
        Outcome::Done(error.status())
    }))
}

/// Checks a document that is already in memory, for Sail and for tests. No
/// file is read or written.
///
/// ```
/// use dive_api::symbolic::{self, CheckOptions, InputFormat, Status};
///
/// let analysis = dive_api::dive_sema::analyze_source(
///     "Flag.tla",
///     "---- MODULE Flag ----\nVARIABLE on\nInit == on = FALSE\nNext == on' = ~on\n====\n",
///     &dive_api::dive_sema::Options::default(),
/// );
/// let input = symbolic::export(&analysis, "INIT Init\nNEXT Next\n", InputFormat::Safety)?;
/// let (status, row) = symbolic::check_input(&input, &CheckOptions::default());
/// assert_eq!(status, Status::Unsupported);
/// assert!(row.get("reason").is_some());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn check_input(input: &SymbolicInput, options: &CheckOptions) -> (Status, Row) {
    let _ = (input, options);
    let error = Error::not_ported(IN_MEMORY);
    (error.status(), Row::terminal(&error))
}

/// The refusal of a function that answers with [`Unsupported`].
pub(super) fn not_ported(area: &'static str) -> Unsupported {
    Unsupported {
        reason: Error::not_ported(area).to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::super::request::{CheckRequest, Mode, PathReceipt, Revision, Strategy};

    fn request(strategy: Strategy) -> CheckRequest {
        CheckRequest::new(PathBuf::from("M.tla"), PathBuf::from("M.cfg"), strategy)
    }

    fn refusal(request: &CheckRequest) -> Option<String> {
        request.validate().err().map(|error| error.to_string())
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
            Some("--property-proof requires a nonempty invariant name")
        );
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
}
