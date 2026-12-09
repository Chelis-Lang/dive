//! Probe events of the layered search.
//!
//! The search reports its layers here once it returns, as
//! [`bind`](crate::probe::bind) reports the stages of a bind. `result` and
//! `trace` are the driver's: it hands the row and the counterexample
//! candidate a search returned to [`Stream::row`](crate::probe::Stream::row).
//! The protocol is described in [`crate::probe`].

use crate::bdd::Bdd;
use crate::error::Error;
use crate::model::Cx;
use crate::probe::encode;
use crate::report::Row;

/// The stages only this area emits, in rank order
/// ([`ORDER`](crate::probe::ORDER)).
pub const STAGES: &[&str] = &["layer", "result", "trace"];

/// `layer[d]`: one event per layer the model holds when its search returns,
/// with the states reached up to it. On a violation the layers end at the
/// violating one. The stage in progress is `result` afterwards.
///
/// # Errors
///
/// A stop, or [`Error::Bug`] for a handle of another manager.
pub fn layers(cx: &mut Cx<'_>, layers: &[Bdd]) -> Result<(), Error> {
    if !cx.probe.enabled() {
        return Ok(());
    }
    let mut reached: Option<Bdd> = None;
    for layer in layers {
        let union = match &reached {
            None => layer.clone(),
            Some(before) => cx.manager.or(before, layer)?,
        };
        let frontier = encode::function(cx.manager, cx.probe, layer)?;
        let total = encode::function(cx.manager, cx.probe, &union)?;
        let mut fields = Row::new();
        fields.insert("frontier", frontier).insert("reached", total);
        cx.probe.event("layer", &fields);
        reached = Some(union);
    }
    cx.probe.stage("result");
    Ok(())
}
