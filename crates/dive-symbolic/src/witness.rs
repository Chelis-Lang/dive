//! Counterexample candidates.
//!
//! A [`Trace`] is the engine's claim of a shortest path to a violation. It is
//! a candidate: `dive-api` replays it through the independent validator and
//! only then reports a violation.
//!
//! Slice K6 fills [`decode`] and [`witness`]: one picked state per layer,
//! walked backwards through the action partitions. Ported from
//! `scripts/symbolic/engine.py` (`decode`, `witness`).

use crate::bdd::Bdd;
use crate::error::Error;
use crate::formats;
use crate::model::{Cx, Point};
use crate::ordered::OrderedMap;
use crate::pyjson::Json;
use crate::report::Ending;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "witness reconstruction";

/// The values of one state, by variable name in declaration order, in the
/// trace value form.
pub type StateValues = OrderedMap<String, Json>;

/// An unvalidated counterexample.
///
/// ```
/// use dive_symbolic::pyjson;
/// use dive_symbolic::report::Ending;
/// use dive_symbolic::witness::Trace;
///
/// let trace = Trace {
///     variables: vec!["on".into()],
///     states: vec![[("on".to_owned(), false.into())].into_iter().collect()],
///     ending: Ending::Deadlock,
/// };
/// assert_eq!(
///     pyjson::dumps(&trace.to_json())?,
///     r#"{"format": "dive-trace", "version": 1, "variables": ["on"], "states": [{"values": {"on": false}}], "ending": {"kind": "deadlock"}}"#
/// );
/// # Ok::<(), dive_symbolic::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Trace {
    /// The state variables in declaration order.
    pub variables: Vec<String>,
    /// The states, initial state first.
    pub states: Vec<StateValues>,
    /// What the last state shows.
    pub ending: Ending,
}

impl Trace {
    /// The `dive-trace` document, with the Python engine's key order.
    #[must_use]
    pub fn to_json(&self) -> Json {
        let states = self
            .states
            .iter()
            .map(|values| Json::object([("values", Json::Object(values.clone()))]))
            .collect();
        Json::object([
            ("format", Json::from(formats::TRACE)),
            ("version", Json::from(u64::from(formats::TRACE_VERSION))),
            (
                "variables",
                Json::Array(
                    self.variables
                        .iter()
                        .map(|name| Json::from(name.as_str()))
                        .collect(),
                ),
            ),
            ("states", Json::Array(states)),
            ("ending", self.ending.to_json()),
        ])
    }
}

/// The values of the state at `point`. Base body of the
/// [`decode`](crate::dialect::Dialect::decode) hook.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K6 lands.
pub fn decode(cx: &mut Cx<'_>, point: &Point) -> Result<StateValues, Error> {
    let _ = (cx, point);
    Err(Error::not_ported(AREA))
}

/// A path through `layers` that ends in `target`. Base body of the
/// [`witness`](crate::dialect::Dialect::witness) hook.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice K6 lands.
pub fn witness(
    cx: &mut Cx<'_>,
    layers: &[Bdd],
    target: &Bdd,
    ending: &Ending,
) -> Result<Trace, Error> {
    let _ = (cx, layers, target, ending);
    Err(Error::not_ported(AREA))
}
