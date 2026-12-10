//! Probe events of set-domain refinement.
//!
//! A refined pass reports the admitted closure it keeps for the next
//! revision here, after any `layer` events of its search. The `grow` and
//! `retry` events of a pass that starts again are the driver's
//! ([`Probe::attempt`](crate::probe::Probe::attempt)); the protocol is
//! described in [`crate::probe`].

use crate::bdd::Bdd;
use crate::error::Error;
use crate::model::Cx;
use crate::probe::encode;
use crate::report::Row;

/// The stages only this area emits, in rank order
/// ([`ORDER`](crate::probe::ORDER)).
pub const STAGES: &[&str] = &["closure"];

/// `closure`: the admitted states a refined pass reached and the depth it
/// reports.
///
/// # Errors
///
/// A stop, or [`Error::Bug`] for a handle of another manager.
pub fn closure(cx: &mut Cx<'_>, reached: &Bdd, depth: usize) -> Result<(), Error> {
    if !cx.probe.enabled() {
        return Ok(());
    }
    let reached = encode::function(cx.manager, cx.probe, reached)?;
    let mut fields = Row::new();
    fields.insert("reached", reached).insert("depth", depth);
    cx.probe.event("closure", &fields);
    Ok(())
}
