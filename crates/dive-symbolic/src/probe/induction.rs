//! Probe events of named induction.
//!
//! Named induction emits no stage of its own: its bind reports the stages
//! of [`bind`](crate::probe::bind) through `effects` (no `partitions`), and
//! the certificate or the refusal of the first undischarged obligation is
//! the `result` the driver reports. The protocol is described in
//! [`crate::probe`].

/// The stages only this area emits, in rank order
/// ([`ORDER`](crate::probe::ORDER)).
pub const STAGES: &[&str] = &[];
