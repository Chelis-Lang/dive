//! Reachability replay fixtures.
//!
//! A bound model exported as the body of a `dive-symbolic-replay-v1`
//! document: the initial states, constraint, checks, symmetry equations and
//! action partitions as one shared node list. The body must equal the Python
//! exporter's node for node, which checks the whole bind without running a
//! search.
//!
//! The node list has complement edges: reference 1 is TRUE, node `k` of
//! the list is reference `k + 2`, a negative reference is a complemented
//! edge, and each node is `[level, low, high]`. Nodes are numbered in the
//! order a depth-first walk finishes them, the diagrams taken in document
//! order.
//!
//! [`export`] returns the fields the bind determines, in the fixture's key
//! order, followed by `nodes`. A complete fixture puts `format`, `model`,
//! `engine` and `schedule` before them and `expected` before `nodes`, and
//! is written with [`Style::COMPACT`](crate::pyjson::Style::COMPACT).
//!
//! Ported from `scripts/symbolic/export_replay.py` (`bits_problem`,
//! `Encoder`, `encode`).

use std::collections::HashMap;

use dive_bdd::BddNode;

use crate::bdd::{Bdd, Bit, Manager};
use crate::error::Error;
use crate::model::{Cx, Parts};
use crate::ordered::OrderedMap;
use crate::partition;
use crate::pyjson::Json;

/// The area [`Error::NotPorted`] names for this module.
pub const AREA: &str = "replay fixture export";

/// The shared node list of every diagram in a document.
struct Encoder {
    ids: HashMap<Bdd, i64>,
    nodes: Vec<[i64; 3]>,
}

impl Encoder {
    fn new(manager: &Manager) -> Self {
        Self {
            ids: HashMap::from([(manager.constant(true), 1)]),
            nodes: Vec::new(),
        }
    }

    /// The regular node of `edge` and whether the edge is complemented.
    fn regular(manager: &mut Manager, edge: &Bdd) -> Result<(Bdd, bool), Error> {
        if manager.is_complemented(edge)? {
            Ok((manager.not(edge)?, true))
        } else {
            Ok((edge.clone(), false))
        }
    }

    /// The reference of a diagram whose regular node is numbered.
    fn known(&self, manager: &mut Manager, edge: &Bdd) -> Result<i64, Error> {
        let (node, complemented) = Self::regular(manager, edge)?;
        let id = *self
            .ids
            .get(&node)
            .ok_or_else(|| Error::Bug("a fixture node was not numbered".to_owned()))?;
        Ok(if complemented { -id } else { id })
    }

    /// The reference of `root`, numbering the nodes it adds.
    fn reference(&mut self, manager: &mut Manager, root: &Bdd) -> Result<i64, Error> {
        let mut stack = vec![Self::regular(manager, root)?.0];
        while let Some(node) = stack.last().cloned() {
            if self.ids.contains_key(&node) {
                stack.pop();
                continue;
            }
            let BddNode::Inner { var, low, high } = manager.node(&node)? else {
                return Err(Error::Bug(
                    "a fixture diagram has a second terminal".to_owned(),
                ));
            };
            let mut missing = Vec::new();
            for child in [&low, &high] {
                let (child, _) = Self::regular(manager, child)?;
                if !self.ids.contains_key(&child) {
                    missing.push(child);
                }
            }
            if !missing.is_empty() {
                manager.check()?;
                stack.extend(missing);
                continue;
            }
            let level = i64::from(var.index());
            let low = self.known(manager, &low)?;
            let high = self.known(manager, &high)?;
            self.nodes.push([level, low, high]);
            let id = i64::try_from(self.nodes.len()).unwrap_or(i64::MAX) + 1;
            self.ids.insert(node, id);
            stack.pop();
        }
        self.known(manager, root)
    }
}

/// One check of the fixture: what it is called, what kind it is and where
/// it is checked, with the states that pass it.
struct Check {
    name: String,
    kind: &'static str,
    holds: Bdd,
}

