//! Finite scalar keys and their Python `repr` order.
//!
//! The Python engine sorts function indices, set members and layout paths
//! with `sorted(..., key=repr)`. The static variable order and every count
//! derived from it depend on that order, so the port reproduces `repr` for
//! the key alphabet exactly.
//!
//! Slice F1 fills [`repr`] and [`compare`] from CPython-generated vectors.
//! Ported from `scripts/symbolic/engine.py` (`literal`, `integer`, `padding`
//! and every `sorted(..., key=repr)`).

use std::cmp::Ordering;

use crate::error::Error;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "Python repr order";

/// One finite scalar: an alternative of an atom, a member of a set or an
/// index of a function.
///
/// The Python engine writes a model value as a bare `str` and every other
/// kind as a tagged tuple; the variants follow that alphabet.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// A model value, by name (Python `'a'`). The name of a state variable
    /// at the head of a layout path is written the same way.
    Model(String),
    /// A TLA+ string (Python `('string', 'a')`).
    Str(String),
    /// An integer in the nominal TLC range (Python `('int', 1)`).
    Int(i64),
    /// A Boolean (Python `('boolean', True)`).
    Bool(bool),
    /// A record, fields sorted by name (Python `('record', (('f', k), ...))`).
    Record(Vec<(String, Key)>),
    /// A tuple (Python `('tuple', (k, ...))`).
    Tuple(Vec<Key>),
    /// A finite set of scalars in `repr` order (Python `('subset', (k, ...))`).
    Subset(Vec<Key>),
    /// A spare bit pattern of a scalar field (Python `('padding', i)`).
    Padding(usize),
}

impl Key {
    /// Whether this is a spare bit pattern: the Python engine's `padding`.
    ///
    /// ```
    /// use dive_symbolic::pyrepr::Key;
    ///
    /// assert!(Key::Padding(3).is_padding());
    /// assert!(!Key::Int(3).is_padding());
    /// ```
    #[must_use]
    pub fn is_padding(&self) -> bool {
        matches!(self, Self::Padding(_))
    }
}

/// Python's `repr` of a key.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice F1 lands.
pub fn repr(key: &Key) -> Result<String, Error> {
    let _ = key;
    Err(Error::not_ported(AREA))
}

/// The order of `sorted(..., key=repr)` on two keys.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice F1 lands.
pub fn compare(left: &Key, right: &Key) -> Result<Ordering, Error> {
    let _ = (left, right);
    Err(Error::not_ported(AREA))
}
