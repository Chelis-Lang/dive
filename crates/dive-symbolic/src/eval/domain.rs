//! `DOMAIN f` (`Builtin` `Domain`).
//!
//! A [`Function`](crate::value::Function) has a ground domain: its indices,
//! each a member under `TRUE`. A record or a tuple is a scalar whose
//! alternatives may have different domains, so each field name or index
//! `1..Len` is a member under the disjunction of the conditions of the
//! alternatives that have it: `DOMAIN` of a sequence is `1..Len(s)` in every
//! state. Padding and dead alternatives are skipped, as `r.f` skips them.
//!
//! Ported in step with `scripts/symbolic/engine.py` (`domain`).

use num_bigint::BigInt;

use crate::bdd::Bdd;
use crate::error::Error;
use crate::model::Cx;
use crate::ops;
use crate::ordered::OrderedMap;
use crate::pyrepr::Key;
use crate::value::{Enumeration, Members, Value};

/// The refusal of `DOMAIN` of a value that is not a function.
const NOT_A_FUNCTION: &str = "DOMAIN of a value that is not a function";

/// `DOMAIN value`.
///
/// # Errors
///
/// A refusal of a value that is neither a function nor a scalar, and of a
/// live alternative that is neither a record nor a tuple; a stop.
pub fn domain(cx: &mut Cx<'_>, value: &Value) -> Result<Value, Error> {
    let atom = match value {
        Value::Function(function) => {
            let always = cx.manager.constant(true);
            let items = function.0.keys().map(|key| (key.clone(), always.clone()));
            return Ok(Members::new(items.collect::<Vec<_>>(), Enumeration::Unique).into());
        }
        Value::Atom(atom) => atom,
        _ => return Err(Error::refusal(NOT_A_FUNCTION)),
    };
    let mut items: OrderedMap<Key, Bdd> = OrderedMap::new();
    for (key, guard) in atom.0.iter() {
        if key.is_padding() || cx.manager.is_false(guard) {
            continue;
        }
        let indices = match key {
            Key::Record(fields) => fields
                .iter()
                .map(|(name, _)| Key::Str(name.clone()))
                .collect::<Vec<_>>(),
            Key::Tuple(elements) => (1..=elements.len())
                .map(|index| ops::integer(&BigInt::from(index)))
                .collect::<Result<_, _>>()?,
            _ => return Err(Error::refusal(NOT_A_FUNCTION)),
        };
        for index in indices {
            let joined = match items.get(&index) {
                Some(before) => cx.manager.or(before, guard)?,
                None => guard.clone(),
            };
            items.insert(index, joined);
        }
    }
    Ok(Members::new(items, Enumeration::Unproved).into())
}
