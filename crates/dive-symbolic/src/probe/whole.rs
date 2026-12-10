//! Probe events of the whole-values model.
//!
//! The model reports each stage here, as [`bind`](crate::probe::bind)
//! does for the bit-level model; the protocol is described in
//! [`crate::probe`]. `whole.alphabets[i]` and `variables[i]` follow the
//! bind, `init`, `effects[i]`, `partitions[i]` and `whole.checks` the
//! search's set-up, and `layer[d]` its return.

use dive_bdd::BddManager as _;

use crate::bdd::{Bdd, Bit, Manager};
use crate::error::Error;
use crate::probe::{Probe, encode};
use crate::pyjson::Json;
use crate::report::Row;
use crate::whole::branches::Action;
use crate::whole::search::State;

/// The stages only this area emits, in rank order
/// ([`ORDER`](crate::probe::ORDER)).
pub const STAGES: &[&str] = &["whole.alphabets", "whole.checks"];

fn name(manager: &Manager, var: dive_bdd::Var) -> Result<Json, Error> {
    manager
        .name(var)
        .map(Json::from)
        .ok_or_else(|| Error::Bug("a diagram reads an unnamed bit".to_owned()))
}

/// `whole.alphabets[i]`: one event per variable in variable order, its bit
/// names and its alphabet in code order.
///
/// # Errors
///
/// [`Error::Bug`] for a bit the manager does not declare.
pub fn alphabets(model: &State, probe: &mut dyn Probe) -> Result<(), Error> {
    if !probe.enabled() {
        return Ok(());
    }
    let alphabets = model.alphabets();
    for (index, domain) in alphabets {
        let bits = model
            .bits
            .get(&index)
            .ok_or_else(|| Error::Bug("a variable without bits".to_owned()))?;
        let mut names = Vec::with_capacity(bits.len());
        for bit in bits {
            names.push(name(&model.manager, bit.current())?);
        }
        let mut fields = Row::new();
        fields
            .insert(
                "variable",
                model.names.get(index).map_or("", String::as_str),
            )
            .insert("bits", Json::Array(names))
            .insert(
                "values",
                Json::Array(
                    domain
                        .iter()
                        .map(crate::whole::value::WValue::plain)
                        .collect(),
                ),
            );
        probe.event("whole.alphabets", &fields);
    }
    Ok(())
}

/// `variables[i]`: one event per state bit in allocation order; the group
/// is the bit's variable and no bit has a symmetry role.
///
/// # Errors
///
/// [`Error::Bug`] for a bit the manager does not declare.
pub fn variables(model: &State, probe: &mut dyn Probe) -> Result<(), Error> {
    if !probe.enabled() {
        return Ok(());
    }
    for (position, (bit_name, group)) in model.variables.iter().zip(&model.groups).enumerate() {
        let bit = Bit(u32::try_from(position).map_err(|_| Error::Bug("a bit".to_owned()))?);
        let level = |var| {
            model
                .manager
                .native()
                .level_of_var(var)
                .ok_or_else(|| Error::Bug(format!("state bit {bit_name} is not declared")))
        };
        let mut fields = Row::new();
        fields
            .insert("name", bit_name.as_str())
            .insert("level", u64::from(level(bit.current())?))
            .insert("next_level", u64::from(level(bit.next())?))
            .insert("group", *group)
            .insert("role", Json::Null);
        probe.event("variables", &fields);
    }
    Ok(())
}

/// `init`: the initial states.
///
/// # Errors
///
/// A stop.
pub fn init(manager: &mut Manager, probe: &mut dyn Probe, initial: &Bdd) -> Result<(), Error> {
    if !probe.enabled() {
        return Ok(());
    }
    let initial = encode::function(manager, probe, initial)?;
    let mut fields = Row::new();
    fields.insert("initial", initial);
    probe.event("init", &fields);
    Ok(())
}

/// `effects[i]` for each action, its guard and its bit updates; then
/// `partitions[i]`, each action's own relation partitions; then
/// `whole.checks`, the successor obligations.
///
/// # Errors
///
/// A stop.
pub fn obligations(
    manager: &mut Manager,
    probe: &mut dyn Probe,
    actions: &[Action],
    checks: &[(String, Bdd)],
) -> Result<(), Error> {
    if !probe.enabled() {
        return Ok(());
    }
    for action in actions {
        let guard = encode::function(manager, probe, &action.image.guard)?;
        let update = encode::bits(
            manager,
            probe,
            action
                .updates
                .iter()
                .map(|(bit, value)| (bit.current(), value)),
        )?;
        let mut fields = Row::new();
        fields.insert("guard", guard).insert("update", update);
        probe.event("effects", &fields);
    }
    probe.stage("partitions");
    for (index, action) in actions.iter().enumerate() {
        let mut relations = Vec::with_capacity(action.image.parts.len());
        for part in &action.image.parts {
            let relation = encode::function(manager, probe, &part.relation)?;
            let mut quantify = Vec::with_capacity(part.quantify.len());
            for var in &part.quantify {
                quantify.push(name(manager, *var)?);
            }
            let mut rename = Vec::with_capacity(part.rename.len());
            for (primed, current) in &part.rename {
                rename.push(Json::Array(vec![
                    name(manager, *primed)?,
                    name(manager, *current)?,
                ]));
            }
            relations.push(Json::object([
                ("relation", relation),
                ("quantify", Json::Array(quantify)),
                ("rename", Json::Array(rename)),
            ]));
        }
        let mut fields = Row::new();
        fields
            .insert("effects", Json::Array(vec![Json::from(index)]))
            .insert("parts", Json::Array(relations));
        probe.event("partitions", &fields);
    }
    let mut listed = Vec::with_capacity(checks.len());
    for (check, test) in checks {
        listed.push(Json::Array(vec![
            Json::from(check.as_str()),
            encode::function(manager, probe, test)?,
        ]));
    }
    let mut fields = Row::new();
    fields.insert("checks", Json::Array(listed));
    probe.event("whole.checks", &fields);
    Ok(())
}

/// `layer[d]`: each layer of the search with the states reached up to it.
///
/// # Errors
///
/// A stop.
pub fn layers(manager: &mut Manager, probe: &mut dyn Probe, layers: &[Bdd]) -> Result<(), Error> {
    if !probe.enabled() {
        return Ok(());
    }
    let mut reached: Option<Bdd> = None;
    for layer in layers {
        let union = match &reached {
            None => layer.clone(),
            Some(before) => manager.or(before, layer)?,
        };
        let frontier = encode::function(manager, probe, layer)?;
        let total = encode::function(manager, probe, &union)?;
        let mut fields = Row::new();
        fields.insert("frontier", frontier).insert("reached", total);
        probe.event("layer", &fields);
        reached = Some(union);
    }
    Ok(())
}
