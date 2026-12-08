//! The `finite-state-predicate-v1` node list.

use std::fmt::Write as _;

use crate::{BddError, BddManager, Var};

/// The format name written by the symbolic checker.
///
/// ```
/// assert_eq!(dive_bdd::PREDICATE_FORMAT, "finite-state-predicate-v1");
/// ```
pub const PREDICATE_FORMAT: &str = "finite-state-predicate-v1";

/// One decision node of a transferred predicate.
///
/// A reference is 1 for the true terminal, `i + 2` for the node at index `i`
/// of the list, and the negative of either for its complement.
///
/// ```
/// let node = dive_bdd::PredicateNode { bit: 0, low: -1, high: 1 };
/// assert_eq!(node.low, -node.high);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PredicateNode {
    /// Index of the decision variable in the caller's bit list.
    pub bit: u32,
    /// Reference to the function when the bit is false.
    pub low: i64,
    /// Reference to the function when the bit is true.
    pub high: i64,
}

/// A shared diagram in the `finite-state-predicate-v1` layout: a list of
/// nodes, each referring only to earlier nodes, and one reference per root.
///
/// The symbolic checker stores one root; a replay harness may store several
/// functions that share nodes (relations, frontiers) in one list.
///
/// ```
/// use dive_bdd::{BddManager, Config, NativeManager, Var};
///
/// # fn main() -> Result<(), dive_bdd::BddError> {
/// let mut m = NativeManager::from_order(["a", "b"], Config::default())?;
/// let bits = [Var::new(0), Var::new(1)];
/// let (a, b) = (m.var(bits[0])?, m.var(bits[1])?);
/// let f = m.and(&a, &b)?;
/// let nodes = m.export_nodes(&bits, &[&f])?;
/// assert_eq!(
///     nodes.to_json()?,
///     r#"{"format":"finite-state-predicate-v1","nodes":[[1,-1,1],[0,-1,2]],"root":3}"#
/// );
/// assert_eq!(m.import_nodes(&bits, &nodes)?, vec![f]);
/// # Ok(())
/// # }
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PredicateNodes {
    /// The decision nodes, children before parents.
    pub nodes: Vec<PredicateNode>,
    /// One reference per exported function.
    pub roots: Vec<i64>,
}

impl PredicateNodes {
    /// The compact JSON document the Python checker writes for one root:
    /// `{"format":…,"nodes":[[bit,low,high],…],"root":…}`.
    ///
    /// # Errors
    ///
    /// [`BddError::InvalidPredicate`] unless there is exactly one root.
    ///
    /// ```
    /// let constant = dive_bdd::PredicateNodes { nodes: vec![], roots: vec![-1] };
    /// assert_eq!(
    ///     constant.to_json().unwrap(),
    ///     r#"{"format":"finite-state-predicate-v1","nodes":[],"root":-1}"#
    /// );
    /// ```
    pub fn to_json(&self) -> Result<String, BddError> {
        let [root] = self.roots.as_slice() else {
            return Err(BddError::InvalidPredicate(
                "the predicate document holds exactly one root",
            ));
        };
        let mut out = format!("{{\"format\":\"{PREDICATE_FORMAT}\",\"nodes\":[");
        for (index, node) in self.nodes.iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            // Writing to a String cannot fail.
            let _ = write!(out, "[{},{},{}]", node.bit, node.low, node.high);
        }
        let _ = write!(out, "],\"root\":{root}}}");
        Ok(out)
    }
}

/// Rebuild the functions of a node list with `ite`, as `induction.decode`
/// does, so unordered or unreduced lists are accepted.
pub(crate) fn import<M: BddManager>(
    manager: &mut M,
    bits: &[Var],
    predicate: &PredicateNodes,
) -> Result<Vec<M::Bdd>, BddError> {
    fn resolve<M: BddManager>(
        manager: &mut M,
        built: &[M::Bdd],
        reference: i64,
    ) -> Result<M::Bdd, BddError> {
        let index = usize::try_from(reference.unsigned_abs())
            .ok()
            .and_then(|magnitude| magnitude.checked_sub(1))
            .and_then(|index| built.get(index))
            .ok_or(BddError::InvalidPredicate("invalid predicate edge"))?;
        if reference > 0 {
            Ok(index.clone())
        } else {
            manager.not(index)
        }
    }

    let mut built = Vec::with_capacity(predicate.nodes.len() + 1);
    built.push(manager.constant(true));
    for node in &predicate.nodes {
        let var = usize::try_from(node.bit)
            .ok()
            .and_then(|bit| bits.get(bit))
            .ok_or(BddError::InvalidPredicate("unknown predicate bit"))?;
        let low = resolve(manager, &built, node.low)?;
        let high = resolve(manager, &built, node.high)?;
        let var = manager.var(*var)?;
        built.push(manager.ite(&var, &high, &low)?);
    }
    predicate
        .roots
        .iter()
        .map(|&root| resolve(manager, &built, root))
        .collect()
}
