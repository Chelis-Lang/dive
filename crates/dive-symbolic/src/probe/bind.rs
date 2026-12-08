//! Probe events of the bind pipeline.
//!
//! Slice H3 adds the event types of this area here; the envelope and
//! the writer are in [`crate::probe`].

/// The stages of this area, in pipeline order.
pub const STAGES: &[&str] = &[
    "input",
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
