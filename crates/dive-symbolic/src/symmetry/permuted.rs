//! Value-permutation symmetry: the `permuted` dialect.
//!
//! When swapping index bits cannot represent the group action, the model
//! is bound without symmetry and each generator is proved to preserve it
//! as a permutation of encoded values. Counts are then orbit counts over
//! the whole group. The dialect overrides `counts` and
//! `same_encoding_and_admission`.
//!
//! Slice E4 fills this file. Ported from `scripts/symbolic/engine.py`
//! (`PermutedModel`).

use crate::bdd::Manager;
use crate::bind::Request;
use crate::error::Error;
use crate::limits::Limits;
use crate::model::Bound;
use crate::probe::Probe;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "value-permutation symmetry";

/// Binds `request` under value-permutation symmetry: the retry of
/// [`bind::step`](crate::bind::step). As the outermost binder it frames the
/// bind for the probe: [`Probe::begin`] with `permuted` first, the source
/// pipeline through [`bind::source_model`](crate::bind::source_model) on
/// the document without its symmetry, its own proof of each generator,
/// [`bind::bound`](crate::bind::bound), then the `permutations` events.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice E4 lands.
pub fn bind(
    manager: &mut Manager,
    request: &Request<'_>,
    limits: &Limits,
    probe: &mut dyn Probe,
) -> Result<Bound, Error> {
    let _ = (manager, request, limits, probe);
    Err(Error::not_ported(AREA))
}
