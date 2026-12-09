//! Records, record sets and field selection.
//!
//! Slice E2 fills this file. Ported from `scripts/symbolic/engine.py` (the
//! `Record`, `RecordSet` and `RecordSelect` arms of `eval`).

use dive_ir::{ExprId, Field};

use crate::error::Error;
use crate::model::{Assigned, Cx, Env};
use crate::value::Value;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "records";

/// `[f |-> e, ...]` (`Record`).
///
/// # Errors
///
/// [`Error::NotPorted`] until slice E2 lands.
pub fn record(
    cx: &mut Cx<'_>,
    fields: &[Field],
    env: &Env,
    assigned: &Assigned,
) -> Result<Value, Error> {
    let _ = (cx, fields, env, assigned);
    Err(Error::not_ported(AREA))
}

/// `[f : S, ...]` (`RecordSet`).
///
/// # Errors
///
/// [`Error::NotPorted`] until slice E2 lands.
pub fn record_set(
    cx: &mut Cx<'_>,
    fields: &[Field],
    env: &Env,
    assigned: &Assigned,
) -> Result<Value, Error> {
    let _ = (cx, fields, env, assigned);
    Err(Error::not_ported(AREA))
}

/// `r.f` (`RecordSelect`).
///
/// # Errors
///
/// [`Error::NotPorted`] until slice E2 lands.
pub fn record_select(
    cx: &mut Cx<'_>,
    record: ExprId,
    field: &str,
    env: &Env,
    assigned: &Assigned,
) -> Result<Value, Error> {
    let _ = (cx, record, field, env, assigned);
    Err(Error::not_ported(AREA))
}
