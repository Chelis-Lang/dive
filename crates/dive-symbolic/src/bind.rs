//! Binding a document to a model.
//!
//! The pipeline of `SourceModel.__init__`, in its refusal order: constants
//! and overrides, assumptions, the specification check, layout types, the
//! symmetry declaration, allocation, `Init`, the constraint, the invariants,
//! the action witnesses, equivariance, and the merge of witnesses that share
//! an effect.
//!
//! [`step`] is complete: it is `bind_source_model`, the bind with its retry
//! under value-permutation symmetry. Slice K5 fills [`source_model`]. Ported
//! from `scripts/symbolic/engine.py` (`SourceModel.__init__`,
//! `bind_source_model`).

use crate::allocate::{Plan, TableOrder};
use crate::bdd::Manager;
use crate::dialect::{Base, Dialect};
use crate::error::{Coord, Error};
use crate::input::SymbolicInput;
use crate::limits::Limits;
use crate::model::Bound;
use crate::probe::Probe;
use crate::symmetry;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "bind pipeline";

/// State bits a layout may use for a search.
pub const SEARCH_BIT_LIMIT: u32 = 512;

/// State bits a layout may use for direct induction, which stores no
/// layers, counts nothing and transfers no predicate.
pub const DIRECT_INDUCTION_BIT_LIMIT: u32 = 2048;

/// What to bind.
#[derive(Clone, Copy, Debug)]
pub struct Request<'a> {
    /// The document.
    pub input: &'a SymbolicInput,
    /// The configured invariant that declares the finite layout.
    pub type_invariant: &'a str,
    /// Ablation: allocate each variable whole, in declaration order.
    pub order_by_path: bool,
    /// Ablation: compute each action image in one operation.
    pub single_partition: bool,
    /// The members wide set fields are narrowed to, under refinement.
    pub learned: Option<&'a [Coord]>,
    /// Whether the model is bound for direct induction.
    pub direct_induction: bool,
}

/// Binds `request` with `dialect`: the pipeline of `SourceModel.__init__`.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K5 lands.
pub fn source_model(
    manager: &mut Manager,
    request: &Request<'_>,
    dialect: Box<dyn Dialect>,
    plan: &Plan,
    limits: &Limits,
    probe: &mut dyn Probe,
) -> Result<Bound, Error> {
    let _ = (manager, request, dialect, plan, limits, probe);
    Err(Error::not_ported(AREA))
}

/// Binds `request` as a source model, and again under value-permutation
/// symmetry when swapping index bits cannot represent the configured group.
///
/// # Errors
///
/// A refusal of the model, a stop, or [`Error::Grow`] under refinement.
pub fn step(
    manager: &mut Manager,
    request: &Request<'_>,
    limits: &Limits,
    probe: &mut dyn Probe,
) -> Result<Bound, Error> {
    // Direct induction never stores breadth-first layers, counts the graph,
    // transfers a positional predicate or reconstructs a word. Those paths,
    // and refined or compound symmetry, keep the search bound.
    let direct = request.direct_induction && request.learned.is_none();
    let plan = Plan {
        order_by_path: request.order_by_path,
        table_order: Some(if request.direct_induction {
            TableOrder::Outer
        } else {
            TableOrder::Inner
        }),
        state_bit_limit: if direct {
            DIRECT_INDUCTION_BIT_LIMIT
        } else {
            SEARCH_BIT_LIMIT
        },
    };
    match source_model(manager, request, Box::new(Base), &plan, limits, probe) {
        Err(Error::NeedsValuePermutation(_)) => {
            symmetry::permuted::bind(manager, request, limits, probe)
        }
        result => result,
    }
}
