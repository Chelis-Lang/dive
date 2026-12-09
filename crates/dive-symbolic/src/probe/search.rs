//! Probe events of the layered search.
//!
//! Slice H3 adds the emitters of this area here, one function per stage,
//! as [`bind`](crate::probe::bind) has; the protocol is described in
//! [`crate::probe`].

/// The stages only this area emits, in rank order
/// ([`ORDER`](crate::probe::ORDER)).
pub const STAGES: &[&str] = &["layer", "result", "trace"];
