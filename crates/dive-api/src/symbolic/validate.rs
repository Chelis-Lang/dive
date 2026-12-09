//! Independent validation of a counterexample.
//!
//! No finding is reported before `dive-trace` has replayed it against the
//! source. The profile is an argument: each route passes its own
//! [`Replay`], so a route cannot inherit another's by accident.
//!
//! Ported from `scripts/symbolic/engine.py` (`validate_finding`) and the
//! `validate-trace` calls of `compiled.py`, `occupancy.py`,
//! `property_proof.py`, `finite_certificate.py` and `auto.py`. Those run
//! `dive validate-trace` as a child; this replays in process with the
//! options each call gave on its command line:
//!
//! | profile | command-line options | routes |
//! | --- | --- | --- |
//! | [`Replay::Tlc`] | `--compat=tlc --seed 0 --fp 0` | symbolic, compiled, occupancy, symbolic-path |
//! | [`Replay::Default`] | none | property proof, finite induction |
//! | [`Replay::DefaultSeeded`] | `--seed N --fp 0` | auto's Core counterexample |
//!
//! The Python routes without `--compat` inherit `DIVE_COMPAT` from the
//! environment; these profiles do not read it (`normalize/K7.toml`).

use serde_json::Value;

use dive_symbolic::Json;

use super::request::{Replay, Revision};
use crate::trace::{SpecModel, TraceDoc, TraceOptions, Validation, report_json};

/// The prefix of the refusal of the symbolic engine's route when the
/// validator rejects a candidate.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the symbolic strategy (K7b) words its rejected candidates with it"
    )
)]
pub(super) const FAILED: &str = "independent trace validation failed: ";

/// The most characters of the validator's report a refusal quotes, as
/// `engine.py` quotes the tail of its output.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the symbolic strategy (K7b) quotes the validator with it"
    )
)]
pub(super) const QUOTED: usize = 1500;

/// Replays `trace`, a `dive-trace` document, against `revision` in the
/// profile of `replay`.
///
/// ```no_run
/// use dive_api::symbolic::{self, Json, Replay, Revision};
///
/// let revision = Revision::new("Spec.tla", "Spec.cfg");
/// let trace = Json::object([("format", Json::from("dive-trace"))]);
/// if let Err(reason) = symbolic::validate_trace(&revision, &trace, Replay::Tlc) {
///     eprintln!("not a behaviour of Spec: {reason}");
/// }
/// ```
///
/// # Errors
///
/// Why the trace is not a behaviour of the model that ends as it says, or
/// why it could not be replayed. A rejection is the validator's JSON report
/// as `dive validate-trace --output json` prints it, newline included.
pub fn validate_trace(revision: &Revision, trace: &Json, replay: Replay) -> Result<(), String> {
    replay_value(revision, &to_value(trace)?, replay)
}

/// [`validate_trace`] for a trace Core produced.
pub(super) fn replay_value(
    revision: &Revision,
    trace: &Value,
    replay: Replay,
) -> Result<(), String> {
    let options = TraceOptions {
        compat_tlc: replay == Replay::Tlc,
        run: match replay {
            Replay::Tlc => Some((0, 0)),
            Replay::Default => None,
            Replay::DefaultSeeded { seed } => Some((i64::from_ne_bytes(seed.to_ne_bytes()), 0)),
        },
        ..TraceOptions::default()
    };
    let document = TraceDoc::from_json(trace)?;
    let model = SpecModel::load(&revision.module, &revision.config, &options)
        .map_err(|error| error.to_string())?;
    let report = model
        .try_validate(&document)
        .map_err(|error| error.to_string())?;
    if matches!(report.validation, Validation::Valid) {
        Ok(())
    } else {
        Err(format!("{}\n", report_json(&report)))
    }
}

/// The last [`QUOTED`] characters of `text`, as Python's `text[-1500:]`.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the symbolic strategy (K7b) quotes the validator with it"
    )
)]
pub(super) fn tail(text: &str) -> &str {
    let skip = text.chars().count().saturating_sub(QUOTED);
    text.char_indices()
        .nth(skip)
        .map_or("", |(start, _)| &text[start..])
}

/// `json` as a `serde_json` value.
///
/// # Errors
///
/// For an integer outside 64 bits or a float that is not finite, which no
/// trace holds.
pub(super) fn to_value(json: &Json) -> Result<Value, String> {
    Ok(match json {
        Json::Null => Value::Null,
        Json::Bool(flag) => Value::Bool(*flag),
        Json::Int(number) => {
            let text = number.to_string();
            if let Ok(small) = text.parse::<i64>() {
                Value::from(small)
            } else if let Ok(large) = text.parse::<u64>() {
                Value::from(large)
            } else {
                return Err(format!("trace integer {text} is outside 64 bits"));
            }
        }
        Json::Float(number) => serde_json::Number::from_f64(*number)
            .map(Value::Number)
            .ok_or_else(|| format!("trace number {number} is not finite"))?,
        Json::Str(text) => Value::String(text.clone()),
        Json::Array(items) => Value::Array(items.iter().map(to_value).collect::<Result<_, _>>()?),
        Json::Object(members) => Value::Object(
            members
                .iter()
                .map(|(key, value)| Ok((key.clone(), to_value(value)?)))
                .collect::<Result<_, String>>()?,
        ),
    })
}

/// `value` as the engine's JSON. Object members keep `serde_json`'s order.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "strategies put a Core trace in a row with it")
)]
pub(super) fn from_value(value: &Value) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Bool(flag) => Json::Bool(*flag),
        Value::Number(number) => {
            if let Some(small) = number.as_i64() {
                Json::from(small)
            } else if let Some(large) = number.as_u64() {
                Json::from(large)
            } else {
                Json::Float(number.as_f64().unwrap_or(f64::NAN))
            }
        }
        Value::String(text) => Json::Str(text.clone()),
        Value::Array(items) => Json::Array(items.iter().map(from_value).collect()),
        Value::Object(members) => Json::object(
            members
                .iter()
                .map(|(key, value)| (key.clone(), from_value(value))),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::{QUOTED, from_value, tail, to_value};
    use dive_symbolic::Json;

    #[test]
    fn the_quoted_tail_counts_characters() {
        let text = format!("{}é{}", "a".repeat(10), "b".repeat(QUOTED - 1));
        assert_eq!(tail(&text), format!("é{}", "b".repeat(QUOTED - 1)));
        assert_eq!(tail("short"), "short");
    }

    #[test]
    fn json_round_trips_through_serde() {
        let value = serde_json::json!({
            "format": "dive-trace", "version": 1,
            "states": [{"values": {"x": -3, "big": u64::MAX, "f": 0.5, "s": null, "b": true}}]
        });
        assert_eq!(to_value(&from_value(&value)), Ok(value));
        assert!(to_value(&Json::Float(f64::INFINITY)).is_err());
    }
}
