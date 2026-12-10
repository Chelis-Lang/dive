//! Whole-values predicate files.
//!
//! A successful whole-values search that is retained can be written as a
//! predicate file: the reached states as `induction.encode`'s node list
//! over the model's bits, with format [`formats::WHOLE_PREDICATE`] and the
//! digest of the layout that gives those bits their meaning ([`layout_digest`]).
//! With a proof key the file also carries a [`seal`](super::seal) of
//! everything the model was bound to except its invariants. [`verify`]
//! checks such a file for induction against a freshly bound model; a valid
//! seal stands in for the transition obligations, so an edit that only
//! changes the invariants is checked without an image.
//!
//! Ported from `scripts/symbolic/finite_values.py` (`layout_digest`,
//! `save_predicate`, `verify_predicate`).

use super::branches;
use super::eval;
use super::search::{Model, State};
use crate::error::{Error, require};
use crate::formats;
use crate::predicate;
use crate::pyjson::{self, Json};
use crate::seal;

/// The area this module covers.
pub const AREA: &str = "whole-values predicates";

/// The most nodes a whole-values predicate may have.
pub const MAX_NODES: usize = 750_000;

/// The obligation a file fails when it was written for another layout, or
/// holds states outside the alphabets.
pub const ENCODING: &str = "whole-value encoding";

/// Refusal: the file to write has more than [`predicate::MAX_BYTES`] bytes.
pub const FILE_LIMIT: &str = "whole-value predicate exceeds the file limit";

/// The obligation a file fails when an initial state is outside it.
pub const INIT_INCLUSION: &str = "Init inclusion";

/// The obligation a file fails when a successor of one of its states is
/// outside it.
pub const NEXT_CLOSURE: &str = "Next closure";

/// The outcome of checking a whole-values predicate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verified {
    /// The obligation that failed, if any.
    pub failed: Option<String>,
    /// Whether a valid seal stood in for the transition obligations.
    pub authorized: bool,
}

impl Verified {
    fn failed(name: &str) -> Self {
        Self {
            failed: Some(name.to_owned()),
            authorized: false,
        }
    }
}

/// `layout_digest`: the SHA-256 of the packed `[name, bit names, values]`
/// rows of the variables, in the order the layout names them, each value
/// in its `order` form ([`WValue::plain`](super::value::WValue::plain)).
///
/// # Errors
///
/// [`Error::Bug`] for a variable without bits.
pub fn layout_digest(model: &State) -> Result<String, Error> {
    let mut rows = Vec::with_capacity(model.domains.len());
    for (index, domain) in model.domains.iter() {
        let bits = model
            .bits
            .get(index)
            .ok_or_else(|| Error::Bug("a variable without bits".to_owned()))?;
        let mut names = Vec::with_capacity(bits.len());
        for bit in bits {
            let name = usize::try_from(bit.0)
                .ok()
                .and_then(|at| model.variables.get(at))
                .ok_or_else(|| Error::Bug("a bit without a name".to_owned()))?;
            names.push(Json::from(name.as_str()));
        }
        let name = model
            .names
            .get(*index)
            .ok_or_else(|| Error::Bug("a variable without a name".to_owned()))?;
        rows.push(Json::Array(vec![
            Json::from(name.as_str()),
            Json::Array(names),
            Json::Array(domain.iter().map(super::value::WValue::plain).collect()),
        ]));
    }
    seal::digest(&Json::Array(rows))
}

fn width(model: &State) -> Result<u32, Error> {
    u32::try_from(model.variables.len())
        .map_err(|_| Error::Bug("too many state bits for one predicate".to_owned()))
}

