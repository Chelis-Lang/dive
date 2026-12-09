//! Symbolic finite-state safety checking for TLA+.
//!
//! The crate takes a bound safety question, a [`SymbolicInput`], and answers
//! it on binary decision diagrams ([`dive_bdd`]): exact distinct and generated
//! state counts, an inductive proof, or a counterexample candidate. It is the
//! Rust port of dive's symbolic preview (ADR 0168).
//!
//! # Purity
//!
//! Nothing here reads or writes a file, the clock, the environment or a
//! subprocess. Callers pass document bytes in and get typed rows and bytes
//! back. Budgets and cancellation arrive through [`Limits`]. A counterexample
//! leaves as an unvalidated [`witness::Trace`]; `dive-api` replays it through
//! the independent validator before anything reports a violation.
//!
//! # State of the port
//!
//! The crate is a scaffold. Each module names the part of the engine it will
//! hold and, until its slice lands, answers with the refusal
//! `not ported to the Rust engine: <area>` ([`Error::not_ported`]). The shared
//! files are complete and fixed: this module list, [`error`], [`limits`],
//! [`formats`], [`ordered`], [`model`], [`dialect`], the dispatcher in
//! [`eval`], the bind pipeline in [`bind`], the revision loop in [`session`],
//! the row type in [`report`] and the [`Probe`] trait.
//!
//! ```
//! use dive_symbolic::{Error, Limits, Session};
//!
//! let session = Session::new(Limits::default());
//! assert!(!session.violated());
//! assert_eq!(
//!     Error::not_ported("layered search").to_string(),
//!     "not ported to the Rust engine: layered search"
//! );
//! ```

#![forbid(unsafe_code)]

pub mod allocate;
pub mod bdd;
pub mod bind;
pub mod branches;
pub mod count;
pub mod dialect;
pub mod encode;
pub mod error;
pub mod eval;
pub mod fixture;
pub mod formats;
pub mod induction;
pub mod input;
pub mod layout;
pub mod limits;
pub mod model;
pub mod named;
pub mod occupancy;
pub mod ops;
pub mod orbit;
pub mod ordered;
pub mod packed;
pub mod partition;
pub mod path;
pub mod predicate;
pub mod probe;
pub mod property;
pub mod pyjson;
pub mod pyrepr;
pub mod recheck;
pub mod refine;
pub mod report;
pub mod schedule;
pub mod seal;
pub mod search;
pub mod select;
pub mod session;
pub mod spec;
pub mod symmetry;
pub mod value;
pub mod whole;
pub mod witness;

pub use error::{Error, StopReason};
pub use input::{Constant, InputFormat, NamedExpr, SymbolicInput, Symmetry};
pub use limits::{CancelHook, Config, Limits};
pub use ordered::OrderedMap;
pub use probe::Probe;
pub use pyjson::Json;
pub use report::{Row, Status};
pub use session::{Finding, Flow, Mode, Options, Session, Step};
