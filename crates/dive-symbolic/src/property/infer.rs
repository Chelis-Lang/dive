//! Inferred layouts.
//!
//! Without a type invariant, the layout starts from the values of `Init`
//! and grows by the alternatives enabled assignments escape to.
//!
//! Slice R3 fills this file. Ported from `scripts/symbolic/property_proof.py`
//! (`value_layout`, `join_layout`, `grow_layout`, and the inferred paths of
//! `layout_types` and `layout_escape`).

use crate::error::Error;
use crate::model::{Cx, Types};

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "inferred layouts";

/// The layout grown by the escapes of the last bind.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice R3 lands.
pub fn grow_layout(cx: &mut Cx<'_>) -> Result<Types, Error> {
    let _ = cx;
    Err(Error::not_ported(AREA))
}
