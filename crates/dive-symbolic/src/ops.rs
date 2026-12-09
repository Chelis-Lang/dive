//! Literals and the comparison helpers of the value model.
//!
//! Everything here is a method of the Python `SourceModel` that works on
//! values without looking at an expression: reading a configured value,
//! taking the ground key of an atom, equality, subset, membership, `IF`
//! selection and the bridges between a Boolean expression and a
//! Boolean-valued scalar.
//!
//! Slice K1 fills this file. Ported from `scripts/symbolic/engine.py` (`atom`,
//! `literal`, `key`, `static_set`, `boolean`, `boolean_atom`, `comparable`,
//! `same`, `subset`, `contains`, `select`, `bound_value`, `integer`).

use num_bigint::BigInt;

use crate::bdd::Bdd;
use crate::error::Error;
use crate::model::Cx;
use crate::pyrepr::Key;
use crate::value::Value;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "value operations";

/// The value of a configured constant or override, from its trace value
/// form. The bind reads the document's constants through
/// [`dialect::constant`](crate::dialect::constant).
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K1 lands.
pub fn literal(cx: &mut Cx<'_>, value: &serde_json::Value) -> Result<Value, Error> {
    let _ = (cx, value);
    Err(Error::not_ported(AREA))
}

/// The key of an integer in the nominal TLC range.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K1 lands.
pub fn integer(value: &BigInt) -> Result<Key, Error> {
    let _ = value;
    Err(Error::not_ported(AREA))
}

/// The value that is exactly `key`. Base body of the
/// [`atom`](crate::dialect::Dialect::atom) hook.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K1 lands.
pub fn atom(cx: &mut Cx<'_>, key: &Key) -> Result<Value, Error> {
    let _ = (cx, key);
    Err(Error::not_ported(AREA))
}

/// The single key of a ground scalar.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K1 lands.
pub fn key(cx: &mut Cx<'_>, value: &Value) -> Result<Key, Error> {
    let _ = (cx, value);
    Err(Error::not_ported(AREA))
}

/// The value a bound variable takes for `key`.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K1 lands.
pub fn bound_value(cx: &mut Cx<'_>, key: &Key) -> Result<Value, Error> {
    let _ = (cx, key);
    Err(Error::not_ported(AREA))
}

/// The members of a constant set in `repr` order. Base body of the
/// [`static_set`](crate::dialect::Dialect::static_set) hook.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K1 lands.
pub fn static_set(cx: &mut Cx<'_>, value: &Value) -> Result<Vec<Key>, Error> {
    let _ = (cx, value);
    Err(Error::not_ported(AREA))
}

/// `value` as a Boolean expression. Base body of the
/// [`boolean`](crate::dialect::Dialect::boolean) hook.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K1 lands.
pub fn boolean(cx: &mut Cx<'_>, value: &Value) -> Result<Bdd, Error> {
    let _ = (cx, value);
    Err(Error::not_ported(AREA))
}

/// A Boolean expression as a Boolean-valued scalar.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K1 lands.
pub fn boolean_atom(cx: &mut Cx<'_>, value: &Bdd) -> Result<Value, Error> {
    let _ = (cx, value);
    Err(Error::not_ported(AREA))
}

/// Refuses a mixed scalar comparison that the nominal TLC profile can
/// reject.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K1 lands.
pub fn comparable(groups: &[&[Key]]) -> Result<(), Error> {
    let _ = groups;
    Err(Error::not_ported(AREA))
}

/// Whether `left` equals `right`. Base body of the
/// [`same`](crate::dialect::Dialect::same) hook; it compares members through
/// [`dialect::same`](crate::dialect::same).
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K1 lands.
pub fn same(cx: &mut Cx<'_>, left: &Value, right: &Value) -> Result<Bdd, Error> {
    let _ = (cx, left, right);
    Err(Error::not_ported(AREA))
}

/// Whether `left` is a subset of `right`.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K1 lands.
pub fn subset(cx: &mut Cx<'_>, left: &Value, right: &Value) -> Result<Bdd, Error> {
    let _ = (cx, left, right);
    Err(Error::not_ported(AREA))
}

/// Whether `value` is in `space`. Base body of the
/// [`contains`](crate::dialect::Dialect::contains) hook.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K1 lands.
pub fn contains(cx: &mut Cx<'_>, value: &Value, space: &Value) -> Result<Bdd, Error> {
    let _ = (cx, value, space);
    Err(Error::not_ported(AREA))
}

/// `IF cond THEN then ELSE other` on values of one kind.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K1 lands.
pub fn select(cx: &mut Cx<'_>, cond: &Bdd, then: &Value, other: &Value) -> Result<Value, Error> {
    let _ = (cx, cond, then, other);
    Err(Error::not_ported(AREA))
}
