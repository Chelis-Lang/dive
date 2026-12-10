//! Probe events of symbolic paths.
//!
//! A symbolic path reports each exact-depth layer as it is computed
//! (`layer[d]`, the initial states at 0) and each image of its k-induction
//! chain (`induction[d]`), with the states as `frontier`. The protocol is
//! described in [`crate::probe`].

use crate::bdd::Bdd;
use crate::error::Error;
use crate::model::Cx;
use crate::probe::encode;
use crate::report::Row;

/// The stages only this area emits, in rank order
/// ([`ORDER`](crate::probe::ORDER)).
pub const STAGES: &[&str] = &["induction"];

/// One event of `stage` with `states` as its `frontier`.
fn frontier(cx: &mut Cx<'_>, stage: &'static str, states: &Bdd) -> Result<(), Error> {
    if !cx.probe.enabled() {
        return Ok(());
    }
    let encoded = encode::function(cx.manager, cx.probe, states)?;
    let mut fields = Row::new();
    fields.insert("frontier", encoded);
    cx.probe.event(stage, &fields);
    Ok(())
}

/// `layer[d]`: the states at exactly depth `d`.
///
/// # Errors
///
/// A stop, or [`Error::Bug`] for a handle of another manager.
pub fn layer(cx: &mut Cx<'_>, states: &Bdd) -> Result<(), Error> {
    frontier(cx, "layer", states)
}

/// `induction[d]`: the image of step `d + 1` of the induction chain.
///
/// # Errors
///
/// A stop, or [`Error::Bug`] for a handle of another manager.
pub fn induction(cx: &mut Cx<'_>, states: &Bdd) -> Result<(), Error> {
    frontier(cx, "induction", states)
}