/// The permutations of `0..size` in lexicographic order:
/// `itertools.permutations(range(size))`.
fn permutations(size: usize) -> Vec<Vec<usize>> {
    let mut current: Vec<usize> = (0..size).collect();
    let mut all = vec![current.clone()];
    loop {
        let Some(pivot) = (1..current.len())
            .rev()
            .find(|&at| current[at - 1] < current[at])
            .map(|at| at - 1)
        else {
            return all;
        };
        let Some(swap) = (pivot + 1..current.len())
            .rev()
            .find(|&at| current[at] > current[pivot])
        else {
            return all;
        };
        current.swap(pivot, swap);
        current[pivot + 1..].reverse();
        all.push(current.clone());
    }
}

/// The equations each group element fixes. Under index symmetry, one
/// conjunction of bit equalities per permutation of the role indices, the
/// identity's true; under value-permutation symmetry, one equation per
/// renamed coordinate of each element, the identity's none.
fn count_equations(cx: &mut Cx<'_>) -> Result<Vec<Vec<Bdd>>, Error> {
    if !cx.model.symmetry {
        return Ok(vec![Vec::new()]);
    }
    if let Some(equations) = crate::symmetry::permuted::count_equations(cx)? {
        return Ok(equations);
    }
    let roles = cx.model.roles.clone();
    let mut equations = Vec::new();
    for perm in permutations(roles.len()) {
        let mut terms = Vec::new();
        for (t, &u) in perm.iter().enumerate() {
            if t == u {
                continue;
            }
            for (x, y) in roles[t].iter().zip(&roles[u]) {
                let left = cx.manager.current(*x)?;
                let right = cx.manager.current(*y)?;
                terms.push(cx.manager.equiv(&left, &right)?);
            }
        }
        equations.push(vec![cx.manager.conjunction(&terms)?]);
    }
    Ok(equations)
}

/// The checks of the bound model, in the fixture's order: the encoding
/// check while sources emit outside the layout, the invariants, deadlock.
fn checks(cx: &mut Cx<'_>, actions: &[(Bdd, Parts)]) -> Result<Vec<Check>, Error> {
    let mut checks = Vec::new();
    if !cx.manager.is_false(&cx.model.invalid_sources) {
        let emitted = cx
            .manager
            .and(&cx.model.constraint, &cx.model.invalid_sources)?;
        checks.push(Check {
            name: "assignment outside finite layout".to_owned(),
            kind: "encoding",
            holds: cx.manager.not(&emitted)?,
        });
    }
    for (name, property) in &cx.model.properties {
        checks.push(Check {
            name: name.clone(),
            kind: "invariant",
            holds: property.clone(),
        });
    }
    if cx.model.doc.check_deadlock {
        let enabled = cx.manager.any(actions.iter().map(|(guard, _)| guard))?;
        let excluded = cx.manager.not(&cx.model.constraint)?;
        checks.push(Check {
            name: "deadlock".to_owned(),
            kind: "deadlock",
            holds: cx.manager.or(&excluded, &enabled)?,
        });
    }
    Ok(checks)
}

/// A partition shared by content: its relation's reference and the levels
/// it quantifies and renames, each sorted.
type PartitionKey = (i64, Vec<u32>, Vec<(u32, u32)>);

/// The `actions` of the fixture: each action's guard, its counting guard
/// (the same diagram) and the indices of its partitions, which are added to
/// `partitions` on first sight.
fn action_rows(
    manager: &mut Manager,
    encoder: &mut Encoder,
    actions: &[(Bdd, Parts)],
    partitions: &mut OrderedMap<PartitionKey, usize>,
) -> Result<Vec<Json>, Error> {
    let mut rows = Vec::with_capacity(actions.len());
    for (guard, parts) in actions {
        let guard = encoder.reference(manager, guard)?;
        let count_guard = guard;
        let mut ids = Vec::with_capacity(parts.len());
        for part in parts.iter() {
            let relation = encoder.reference(manager, &part.relation)?;
            let mut quantify: Vec<u32> = part.quantify.iter().map(|var| var.index()).collect();
            quantify.sort_unstable();
            let mut rename: Vec<(u32, u32)> = part
                .rename
                .iter()
                .map(|(source, target)| (source.index(), target.index()))
                .collect();
            rename.sort_unstable();
            let next = partitions.len();
            ids.push(Json::from(
                *partitions.get_or_insert_with((relation, quantify, rename), || next),
            ));
        }
        rows.push(Json::object([
            ("guard", Json::from(guard)),
            ("count_guard", Json::from(count_guard)),
            ("partitions", Json::Array(ids)),
        ]));
    }
    Ok(rows)
}

