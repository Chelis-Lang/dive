//! Probe events of the whole-values model.
//!
//! Slice W1 adds the emitters of this area here, one function per stage,
//! as [`bind`](crate::probe::bind) has; the protocol is described in
//! [`crate::probe`].

/// The stages only this area emits, in rank order
/// ([`ORDER`](crate::probe::ORDER)).
pub const STAGES: &[&str] = &["whole.alphabets", "whole.checks"];
