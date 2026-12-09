//! The occupancy strategy.
//!
//! Exact search on population vectors for models whose state is a table from
//! anonymous owners to a status. It uses no decision diagrams.
//!
//! [`source::admit`] reads the bound model and tabulates what each support
//! can do; [`search::search`] counts the labeled states and finds a shortest
//! counterexample; [`predicate`] proves safety on supports alone and holds
//! the codec of the support file. Ported from
//! `scripts/symbolic/occupancy.py`, `occupancy_source.py` and
//! `occupancy_predicate.py`.

pub mod predicate;
pub mod search;
pub mod source;
