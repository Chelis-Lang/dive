//! The whole-values model.
//!
//! A second representation for models the bit-level layout refuses: each
//! state variable is one scalar over the whole values it can take. A session
//! falls back to it for a plain exhaustive search or a predicate check.
//! Ported from `scripts/symbolic/finite_values.py`.

pub mod branches;
pub mod eval;
pub mod layout;
pub mod predicate;
pub mod seal;
pub mod search;
pub mod value;

pub use layout::whole_record_layout;
pub use predicate::{Verified, save, verify};
pub use search::{Model, bind, recheck, step};
