//! The oxidd back end: a complement-edge BDD from the `oxidd` crate.
//!
//! oxidd stores the same canonical form as the in-house back end (true
//! terminal, regular then-edge), so traversal maps one to one. Three things
//! are layered on top because oxidd does not offer them:
//!
//! - support, DAG size, the model count over a chosen variable list and the
//!   predicate export walk oxidd's nodes with this crate's own algorithms;
//! - renaming is oxidd's general substitution with variables as replacements;
//! - cancellation is polled between operations, since oxidd's recursions
//!   cannot be interrupted, and the node budget is oxidd's fixed node-store
//!   capacity.

use std::collections::HashMap;
use std::fmt;

use num_bigint::BigUint;
use oxidd::bcdd::{BCDDFunction, BCDDManagerRef};
use oxidd::util::{AllocResult, Ref};
use oxidd::{
    BooleanFunction, BooleanFunctionQuant, BooleanOperator, Function, FunctionSubst, HasLevel,
    InnerNode, Manager, ManagerRef, Node, Subst,
};

use crate::dag::{self, Dag};
use crate::{
    BddError, BddManager, BddNode, CancelHook, Config, ImageAction, PredicateNodes, Stats, Var,
};

/// Node-store capacity without a budget. oxidd reserves the store up front
/// and touches it as nodes are created.
const DEFAULT_CAPACITY: usize = 1 << 26;
const DEFAULT_CACHE_LOG2: u8 = 22;
const MIN_GC_TRIGGER: usize = 1 << 20;
/// Planning sizes for a memory estimate: a node with its unique-table slot,
/// and a computed-cache entry.
const NODE_BYTES: usize = 24;
const CACHE_ENTRY_BYTES: usize = 32;

/// oxidd's stored diagram, seen through this crate's traversal interface.
struct View<'a, M>(&'a M);

impl<'a, M> Dag for View<'a, M>
where
    M: Manager,
    M::InnerNode: HasLevel,
{
    type Edge = Ref<'a, M::Edge>;

    fn key(&self, edge: Self::Edge) -> u64 {
        ((edge.node_id() as u64) << 1) | u64::from(self.is_complemented(edge))
    }

    fn is_complemented(&self, edge: Self::Edge) -> bool {
        edge.tag() != M::EdgeTag::default()
    }

    fn regular(&self, edge: Self::Edge) -> Self::Edge {
        edge.with_tag(M::EdgeTag::default())
    }

    fn expand(&self, edge: Self::Edge) -> Option<(u32, Self::Edge, Self::Edge)> {
        let Node::Inner(node) = self.0.get_node(edge) else {
            return None;
        };
        // A complemented parent flips the tag of both children.
        let tag = edge.tag();
        let apply = |child: Self::Edge| {
            if tag == M::EdgeTag::default() {
                child
            } else if child.tag() == tag {
                child.with_tag(M::EdgeTag::default())
            } else {
                child.with_tag(tag)
            }
        };
        // oxidd keeps the then-child first. Levels equal variable numbers
        // because the order is never changed.
        Some((node.level(), apply(node.child(1)), apply(node.child(0))))
    }
}

/// A function of an [`OxiddManager`].
///
/// ```
/// use dive_bdd::{BddManager, Config, OxiddManager, Var};
///
/// # fn main() -> Result<(), dive_bdd::BddError> {
/// let mut m = OxiddManager::from_order(["a"], Config::default().with_node_budget(1 << 12))?;
/// let a = m.var(Var::new(0))?;
/// let not_a = m.not(&a)?;
/// assert_ne!(a, not_a);
/// assert_eq!(m.not(&not_a)?, a);
/// # Ok(())
/// # }
/// ```
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct OxiddBdd(BCDDFunction);

impl fmt::Debug for OxiddBdd {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (id, complemented) = self.0.with_manager_shared(|manager, edge| {
            (edge.node_id(), View(manager).is_complemented(edge))
        });
        let sign = if complemented { "~" } else { "" };
        write!(f, "OxiddBdd({sign}{id})")
    }
}

