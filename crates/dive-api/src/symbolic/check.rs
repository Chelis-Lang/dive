//! The entry points of a symbolic check and the dispatch to its strategy.
//!
//! The dispatch in [`check`] names one file per strategy; a slice that ports
//! a strategy fills that file and leaves this one alone. The option rules
//! are in [`usage`](super::usage).

use dive_symbolic::{Error, Row, SymbolicInput};

use super::request::{
    CheckOptions, CheckRequest, Mode, Outcome, Status, Strategy, Unsupported, UsageError,
};
use super::{budget, files, strategy};

/// The area the in-memory check is refused under until it is ported.
const IN_MEMORY: &str = "in-memory check";

/// Runs a symbolic check.
///
/// Every result row goes to `rows` as it is produced; the command line
/// prints each as one line of JSON ([`Row::dumps`]). An engine refusal,
/// stop or failure is a row too, and the outcome carries its status.
///
/// The strategy runs on a thread of its own while this one watches the
/// budget (`check.py`'s supervisor): at the time limit, when the cancel
/// flag is set, or when the process has grown by more than `max_memory`,
/// the check ends at once as [`Status::Stopped`] with a `time limit`,
/// `interrupted` or `memory exhausted` row, after the rows delivered
/// before it. The compiled strategy publishes its trace file after the
/// supervisor accepts the terminal finding.
///
/// Until the port of the engine lands (ADR 0168), a strategy not ported yet
/// ends as [`Status::Unsupported`] with a row that names the part not ported.
///
/// ```
/// use dive_api::symbolic::{self, CheckRequest, Json, Outcome, Status, Strategy};
///
/// let request = CheckRequest::new("Spec.tla".into(), "Spec.cfg".into(), Strategy::occupancy(None));
/// let mut reasons = Vec::new();
/// let outcome = symbolic::check(&request, &mut |row| reasons.extend(row.get("reason").cloned()))?;
/// assert_eq!(outcome, Outcome::Done(Status::Unsupported));
/// assert!(matches!(
///     reasons.as_slice(),
///     [Json::Str(reason)] if reason.starts_with("bound exporter: ")
/// ));
/// # Ok::<(), symbolic::UsageError>(())
/// ```
///
/// # Errors
///
/// A [`UsageError`] when the request combines options the checker does not
/// accept together, or when a file it writes is another file it writes or
/// one it reads. No row is delivered.
pub fn check(request: &CheckRequest, rows: &mut dyn FnMut(&Row)) -> Result<Outcome, UsageError> {
    request.validate()?;
    files::separate_paths(request)?;
    let result = budget::supervise(request, rows, dispatch).map(|finished| match finished {
        Finished::Ordinary(outcome) => outcome,
        Finished::Compiled(completion) => completion.deliver(rows),
    });
    Ok(result.unwrap_or_else(|error| {
        rows(&Row::terminal(&error));
        Outcome::Done(error.status())
    }))
}

enum Finished {
    Ordinary(Outcome),
    Compiled(strategy::compiled::Completion),
}

/// The strategy of `request`, run on the thread [`budget::supervise`]
/// starts.
fn dispatch(request: &CheckRequest, rows: &mut dyn FnMut(&Row)) -> Result<Finished, Error> {
    match (&request.strategy, &request.mode) {
        (Strategy::Auto { .. }, _) => strategy::auto::run(request, rows),
        (Strategy::Symbolic, Mode::PropertyProof { .. }) => strategy::property::run(request, rows),
        (Strategy::Symbolic, _) => strategy::symbolic::run(request, rows),
        (Strategy::Occupancy { .. }, _) => strategy::occupancy::run(request, rows),
        (Strategy::Compiled { .. }, _) => {
            return strategy::compiled::run(request).map(Finished::Compiled);
        }
        (Strategy::FiniteInduction, _) => strategy::finite_induction::run(request, rows),
        (Strategy::SymbolicPath { .. }, _) => strategy::path::run(request, rows),
    }
    .map(Finished::Ordinary)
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
