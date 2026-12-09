//! `SYMMETRY`: index symmetry and value-permutation symmetry.
//!
//! [`index`] handles a full permutation group whose atoms only index
//! functions, by swapping bit roles. [`permuted`] handles everything else the
//! engine admits, by permuting encoded values; [`group`] verifies the
//! configured group for it.

pub mod group;
pub mod index;
pub mod permuted;
