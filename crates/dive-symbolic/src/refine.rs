//! Set-domain refinement.
//!
//! A set field wider than 256 members starts with only the members it is
//! known to need. A search that emits another member reports it
//! ([`Error::Grow`]) and the revision is bound again with the larger
//! domain, until a pass closes. The Python engine runs each pass in a
//! child process; here the passes are a loop around
//! [`Session::attempt`].
//!
//! Slice E7 fills this file. Ported from `scripts/symbolic/engine.py`
//! (`refined_search`, `refine_one`, `recheck_refined`, `check_refined_layers`,
//! `refined_reachability`, `recheck_effects`).

use crate::error::{Coord, Error};
use crate::input::SymbolicInput;
use crate::model::{Bound, Cx, Types};
use crate::probe::Probe;
use crate::pyjson::Json;
use crate::report::Row;
use crate::session::{Options, Session, Step};
use crate::witness::Trace;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "set-domain refinement";

/// What refinement carries from one revision to the next.
#[derive(Clone, Debug, Default)]
pub struct State {
    /// The members the last successful revision kept: the next one's hints.
    pub hints: Vec<Coord>,
}

/// Narrows every set bound of more than 256 members to the members in
/// `learned`, and records the full domain in the model's `whole_domains`:
/// the refinement block of `SourceModel.__init__`.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice E7 lands.
pub fn narrow(cx: &mut Cx<'_>, types: &mut Types, learned: &[Coord]) -> Result<(), Error> {
    let _ = (cx, types, learned);
    Err(Error::not_ported(AREA))
}

/// Checks one revision under refinement: the growth passes around
/// [`Session::attempt`], and the row with its refinement fields.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice E7 lands.
pub fn step(
    session: &mut Session,
    input: &SymbolicInput,
    options: &Options,
    probe: &mut dyn Probe,
) -> Result<Step, Error> {
    let _ = (session, input, options, probe);
    Err(Error::not_ported(AREA))
}

/// One refined pass over the model, after `previous` when there is one.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice E7 lands.
pub fn recheck(
    cx: &mut Cx<'_>,
    previous: Option<&Bound>,
    keep_layers: bool,
) -> Result<(Row, Option<Trace>), Error> {
    let _ = (cx, previous, keep_layers);
    Err(Error::not_ported(AREA))
}

/// The members each narrowed field kept, in `repr` order.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice E7 lands.
pub fn domain_members(cx: &mut Cx<'_>) -> Result<Json, Error> {
    let _ = cx;
    Err(Error::not_ported(AREA))
}
