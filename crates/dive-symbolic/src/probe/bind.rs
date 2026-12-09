//! Probe events of the bind pipeline.
//!
//! One emitter per stage of `SourceModel.__init__`, called by
//! [`bind::source_model`](crate::bind::source_model) and
//! [`bind::bound`](crate::bind::bound) at the point where the Python probe
//! (`scripts/symbolic/differential/probe.py`, class `Probed`) emits the
//! event. The fields of each stage are in the protocol's stage table. An
//! emitter does nothing when the probe is not [enabled](Probe::enabled).
//!
//! The slice that ports the step a stage reports writes its emitter here:
//! K1 `constants`; K2 `assume` and `spec`; K3 `layout.types`,
//! `layout.leaves` and `variables`; K4 `init`, `constraint`, `property` and
//! `witness`; K5 `effects` and `partitions`.

use crate::bdd::Bdd;
use crate::error::Error;
use crate::model::{Assigned, Bits, Cx, Types};
use crate::probe::{Probe, unported};
use crate::value::Value;

/// The stages of this area, in pipeline order.
pub const STAGES: &[&str] = &[
    "constants",
    "assume",
    "spec",
    "layout.types",
    "layout.leaves",
    "variables",
    "init",
    "constraint",
    "property",
    "witness",
    "effects",
    "partitions",
];

fn pending(probe: &mut dyn Probe, area: &'static str) -> Result<(), Error> {
    unported(&*probe, area)
}

/// `constants`: the model's constants and overrides as engine values.
///
/// # Errors
///
/// [`Error::NotPorted`] under a probe, until slice K1 lands.
pub fn constants(cx: &mut Cx<'_>) -> Result<(), Error> {
    pending(cx.probe, "probe event constants")
}

/// `assume[i]`: the name and the value of one `ASSUME`, before it is
/// required to hold.
///
/// # Errors
///
/// [`Error::NotPorted`] under a probe, until slice K2 lands.
pub fn assume(cx: &mut Cx<'_>, name: &str, value: &Value) -> Result<(), Error> {
    let _ = (name, value);
    pending(cx.probe, "probe event assume")
}

/// `spec`: the checked `SPECIFICATION`, or none.
///
/// # Errors
///
/// [`Error::NotPorted`] under a probe, until slice K2 lands.
pub fn spec(cx: &mut Cx<'_>, name: Option<&str>) -> Result<(), Error> {
    let _ = name;
    pending(cx.probe, "probe event spec")
}

/// `layout.types`: the bound of each variable as allocation receives it,
/// the permuted model values, and the model's `whole_domains`.
///
/// # Errors
///
/// [`Error::NotPorted`] under a probe, until slice K3 lands.
pub fn layout_types(cx: &mut Cx<'_>, types: &Types, atoms: &[String]) -> Result<(), Error> {
    let _ = (types, atoms);
    pending(cx.probe, "probe event layout.types")
}

/// `layout.leaves[i]`: one event per field of the model's layout, in
/// allocation order.
///
/// # Errors
///
/// [`Error::NotPorted`] under a probe, until slice K3 lands.
pub fn layout_leaves(cx: &mut Cx<'_>) -> Result<(), Error> {
    pending(cx.probe, "probe event layout.leaves")
}

/// `variables[i]`: one event per state bit, in allocation order.
///
/// # Errors
///
/// [`Error::NotPorted`] under a probe, until slice K3 lands.
pub fn variables(cx: &mut Cx<'_>) -> Result<(), Error> {
    pending(cx.probe, "probe event variables")
}

/// `init`: the initial states, the generated count and the members `Init`
/// needs outside a narrowed field.
///
/// # Errors
///
/// [`Error::NotPorted`] under a probe, until slice K4 lands.
pub fn init(cx: &mut Cx<'_>) -> Result<(), Error> {
    pending(cx.probe, "probe event init")
}

/// `constraint`: the model's constraint.
///
/// # Errors
///
/// [`Error::NotPorted`] under a probe, until slice K4 lands.
pub fn constraint(cx: &mut Cx<'_>) -> Result<(), Error> {
    pending(cx.probe, "probe event constraint")
}

/// `property[i]`: one event per entry of the model's properties.
///
/// # Errors
///
/// [`Error::NotPorted`] under a probe, until slice K4 lands.
pub fn properties(cx: &mut Cx<'_>) -> Result<(), Error> {
    pending(cx.probe, "probe event property")
}

/// `witness[i]`: one enumerated action witness: its guard, the variables it
/// assigns in assignment order, and the bits it changes.
///
/// # Errors
///
/// [`Error::NotPorted`] under a probe, until slice K4 lands.
pub fn witness(
    cx: &mut Cx<'_>,
    guard: &Bdd,
    assigned: &Assigned,
    change: &Bits,
) -> Result<(), Error> {
    let _ = (guard, assigned, change);
    pending(cx.probe, "probe event witness")
}

/// `effects[i]`: one event per entry of the model's merged action list.
///
/// # Errors
///
/// [`Error::NotPorted`] under a probe, until slice K5 lands.
pub fn effects(cx: &mut Cx<'_>) -> Result<(), Error> {
    pending(cx.probe, "probe event effects")
}

/// `partitions[i]`: one event per distinct effect, with the image relations
/// built for it.
///
/// # Errors
///
/// [`Error::NotPorted`] under a probe, until slice K5 lands.
pub fn partitions(cx: &mut Cx<'_>) -> Result<(), Error> {
    pending(cx.probe, "probe event partitions")
}
