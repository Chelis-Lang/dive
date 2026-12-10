//! Probe fields of inferred-layout trials.
//!
//! Each trial of a property proof whose layout is inferred is a segment of
//! its own (`trial` in the envelope). A trial after the first opens with a
//! `retry` of cause `layout-growth` located at `support`, whose `escapes`
//! say what the previous trial's assignments left its layout for
//! ([`escapes`]); the stream writes it in [`Probe::trial`]. The protocol is
//! described in [`crate::probe`].

use crate::error::Error;
use crate::probe::Probe;
use crate::property::infer::Escapes;
use crate::pyjson::Json;
use crate::pyrepr;

/// The protocol's `escapes` field: `[variable, [keys]]` per escaped
/// variable in the order first found, each variable's keys as their sorted
/// `repr` texts. `null` when the probe wants no events.
///
/// ```
/// use dive_symbolic::probe::{Silent, property_infer};
/// use dive_symbolic::pyjson::{self, Json};
/// use dive_symbolic::pyrepr::Key;
/// use dive_symbolic::property::infer::Escapes;
///
/// struct On;
/// impl dive_symbolic::probe::Probe for On {
///     fn enabled(&self) -> bool { true }
/// }
///
/// let mut escapes = Escapes::new();
/// escapes.insert("x".to_owned(), vec![Key::Int(10), Key::Int(2)]);
/// assert_eq!(property_infer::escapes(&Silent, &escapes)?, Json::Null);
/// let json = property_infer::escapes(&On, &escapes)?;
/// assert_eq!(pyjson::dumps(&json)?, r#"[["x", ["('int', 10)", "('int', 2)"]]]"#);
/// # Ok::<(), dive_symbolic::Error>(())
/// ```
///
/// # Errors
///
/// [`Error::Refusal`] for a key `repr` cannot write.
pub fn escapes(probe: &dyn Probe, escapes: &Escapes) -> Result<Json, Error> {
    if !probe.enabled() {
        return Ok(Json::Null);
    }
    let mut list = Vec::with_capacity(escapes.len());
    for (name, keys) in escapes.iter() {
        let mut texts = keys
            .iter()
            .map(pyrepr::repr)
            .collect::<Result<Vec<_>, _>>()?;
        texts.sort();
        list.push(Json::Array(vec![
            Json::from(name.as_str()),
            Json::from(texts),
        ]));
    }
    Ok(Json::Array(list))
}
