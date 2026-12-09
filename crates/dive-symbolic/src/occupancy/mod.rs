//! The occupancy strategy.
//!
//! Exact search on population vectors for models whose state is a table from
//! anonymous owners to a status. It uses no decision diagrams. Ported from
//! `scripts/symbolic/occupancy.py`, `occupancy_source.py` and
//! `occupancy_predicate.py`.

pub mod predicate;
pub mod search;
pub mod source;
