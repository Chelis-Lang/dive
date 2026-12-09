//! The decision-diagram manager of one session.
//!
//! A session has one [`Manager`]. Every state bit `b<i>` and its next-state
//! twin `b<i>_next` are declared when the manager is created, interleaved, so
//! each revision of a session sees the same variable order and handles from
//! different revisions compare exactly. That is what multi-revision reuse
//! rests on.
//!
//! Slice F3 fills this file: the constructor, the fallible helpers
//! (`conjunction`, `any`, `encoding`, `domain`, `assignment`) and their use
//! of [`dive_bdd`]. Ported from `scripts/symbolic/finite_relation.py` and the
//! manager handling of `scripts/symbolic/engine.py`.

use dive_bdd::{BddManager, NativeBdd, NativeManager, Var};

use crate::error::Error;
use crate::limits::Limits;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "BDD manager session";

/// A Boolean function over the state bits of a session.
pub type Bdd = NativeBdd;

/// One state bit: position `i` in the model's `variables`, named `b<i>` by
/// the Python engine.
///
/// ```
/// use dive_symbolic::bdd::Bit;
///
/// assert_eq!(Bit(3).current().index(), 6);
/// assert_eq!(Bit(3).next().index(), 7);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Bit(pub u32);

impl Bit {
    /// The manager variable that holds this bit in the current state.
    #[must_use]
    pub const fn current(self) -> Var {
        Var::new(self.0 * 2)
    }

    /// The manager variable that holds this bit in the next state.
    #[must_use]
    pub const fn next(self) -> Var {
        Var::new(self.0 * 2 + 1)
    }
}

/// The manager of one session.
pub struct Manager {
    native: NativeManager,
}

impl Manager {
    /// A manager with every bit pair of the session declared.
    ///
    /// # Errors
    ///
    /// [`Error::NotPorted`] until slice F3 lands.
    pub fn new(limits: &Limits) -> Result<Self, Error> {
        let _ = limits;
        Err(Error::not_ported(AREA))
    }

    /// The underlying manager.
    #[must_use]
    pub fn native(&self) -> &NativeManager {
        &self.native
    }

    /// The underlying manager, for operations.
    pub fn native_mut(&mut self) -> &mut NativeManager {
        &mut self.native
    }

    /// The constant function `value`.
    #[must_use]
    pub fn constant(&self, value: bool) -> Bdd {
        self.native.constant(value)
    }

    /// The function that is `bit`'s value in the current state: the Python
    /// engine's `self.b.var(name)`.
    ///
    /// # Errors
    ///
    /// [`Error::NotPorted`] until slice F3 lands.
    pub fn current(&mut self, bit: Bit) -> Result<Bdd, Error> {
        let _ = bit;
        Err(Error::not_ported(AREA))
    }

    /// The conjunction of `terms`, true when there are none.
    ///
    /// # Errors
    ///
    /// [`Error::NotPorted`] until slice F3 lands.
    pub fn conjunction<'a>(
        &mut self,
        terms: impl IntoIterator<Item = &'a Bdd>,
    ) -> Result<Bdd, Error> {
        let _ = terms.into_iter();
        Err(Error::not_ported(AREA))
    }

    /// The disjunction of `terms`, false when there are none.
    ///
    /// # Errors
    ///
    /// [`Error::NotPorted`] until slice F3 lands.
    pub fn any<'a>(&mut self, terms: impl IntoIterator<Item = &'a Bdd>) -> Result<Bdd, Error> {
        let _ = terms.into_iter();
        Err(Error::not_ported(AREA))
    }
}
