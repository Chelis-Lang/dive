//! Probe events of set-domain refinement.
//!
//! Slice E7 adds the event types of this area here; the envelope and
//! the writer are in [`crate::probe`].

/// The stages of this area, in pipeline order.
pub const STAGES: &[&str] = &["grow"];