/// A BDD manager backed by oxidd.
///
/// The node budget is the capacity of oxidd's node store, which is reserved
/// when the manager is created; without a budget the capacity is 2^26 nodes.
///
/// ```
/// use dive_bdd::{BddManager, Config, OxiddManager, Var};
///
/// # fn main() -> Result<(), dive_bdd::BddError> {
/// let config = Config::default().with_node_budget(1 << 12);
/// let mut m = OxiddManager::from_order(["a", "b"], config)?;
/// let (a, b) = (m.var(Var::new(0))?, m.var(Var::new(1))?);
/// let f = m.and(&a, &b)?;
/// assert_eq!(m.sat_count(&f, &[Var::new(0), Var::new(1)])?, 1u32.into());
/// # Ok(())
/// # }
/// ```
pub struct OxiddManager {
    manager: BCDDManagerRef,
    names: Vec<String>,
    by_name: HashMap<String, Var>,
    top: BCDDFunction,
    bottom: BCDDFunction,
    /// Variable-set cubes for quantification, by sorted variable list.
    cubes: HashMap<Vec<u32>, BCDDFunction>,
    /// Renamings by sorted pair list. Reusing them keeps oxidd's global
    /// substitution counter from running out and lets its cache hit.
    renames: HashMap<Vec<(u32, u32)>, Subst<BCDDFunction>>,
    cancel: Option<CancelHook>,
    budget: usize,
    gc_trigger: usize,
    gc_threshold: usize,
    peak: usize,
    gc_runs: u64,
}

impl fmt::Debug for OxiddManager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OxiddManager")
            .field("vars", &self.names.len())
            .field("stats", &self.stats())
            .finish_non_exhaustive()
    }
}

impl OxiddManager {
    fn function<'a>(&self, f: &'a OxiddBdd) -> Result<&'a BCDDFunction, BddError> {
        if f.0.manager_ref() == self.manager {
            Ok(&f.0)
        } else {
            Err(BddError::ForeignHandle)
        }
    }

    fn number(&self, var: Var) -> Result<u32, BddError> {
        if (var.index() as usize) < self.names.len() {
            Ok(var.index())
        } else {
            Err(BddError::UnknownVariable(var))
        }
    }

    fn numbers(&self, vars: &[Var]) -> Result<Vec<u32>, BddError> {
        let mut numbers = vars
            .iter()
            .map(|&var| self.number(var))
            .collect::<Result<Vec<_>, _>>()?;
        numbers.sort_unstable();
        numbers.dedup();
        Ok(numbers)
    }

    fn node_count(&self) -> usize {
        self.manager
            .with_manager_shared(|manager| manager.num_inner_nodes())
    }

    /// Collect under the exclusive lock. oxidd also collects from its own
    /// thread near capacity, under the shared lock, and a collection that
    /// overlaps that one would return without freeing anything.
    fn collect(&mut self) {
        self.manager.with_manager_exclusive(|manager| {
            manager.gc();
        });
        let live = self.node_count();
        self.gc_trigger = (live * 2).max(self.gc_threshold);
        if self.gc_trigger > self.budget {
            self.gc_trigger = (self.budget - self.budget / 8).max(live + self.budget / 16);
        }
        self.gc_runs += 1;
    }

    /// Run one operation between two safe points: poll the cancellation
    /// hook, collect accumulated garbage, and retry once after a collection
    /// if the node store is full.
    fn run(
        &mut self,
        mut operation: impl FnMut(&mut Self) -> Result<BCDDFunction, BddError>,
    ) -> Result<OxiddBdd, BddError> {
        if self.cancel.as_ref().is_some_and(|cancel| cancel()) {
            return Err(BddError::Cancelled);
        }
        if self.node_count() >= self.gc_trigger {
            self.collect();
        }
        let mut outcome = operation(self);
        if matches!(outcome, Err(BddError::NodeBudgetExceeded { .. })) {
            self.collect();
            outcome = operation(self);
        }
        self.peak = self.peak.max(self.node_count());
        outcome.map(OxiddBdd)
    }

    fn alloc<T>(&self, result: AllocResult<T>) -> Result<T, BddError> {
        result.map_err(|_| BddError::NodeBudgetExceeded {
            budget: self.budget,
        })
    }

    fn variable(&self, number: u32) -> Result<BCDDFunction, BddError> {
        let result = self
            .manager
            .with_manager_shared(|manager| BCDDFunction::var(manager, number));
        self.alloc(result)
    }

    /// The sorted variable-number pairs of a renaming.
    fn renaming_key(&self, pairs: &[(Var, Var)]) -> Result<Vec<(u32, u32)>, BddError> {
        let mut key = pairs
            .iter()
            .map(|&(from, to)| Ok((self.number(from)?, self.number(to)?)))
            .collect::<Result<Vec<_>, BddError>>()?;
        key.sort_unstable();
        if let Some(pair) = key.windows(2).find(|pair| pair[0].0 == pair[1].0) {
            return Err(BddError::DuplicateVariable(
                self.names[pair[0].0 as usize].clone(),
            ));
        }
        Ok(key)
    }

    /// Keep oxidd's substitution for the renaming `key`.
    fn register_renaming(&mut self, key: &[(u32, u32)]) -> Result<(), BddError> {
        if !self.renames.contains_key(key) {
            let targets = key
                .iter()
                .map(|&(_, to)| self.variable(to))
                .collect::<Result<Vec<_>, _>>()?;
            let sources = key.iter().map(|&(from, _)| from).collect::<Vec<_>>();
            self.renames
                .insert(key.to_vec(), Subst::new(sources, targets));
        }
        Ok(())
    }

    /// The conjunction of the variables `numbers`, oxidd's variable set.
    fn var_set(&mut self, numbers: &[u32]) -> Result<BCDDFunction, BddError> {
        if let Some(cube) = self.cubes.get(numbers) {
            return Ok(cube.clone());
        }
        let mut cube = self.top.clone();
        for &number in numbers.iter().rev() {
            let var = self.variable(number)?;
            cube = self.alloc(var.and(&cube))?;
        }
        self.cubes.insert(numbers.to_vec(), cube.clone());
        Ok(cube)
    }

    fn substitute(
        &self,
        f: &BCDDFunction,
        substitution: &Subst<BCDDFunction>,
    ) -> Result<BCDDFunction, BddError> {
        self.alloc(f.substitute(substitution))
    }
}

