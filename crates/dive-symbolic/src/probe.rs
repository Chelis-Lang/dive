//! Stage events for the differential ladder.
//!
//! Both engines can print one event per pipeline checkpoint for the same
//! request; a comparator stops at the first event that differs and so names
//! the stage at fault. The protocol is
//! `scripts/symbolic/differential/README.md`: the stages and their fields,
//! the order of a stream, and the control events.
//!
//! The engine reports to a [`Probe`]:
//!
//! - a binder says which model class it binds ([`Probe::begin`]);
//! - a pipeline says which stage is in progress ([`Probe::stage`]), so a
//!   refusal or a missing emitter is located (`at`);
//! - the emitter of a stage, in the `probe/` file of its area, builds the
//!   fields and reports them ([`Probe::event`]);
//! - a binder that gives up says why ([`Probe::failed`]): the next
//!   [`Probe::begin`] becomes a `retry` or `grow` event, or the driver ends
//!   the stream with a `refusal`.
//!
//! The default probe, [`Silent`], ignores all of it, and an emitter asks
//! [`Probe::enabled`] before it spends diagram walks on an event.
//!
//! Until the slice that owns a stage writes its emitter, the emitter is
//! [`unported`]: nothing without a probe, and with one the run stops there
//! with [`Error::NotPorted`], which the driver reports as the `unported`
//! event at the stage in progress. So the stream of a partly ported engine
//! agrees with the oracle's up to the first stage it cannot emit.
//!
//! Slice H3 fills the envelope (`seq`, `index`, `entry`, `kind`, `revision`,
//! `attempt`, `trial`), the writer and the driver that emits `input`,
//! `result`, `trace` and the control events. Every `index` counts from 0
//! within its segment, and `end` is always the last event, also after a
//! refusal or `unported`. The emitters of each area live in a file of their
//! own under `probe/`, so the slice that ports an area adds its events
//! without touching this file.

use crate::error::Error;
use crate::report::Row;

pub mod bind;
pub mod induction;
pub mod path;
pub mod permuted;
pub mod property;
pub mod recheck;
pub mod refine;
pub mod search;
pub mod whole;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "probe stream";

/// Every stage in rank order: the `order` list of
/// `scripts/symbolic/differential/gates/H1.toml`.
pub const ORDER: &[&str] = &[
    "input",
    "constants",
    "assume",
    "spec",
    "layout.types",
    "layout.leaves",
    "whole.alphabets",
    "variables",
    "init",
    "constraint",
    "property",
    "witness",
    "effects",
    "partitions",
    "permutations",
    "whole.checks",
    "support",
    "certify",
    "sweep",
    "layer",
    "closure",
    "induction",
    "result",
    "trace",
    "end",
];

/// The control events. They belong to no segment and carry `at`, the stage
/// in progress.
pub const CONTROL: &[&str] = &["retry", "grow", "refusal", "unported"];

/// Receives the checkpoints of a run.
pub trait Probe {
    /// Whether events are wanted. Building one may cost diagram walks.
    fn enabled(&self) -> bool {
        false
    }

    /// A bind of a model of `kind` begins: `source`, `permuted`, `property`,
    /// `induction`, `path` or `whole`. Later events carry that kind, and the
    /// stage in progress is `constants`. The outermost binder calls this
    /// once, before anything that can refuse.
    fn begin(&mut self, kind: &'static str) {
        let _ = kind;
    }

    /// The stage in progress: the one whose event would come next.
    fn stage(&mut self, stage: &'static str) {
        let _ = stage;
    }

    /// One stage event with its fields. The probe adds the envelope and
    /// counts the index of a stage written `stage[i]`.
    fn event(&mut self, stage: &'static str, fields: &Row) {
        let _ = (stage, fields);
    }

    /// The bind in progress gave up with `error` at the stage in progress.
    fn failed(&mut self, error: &Error) {
        let _ = error;
    }
}

/// The probe that ignores every event.
///
/// ```
/// use dive_symbolic::probe::{Probe, Silent};
///
/// assert!(!Silent.enabled());
/// ```
#[derive(Clone, Copy, Debug, Default)]
pub struct Silent;

impl Probe for Silent {}

/// The body of a stage emitter whose slice has not landed: nothing without
/// a probe; with one, the stream stops at this stage.
///
/// ```
/// use dive_symbolic::probe::{self, Silent};
///
/// assert!(probe::unported(&Silent, "probe event constants").is_ok());
/// ```
///
/// # Errors
///
/// [`Error::NotPorted`] naming `area` when the probe wants events.
pub fn unported(probe: &dyn Probe, area: &'static str) -> Result<(), Error> {
    if probe.enabled() {
        Err(Error::not_ported(area))
    } else {
        Ok(())
    }
}

/// One line of the probe stream for an event: the envelope and the fields as
/// JSON.
///
/// # Errors
///
/// [`Error::NotPorted`] until slice H3 lands.
pub fn line(stage: &str, fields: &Row) -> Result<String, Error> {
    let _ = (stage, fields);
    Err(Error::not_ported(AREA))
}

#[cfg(test)]
mod tests {
    use super::{CONTROL, ORDER, Probe, unported};
    use crate::error::Error;

    struct Wanted;

    impl Probe for Wanted {
        fn enabled(&self) -> bool {
            true
        }
    }

    #[test]
    fn a_missing_emitter_stops_a_probed_run_only() {
        assert!(matches!(
            unported(&Wanted, "probe event constants"),
            Err(Error::NotPorted("probe event constants"))
        ));
        assert_eq!(ORDER.first(), Some(&"input"));
        assert_eq!(ORDER.last(), Some(&"end"));
        assert!(CONTROL.iter().all(|stage| !ORDER.contains(stage)));
    }
}
