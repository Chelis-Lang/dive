//! Probe events of multi-revision recheck.
//!
//! A recheck emits no stage of its own: like a fresh search, it reports the
//! layers its model holds when it returns through
//! [`search::layers`](crate::probe::search::layers), and a revision that
//! reuses its predecessor's closure (`reused: true`) reports every kept
//! layer again. The protocol is described in [`crate::probe`].

/// The stages only this area emits, in rank order
/// ([`ORDER`](crate::probe::ORDER)).
pub const STAGES: &[&str] = &[];