/// Checks the predicate in the bytes `predicate` for induction against the
/// freshly bound `model`, as `verify_predicate` does: the layout, the
/// alphabets, each configured invariant, then the seal when there is a
/// `proof_key`; without a valid seal, `Init` inclusion, the successor
/// obligations (`invalid or undefined successor value`, `deadlock`) and
/// closure under each action.
///
/// # Errors
///
/// The refusals of [`predicate::read`] and [`predicate::decode`] (for a
/// file of this layout), of the initial states and the actions, or a stop.
pub fn verify(
    model: &mut Model,
    predicate: &[u8],
    proof_key: Option<&[u8]>,
) -> Result<Verified, Error> {
    let payload = predicate::read(predicate)?;
    let digest = layout_digest(model.state())?;
    let Json::Object(mut members) = payload else {
        return Ok(Verified::failed(ENCODING));
    };
    if members.get(&"layout".to_owned()).and_then(Json::as_str) != Some(digest.as_str()) {
        return Ok(Verified::failed(ENCODING));
    }
    let signature = members.remove(&"seal".to_owned());
    let payload = Json::Object(members);
    let state = model.state_mut();
    let width = width(state)?;
    let states = predicate::decode(
        &mut state.manager,
        width,
        &payload,
        MAX_NODES,
        formats::WHOLE_PREDICATE,
    )?;
    let manager = &mut state.manager;
    let invalid = manager.not(&state.valid)?;
    let outside = manager.and(&states, &invalid)?;
    if !manager.is_false(&outside) {
        return Ok(Verified::failed(ENCODING));
    }
    let invariants = state.doc.invariants.clone();
    for invariant in &invariants {
        let holds = eval::predicate(state, invariant.expr)?;
        if !within(state, &states, &holds)? {
            return Ok(Verified::failed(&invariant.name));
        }
    }
    if let (Some(key), Some(Json::Str(signature))) = (proof_key, &signature)
        && signature.chars().count() == 64
        && signature.is_ascii()
        && seal::verify(key, &super::seal::context(state, &payload)?, signature)?
    {
        return Ok(Verified {
            failed: None,
            authorized: true,
        });
    }
    let truth = state.manager.constant(true);
    let initial = branches::initial_states(state, &truth)?;
    if !within(state, &initial, &states)? {
        return Ok(Verified::failed(INIT_INCLUSION));
    }
    let (actions, checks) = branches::successor_obligations(state)?;
    for (name, obligation) in &checks {
        if !within(state, &states, obligation)? {
            return Ok(Verified::failed(name));
        }
    }
    for action in &actions {
        state.limits.check()?;
        let successors = state
            .manager
            .image(&states, std::slice::from_ref(&action.image), 1)?;
        if !within(state, &successors, &states)? {
            return Ok(Verified::failed(NEXT_CLOSURE));
        }
    }
    Ok(Verified {
        failed: None,
        authorized: false,
    })
}

/// Whether every state of `states` is in `bound`: `states & ~bound` is
/// false.
fn within(
    state: &mut State,
    states: &crate::bdd::Bdd,
    bound: &crate::bdd::Bdd,
) -> Result<bool, Error> {
    let outside = state.manager.not(bound)?;
    let left = state.manager.and(states, &outside)?;
    Ok(state.manager.is_false(&left))
}

/// The bytes of the predicate file for the model's retained closure, as
/// `save_predicate` writes them: [`pyjson::pack`] of `{format, layout,
/// nodes, root}` and, with a `proof_key`, `seal`, then a newline. `None`
/// when the model has no retained closure.
///
/// # Errors
///
/// [`predicate::NODE_LIMIT`] past [`MAX_NODES`] nodes, [`FILE_LIMIT`] past
/// [`predicate::MAX_BYTES`] bytes.
pub fn save(model: &mut Model, proof_key: Option<&[u8]>) -> Result<Option<Vec<u8>>, Error> {
    let state = model.state();
    let Some((reached, _)) = &state.completed else {
        return Ok(None);
    };
    let mut payload = predicate::encode(&state.manager, width(state)?, reached, MAX_NODES)?;
    let digest = layout_digest(state)?;
    let Json::Object(members) = &mut payload else {
        return Err(Error::Bug("a predicate document is an object".to_owned()));
    };
    members.insert("format".to_owned(), Json::from(formats::WHOLE_PREDICATE));
    members.insert("layout".to_owned(), Json::from(digest));
    if let Some(key) = proof_key {
        let seal = super::seal::seal(model, &payload, key)?;
        if let Json::Object(members) = &mut payload {
            members.insert("seal".to_owned(), Json::from(seal));
        }
    }
    let mut data = pyjson::pack(&payload)?;
    data.push(b'\n');
    require(data.len() <= predicate::MAX_BYTES, FILE_LIMIT)?;
    Ok(Some(data))
}
