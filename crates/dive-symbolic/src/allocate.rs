//! The static variable order.
//!
//! Allocation walks the layout types, sizes every field, chooses the
//! cluster axis, sorts the leaves by a key built from Python `repr`s and
//! declares the bits in that order. Every later number depends on it.
//!
//! Slice K3 fills this file. Ported from `scripts/symbolic/engine.py`
//! (`allocate`).

use crate::error::Error;
use crate::model::{Cx, Types};

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "variable order";

/// How tables that share an inner axis are ordered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TableOrder {
    /// Keep the inner index together: the search order.
    Inner,
    /// Keep one owner's fields together: the direct-induction order.
    Outer,
}

/// The allocation choices of one bind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    /// Ablation: allocate each variable whole, in declaration order.
    pub order_by_path: bool,
    /// The table order; none under value-permutation symmetry.
    pub table_order: Option<TableOrder>,
    /// The most state bits the layout may use.
    pub state_bit_limit: u32,
}

/// Allocates the bits of `types` and builds the current-state values.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K3 lands.
pub fn allocate(
    cx: &mut Cx<'_>,
    types: &Types,
    group_atoms: &[String],
    plan: &Plan,
) -> Result<(), Error> {
    let _ = (cx, types, group_atoms, plan);
    Err(Error::not_ported(AREA))
}
