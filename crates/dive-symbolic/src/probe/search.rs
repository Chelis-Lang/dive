//! Probe events of the layered search.
//!
//! The search reports its layers here once it returns, as
//! [`bind`](crate::probe::bind) reports the stages of a bind; slice K6
//! writes the emitter. `result` and `trace` are the driver's: it hands the
//! row and the counterexample candidate a search returned to
//! [`Stream::row`](crate::probe::Stream::row). The protocol is described in
//! [`crate::probe`].

use crate::bdd::Bdd;
use crate::error::Error;
use crate::model::Cx;
use crate::probe::unported;

/// The stages only this area emits, in rank order
/// ([`ORDER`](crate::probe::ORDER)).
pub const STAGES: &[&str] = &["layer", "result", "trace"];

/// `layer[d]`: one event per layer the model holds when its search returns,
/// with the states reached up to it.
///
/// # Errors
///
/// [`Error::NotPorted`] under a probe, until slice K6 lands.
pub fn layers(cx: &mut Cx<'_>, layers: &[Bdd]) -> Result<(), Error> {
    let _ = layers;
    unported(&*cx.probe, "probe event layer")
}