/// One entry of the fixture's `partitions`.
fn partition_row((relation, quantify, rename): &PartitionKey) -> Json {
    let level = |level: u32| Json::from(u64::from(level));
    Json::object([
        ("relation", Json::from(*relation)),
        (
            "quantify",
            Json::Array(quantify.iter().map(|&at| level(at)).collect()),
        ),
        (
            "rename",
            Json::Array(
                rename
                    .iter()
                    .map(|&(source, target)| Json::Array(vec![level(source), level(target)]))
                    .collect(),
            ),
        ),
    ])
}

/// The body of the replay fixture of the bound model: `levels`,
/// `variables`, `initial`, `constraint`, `initial_generated`, `actions`,
/// `checks`, `count`, `partitions` and `nodes`.
///
/// # Errors
///
/// A stop, or [`Error::NotPorted`] for a value-permutation model.
pub fn export(cx: &mut Cx<'_>) -> Result<Json, Error> {
    let actions = partition::actions(cx)?;
    let checks = checks(cx, &actions)?;
    let count = count_equations(cx)?;
    let width = cx.model.width;
    let mut encoder = Encoder::new(cx.manager);

    let variables: Vec<Json> = (0..width)
        .map(|index| {
            let bit = Bit(index);
            Json::object([
                ("name", Json::from(format!("b{index}"))),
                ("current", Json::from(u64::from(bit.current().index()))),
                ("next", Json::from(u64::from(bit.next().index()))),
            ])
        })
        .collect();
    let initial = encoder.reference(cx.manager, &cx.model.initial)?;
    let constraint = encoder.reference(cx.manager, &cx.model.constraint)?;
    let mut partitions: OrderedMap<PartitionKey, usize> = OrderedMap::new();
    let action_rows = action_rows(cx.manager, &mut encoder, &actions, &mut partitions)?;
    let mut check_rows = Vec::with_capacity(checks.len());
    for check in &checks {
        let holds = encoder.reference(cx.manager, &check.holds)?;
        check_rows.push(Json::object([
            ("name", Json::from(check.name.as_str())),
            ("kind", Json::from(check.kind)),
            ("when", Json::from("layer")),
            ("holds", Json::from(holds)),
        ]));
    }
    let mut permutations = Vec::with_capacity(count.len());
    for equations in &count {
        let mut refs = Vec::with_capacity(equations.len());
        for equation in equations {
            refs.push(Json::from(encoder.reference(cx.manager, equation)?));
        }
        permutations.push(Json::Array(refs));
    }
    let partition_rows: Vec<Json> = partitions.keys().map(partition_row).collect();
    let nodes: Vec<Json> = encoder
        .nodes
        .iter()
        .map(|node| Json::Array(node.iter().map(|&value| Json::from(value)).collect()))
        .collect();
    Ok(Json::object([
        ("levels", Json::from(u64::from(width) * 2)),
        ("variables", Json::Array(variables)),
        ("initial", Json::from(initial)),
        ("constraint", Json::from(constraint)),
        (
            "initial_generated",
            Json::from(cx.model.initial_generated.to_string()),
        ),
        ("actions", Json::Array(action_rows)),
        ("checks", Json::Array(check_rows)),
        (
            "count",
            Json::object([("permutations", Json::Array(permutations))]),
        ),
        ("partitions", Json::Array(partition_rows)),
        ("nodes", Json::Array(nodes)),
    ]))
}

#[cfg(test)]
mod tests {
    use super::permutations;

    #[test]
    fn permutations_come_in_itertools_order() {
        assert_eq!(permutations(0), vec![Vec::<usize>::new()]);
        assert_eq!(permutations(1), vec![vec![0]]);
        assert_eq!(
            permutations(3),
            vec![
                vec![0, 1, 2],
                vec![0, 2, 1],
                vec![1, 0, 2],
                vec![1, 2, 0],
                vec![2, 0, 1],
                vec![2, 1, 0]
            ]
        );
    }
}
