//! Stage events for the differential ladder.
//!
//! Both engines can print one event per pipeline checkpoint for the same
//! document; a comparator stops at the first event that differs and so names
//! the stage at fault. The engine reports events to a [`Probe`]. The default
//! probe, [`Silent`], ignores them, and an engine function that would spend
//! time building an event asks [`Probe::enabled`] first.
//!
//! Slice H3 fills the envelope and the JSONL writer here. The event types of
//! each area live in a file of their own under `probe/`, so the slice that
//! ports an area adds its events without touching this file.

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

/// Receives stage events.
pub trait Probe {
    /// Whether events are wanted. Building one may cost diagram walks.
    fn enabled(&self) -> bool {
        false
    }

    /// One checkpoint: its stage name (`layout.leaves[3]`, `layer[2]`) and
    /// fields.
    fn event(&mut self, stage: &str, fields: &Row) {
        let _ = (stage, fields);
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
