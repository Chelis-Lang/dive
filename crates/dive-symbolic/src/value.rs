//! The values an expression denotes over the finite layout.
//!
//! A Boolean expression is a diagram. A scalar is an [`Atom`]: each
//! alternative with the condition under which it is the value. A set is
//! [`Members`]: each candidate with the condition under which it belongs. A
//! function is a map from ground indices to values. [`FunctionSpace`] and
//! [`PowerSet`] only bound a layout or a membership test.
//!
//! The data types are fixed here because the [`Dialect`](crate::dialect)
//! hooks and the evaluator dispatch name them. Compound values are shared by
//! reference: the Python engine skips an assignment when the assigned value
//! *is* the current-state value, and `Rc::ptr_eq` keeps that test. Slice K1
//! adds the operations (`scripts/symbolic/engine.py` lines 48-82).

use std::rc::Rc;

use num_bigint::BigInt;

use crate::bdd::Bdd;
use crate::ordered::OrderedMap;
use crate::pyrepr::Key;

/// What is known about the raw enumeration of a set that `Init` membership
/// walks, independently of its characteristic function.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Enumeration {
    /// The enumeration may repeat a member.
    #[default]
    Unproved,
    /// The enumeration yields each member once.
    Unique,
    /// A literal or an interval: normalised, and it also takes eager set
    /// operations with other reducible sets.
    Reducible,
}

/// A scalar: each alternative with the condition under which it is the value.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Atom(pub OrderedMap<Key, Bdd>);

/// A finite set: each candidate member with the condition under which it
/// belongs. Equality compares the candidates and their conditions only, as
/// the Python `dict` subclass does.
#[derive(Clone, Debug, Default)]
pub struct Members {
    /// The candidates in insertion order.
    pub items: OrderedMap<Key, Bdd>,
    /// What is known about the set's raw enumeration.
    pub enumeration: Enumeration,
}

impl PartialEq for Members {
    fn eq(&self, other: &Self) -> bool {
        self.items == other.items
    }
}

impl Eq for Members {}

/// A function with a ground domain.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Function(pub OrderedMap<Key, Value>);

/// `[domain -> codomain]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FunctionSpace {
    /// The domain.
    pub domain: Value,
    /// The codomain.
    pub codomain: Value,
}

/// `SUBSET domain`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PowerSet {
    /// The set whose subsets these are.
    pub domain: Value,
}

/// A projected integer counter's assignment in a property proof: a constant,
/// or an increment of the counter's own value.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct IntegerUpdate {
    /// Whether `value` is added to the current value.
    pub relative: bool,
    /// The constant or the increment.
    pub value: BigInt,
}

/// The value of an expression.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    /// A Boolean expression.
    Bool(Bdd),
    /// A scalar.
    Atom(Rc<Atom>),
    /// A finite set.
    Members(Rc<Members>),
    /// A function.
    Function(Rc<Function>),
    /// A set of functions.
    FunctionSpace(Rc<FunctionSpace>),
    /// A powerset.
    PowerSet(Rc<PowerSet>),
    /// A projected counter's assignment (property proof only).
    IntegerUpdate(IntegerUpdate),
}

impl Value {
    /// Whether both are the same object: Python's `is`. Booleans compare by
    /// function, because a diagram handle is its identity.
    ///
    /// ```
    /// use std::rc::Rc;
    /// use dive_symbolic::value::{Atom, Value};
    ///
    /// let atom = Rc::new(Atom::default());
    /// let value = Value::Atom(Rc::clone(&atom));
    /// assert!(value.is(&Value::Atom(atom)));
    /// assert!(!value.is(&Value::Atom(Rc::new(Atom::default()))));
    /// ```
    #[must_use]
    pub fn is(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Bool(left), Self::Bool(right)) => left == right,
            (Self::Atom(left), Self::Atom(right)) => Rc::ptr_eq(left, right),
            (Self::Members(left), Self::Members(right)) => Rc::ptr_eq(left, right),
            (Self::Function(left), Self::Function(right)) => Rc::ptr_eq(left, right),
            (Self::FunctionSpace(left), Self::FunctionSpace(right)) => Rc::ptr_eq(left, right),
            (Self::PowerSet(left), Self::PowerSet(right)) => Rc::ptr_eq(left, right),
            _ => false,
        }
    }
}
