//! The selection `auto` makes, as a question of its own.
//!
//! Slice A1 fills this file. Ported from `scripts/symbolic/auto.py`
//! (`select`).

use dive_symbolic::SymbolicInput;
pub use dive_symbolic::select::Selection;

use super::request::{Budget, Unsupported};

/// The finite representation `auto` would check `input` with, without
/// checking it. [`Selection::Core`] says no finite representation admits the
/// model; an error says the question could not be answered.
///
/// ```
/// use dive_api::symbolic::{self, Budget, InputFormat};
///
/// let analysis = dive_api::dive_sema::analyze_source(
///     "Flag.tla",
///     "---- MODULE Flag ----\nVARIABLE on\nInit == on = FALSE\nNext == on' = ~on\n====\n",
///     &dive_api::dive_sema::Options::default(),
/// );
/// let input = symbolic::export(&analysis, "INIT Init\nNEXT Next\n", InputFormat::Safety)?;
/// let refused = symbolic::select(&input, &Budget::default()).err().map(|e| e.reason);
/// assert_eq!(refused.as_deref(), Some("not ported to the Rust engine: auto selection"));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
///
/// [`Unsupported`] naming the part not ported, until slice A1 lands; after
/// it, a budget that ran out during selection.
pub fn select(input: &SymbolicInput, budget: &Budget) -> Result<Selection, Unsupported> {
    let _ = (input, budget);
    Err(super::check::not_ported(dive_symbolic::select::AREA))
}