impl BddManager for OxiddManager {
    type Bdd = OxiddBdd;

    fn from_order<I, S>(names: I, config: Config) -> Result<Self, BddError>
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let names: Vec<String> = names.into_iter().map(Into::into).collect();
        let count = u32::try_from(names.len()).map_err(|_| BddError::TooManyVariables)?;
        let mut by_name = HashMap::with_capacity(names.len());
        for (index, name) in (0..count).zip(&names) {
            if by_name.insert(name.clone(), Var::new(index)).is_some() {
                return Err(BddError::DuplicateVariable(name.clone()));
            }
        }
        let budget = config.node_budget.unwrap_or(DEFAULT_CAPACITY);
        // oxidd's cache holds a power of two.
        let cache = 1usize
            << config
                .planned_cache_entries(CACHE_ENTRY_BYTES, DEFAULT_CACHE_LOG2)
                .clamp(1 << 10, 1 << 30)
                .ilog2();
        let gc_threshold = config.planned_gc_threshold(NODE_BYTES, MIN_GC_TRIGGER);
        let manager = oxidd::bcdd::new_manager(budget, cache, 1);
        let (top, bottom) = manager.with_manager_exclusive(|manager| {
            manager.add_vars(count);
            (BCDDFunction::t(manager), BCDDFunction::f(manager))
        });
        Ok(Self {
            manager,
            names,
            by_name,
            top,
            bottom,
            cubes: HashMap::new(),
            renames: HashMap::new(),
            cancel: config.cancel,
            budget,
            gc_trigger: gc_threshold.min(budget - budget / 8),
            gc_threshold,
            peak: 0,
            gc_runs: 0,
        })
    }

    fn var_count(&self) -> usize {
        self.names.len()
    }

    fn var_name(&self, var: Var) -> Option<&str> {
        self.names.get(var.index() as usize).map(String::as_str)
    }

    fn var_by_name(&self, name: &str) -> Option<Var> {
        self.by_name.get(name).copied()
    }

    fn constant(&self, value: bool) -> OxiddBdd {
        OxiddBdd(if value {
            self.top.clone()
        } else {
            self.bottom.clone()
        })
    }

    fn is_true(&self, f: &OxiddBdd) -> bool {
        f.0 == self.top
    }

    fn is_false(&self, f: &OxiddBdd) -> bool {
        f.0 == self.bottom
    }

    fn var(&mut self, var: Var) -> Result<OxiddBdd, BddError> {
        let number = self.number(var)?;
        self.run(|this| this.variable(number))
    }

    fn not(&mut self, f: &OxiddBdd) -> Result<OxiddBdd, BddError> {
        let f = self.function(f)?;
        self.alloc(f.not()).map(OxiddBdd)
    }

    fn and(&mut self, f: &OxiddBdd, g: &OxiddBdd) -> Result<OxiddBdd, BddError> {
        let (f, g) = (self.function(f)?, self.function(g)?);
        self.run(|this| this.alloc(f.and(g)))
    }

    fn or(&mut self, f: &OxiddBdd, g: &OxiddBdd) -> Result<OxiddBdd, BddError> {
        let (f, g) = (self.function(f)?, self.function(g)?);
        self.run(|this| this.alloc(f.or(g)))
    }

    fn xor(&mut self, f: &OxiddBdd, g: &OxiddBdd) -> Result<OxiddBdd, BddError> {
        let (f, g) = (self.function(f)?, self.function(g)?);
        self.run(|this| this.alloc(f.xor(g)))
    }

    fn equiv(&mut self, f: &OxiddBdd, g: &OxiddBdd) -> Result<OxiddBdd, BddError> {
        let (f, g) = (self.function(f)?, self.function(g)?);
        self.run(|this| this.alloc(f.equiv(g)))
    }

    fn ite(&mut self, f: &OxiddBdd, g: &OxiddBdd, h: &OxiddBdd) -> Result<OxiddBdd, BddError> {
        let (f, g, h) = (self.function(f)?, self.function(g)?, self.function(h)?);
        self.run(|this| this.alloc(f.ite(g, h)))
    }

    fn exist(&mut self, f: &OxiddBdd, vars: &[Var]) -> Result<OxiddBdd, BddError> {
        let f = self.function(f)?;
        let numbers = self.numbers(vars)?;
        self.run(|this| {
            let set = this.var_set(&numbers)?;
            this.alloc(f.exists(&set))
        })
    }

    fn and_exists(
        &mut self,
        f: &OxiddBdd,
        g: &OxiddBdd,
        vars: &[Var],
    ) -> Result<OxiddBdd, BddError> {
        let (f, g) = (self.function(f)?, self.function(g)?);
        let numbers = self.numbers(vars)?;
        self.run(|this| {
            let set = this.var_set(&numbers)?;
            this.alloc(f.apply_exists(BooleanOperator::And, g, &set))
        })
    }

    fn rename(&mut self, f: &OxiddBdd, pairs: &[(Var, Var)]) -> Result<OxiddBdd, BddError> {
        let f = self.function(f)?;
        let key = self.renaming_key(pairs)?;
        self.run(|this| {
            this.register_renaming(&key)?;
            match this.renames.get(&key) {
                Some(substitution) => this.substitute(f, substitution),
                None => Err(BddError::Internal("renaming not registered")),
            }
        })
    }

    fn compose(
        &mut self,
        f: &OxiddBdd,
        substitution: &[(Var, OxiddBdd)],
    ) -> Result<OxiddBdd, BddError> {
        let f = self.function(f)?;
        let mut pairs = substitution
            .iter()
            .map(|(var, function)| Ok((self.number(*var)?, self.function(function)?.clone())))
            .collect::<Result<Vec<_>, BddError>>()?;
        pairs.sort_unstable_by_key(|pair| pair.0);
        if let Some(pair) = pairs.windows(2).find(|pair| pair[0].0 == pair[1].0) {
            return Err(BddError::DuplicateVariable(
                self.names[pair[0].0 as usize].clone(),
            ));
        }
        let (vars, replacements): (Vec<u32>, Vec<BCDDFunction>) = pairs.into_iter().unzip();
        let substitution = Subst::new(vars, replacements);
        self.run(|this| this.substitute(f, &substitution))
    }

    fn cube(&mut self, literals: &[(Var, bool)]) -> Result<OxiddBdd, BddError> {
        let mut sorted = literals
            .iter()
            .map(|&(var, value)| Ok((self.number(var)?, value)))
            .collect::<Result<Vec<_>, BddError>>()?;
        sorted.sort_unstable();
        sorted.dedup();
        if sorted.windows(2).any(|pair| pair[0].0 == pair[1].0) {
            return Ok(self.constant(false));
        }
        self.run(|this| {
            let mut cube = this.top.clone();
            for &(number, value) in sorted.iter().rev() {
                let var = this.variable(number)?;
                let literal = if value { var } else { this.alloc(var.not())? };
                cube = this.alloc(literal.and(&cube))?;
            }
            Ok(cube)
        })
    }

    fn node(&self, f: &OxiddBdd) -> Result<BddNode<OxiddBdd>, BddError> {
        let f = self.function(f)?;
        Ok(match f.cofactors() {
            None => BddNode::Terminal(*f == self.top),
            Some((high, low)) => BddNode::Inner {
                var: Var::new(
                    f.with_manager_shared(|manager, edge| manager.get_node(edge).level()),
                ),
                low: OxiddBdd(low),
                high: OxiddBdd(high),
            },
        })
    }

    fn is_complemented(&self, f: &OxiddBdd) -> Result<bool, BddError> {
        Ok(self
            .function(f)?
            .with_manager_shared(|manager, edge| View(manager).is_complemented(edge)))
    }

    fn support(&self, f: &OxiddBdd) -> Result<Vec<Var>, BddError> {
        let vars = self
            .function(f)?
            .with_manager_shared(|manager, edge| dag::support(&View(manager), edge));
        Ok(vars.into_iter().map(Var::new).collect())
    }

    fn dag_size(&self, f: &OxiddBdd) -> Result<usize, BddError> {
        Ok(self
            .function(f)?
            .with_manager_shared(|manager, edge| dag::dag_size(&View(manager), edge)))
    }

    fn sat_count(&self, f: &OxiddBdd, vars: &[Var]) -> Result<BigUint, BddError> {
        let (table, width) = dag::positions(vars, self.names.len())?;
        self.function(f)?.with_manager_shared(|manager, edge| {
            dag::sat_count(&View(manager), edge, &table, width)
        })
    }

    fn export_nodes(&self, bits: &[Var], roots: &[&OxiddBdd]) -> Result<PredicateNodes, BddError> {
        let table = dag::bit_table(bits, self.names.len())?;
        let functions = roots
            .iter()
            .map(|root| self.function(root))
            .collect::<Result<Vec<_>, _>>()?;
        self.manager.with_manager_shared(|manager| {
            let edges = functions
                .iter()
                .map(|function| function.as_edge(manager))
                .collect::<Vec<_>>();
            dag::export(&View(manager), &edges, &table)
        })
    }

    fn image(
        &mut self,
        states: &OxiddBdd,
        actions: &[ImageAction<OxiddBdd>],
        threads: usize,
    ) -> Result<OxiddBdd, BddError> {
        let threads = threads.min(actions.len());
        if threads <= 1 {
            return crate::image_on_this_thread(self, states, actions);
        }
        // oxidd's manager is shared between threads: each thread computes
        // the images of every `threads`-th action with oxidd's own
        // operations, and the unions are joined here.
        let states = self.function(states)?.clone();
        let mut plan = Vec::with_capacity(actions.len());
        for action in actions {
            let mut parts = Vec::with_capacity(action.parts.len());
            for part in &action.parts {
                let key = self.renaming_key(&part.rename)?;
                self.register_renaming(&key)?;
                let numbers = self.numbers(&part.quantify)?;
                let cube = self.var_set(&numbers)?;
                parts.push((self.function(&part.relation)?.clone(), cube, key));
            }
            plan.push((self.function(&action.guard)?.clone(), parts));
        }
        if self.cancel.as_ref().is_some_and(|cancel| cancel()) {
            return Err(BddError::Cancelled);
        }
        if self.node_count() >= self.gc_trigger {
            self.collect();
        }
        let full = BddError::NodeBudgetExceeded {
            budget: self.budget,
        };
        let (plan, renames, states, full) = (&plan, &self.renames, &states, &full);
        let unions: Vec<Result<Option<BCDDFunction>, BddError>> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..threads)
                .map(|worker| {
                    scope.spawn(move || {
                        let mut union: Option<BCDDFunction> = None;
                        for (guard, parts) in plan.iter().skip(worker).step_by(threads) {
                            let mut image = states.and(guard).map_err(|_| full.clone())?;
                            for (relation, cube, key) in parts {
                                let renaming = renames
                                    .get(key)
                                    .ok_or(BddError::Internal("renaming not registered"))?;
                                image = image
                                    .apply_exists(BooleanOperator::And, relation, cube)
                                    .and_then(|product| product.substitute(renaming))
                                    .map_err(|_| full.clone())?;
                            }
                            union = Some(match union {
                                None => image,
                                Some(union) => union.or(&image).map_err(|_| full.clone())?,
                            });
                        }
                        Ok(union)
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|handle| {
                    handle
                        .join()
                        .unwrap_or(Err(BddError::Internal("image worker panicked")))
                })
                .collect()
        });
        let mut result = self.bottom.clone();
        for union in unions {
            if let Some(union) = union? {
                result = self.alloc(result.or(&union))?;
            }
        }
        self.peak = self.peak.max(self.node_count());
        Ok(OxiddBdd(result))
    }

    fn stats(&self) -> Stats {
        let nodes = self.node_count();
        Stats {
            nodes,
            peak_nodes: self.peak.max(nodes),
            gc_runs: self.gc_runs,
        }
    }

    fn collect_garbage(&mut self) {
        self.collect();
    }
}
