//! Probe events of property proofs.
//!
//! The proof reports its support, each induction check and each closure
//! sweep here; the bind's stages are [`bind`](crate::probe::bind)'s and
//! the witness's layers [`search`](crate::probe::search)'s. The protocol is
//! described in [`crate::probe`].

use std::collections::BTreeSet;

use dive_bdd::Var;

use crate::bdd::Bdd;
use crate::error::Error;
use crate::model::Cx;
use crate::probe::encode;
use crate::property::certify::Certified;
use crate::pyjson::Json;
use crate::report::Row;

/// The stages only this area emits, in rank order
/// ([`ORDER`](crate::probe::ORDER)).
pub const STAGES: &[&str] = &["support", "certify", "sweep"];

/// `support`: the property's cone of influence, bit names by level. The
/// stage in progress is `certify` afterwards.
///
/// # Errors
///
/// [`Error::Bug`] for a variable the manager does not name.
pub fn support(cx: &mut Cx<'_>, relevant: &BTreeSet<Var>) -> Result<(), Error> {
    if cx.probe.enabled() {
        let mut bits = Vec::with_capacity(relevant.len());
        for var in relevant {
            let name = cx
                .manager
                .name(*var)
                .ok_or_else(|| Error::Bug("a support bit has no name".to_owned()))?;
            bits.push(Json::from(name));
        }
        let mut fields = Row::new();
        fields.insert("bits", Json::Array(bits));
        cx.probe.event("support", &fields);
    }
    cx.probe.stage("certify");
    Ok(())
}

/// `certify[k]`: one induction check of `candidate` with `checked`
/// obligations reused, and what it found.
///
/// # Errors
///
/// A stop.
pub fn certify(
    cx: &mut Cx<'_>,
    candidate: &Bdd,
    checked: usize,
    found: &Certified,
) -> Result<(), Error> {
    if !cx.probe.enabled() {
        return Ok(());
    }
    let candidate = encode::function(cx.manager, cx.probe, candidate)?;
    let mut fields = Row::new();
    fields
        .insert("candidate", candidate)
        .insert("checked", checked)
        .insert("failed", found.failed.clone())
        .insert("obligations", found.actions.as_ref().map(Vec::len));
    cx.probe.event("certify", &fields);
    Ok(())
}

/// `sweep[n]`: the states closure sweep `n` checks.
///
/// # Errors
///
/// A stop.
pub fn sweep(cx: &mut Cx<'_>, reached: &Bdd) -> Result<(), Error> {
    if !cx.probe.enabled() {
        return Ok(());
    }
    let reached = encode::function(cx.manager, cx.probe, reached)?;
    let mut fields = Row::new();
    fields.insert("reached", reached);
    cx.probe.event("sweep", &fields);
    Ok(())
}
