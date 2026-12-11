//! Instance renamings resolved to the names they rename.
//!
//! `INSTANCE M` without `WITH` substitutes every constant and variable of
//! `M` by the root symbol of the same name, and `WITH x <- x` does so
//! explicitly. When every substitution of a declaration in the whole
//! specification names the same plain target, the dynamic lookup of
//! [`Expr::SubstRef`] always yields that target: for a variable, also under
//! `ENABLED` and inside a primed expression, where TLC's cut-off lookup
//! falls back to the root variable of the same name.
//! [`Ir::with_renamings_resolved`] writes such references as the target
//! itself, and drops the substitution nodes whose bindings are all resolved.

use std::collections::{BTreeMap, BTreeSet};

use crate::{Arg, ConstId, DeclId, Expr, ExprId, Ir, OpRef, Symbol, VarId};

/// What every substitution of one declaration names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    /// A root variable, unprimed.
    Var(VarId),
    /// A constant no instance substitutes.
    Const(ConstId),
}

/// The binding values of each substituted declaration, and the declarations
/// some substitution or reference treats as an operator.
struct Uses {
    values: BTreeMap<DeclId, Vec<ExprId>>,
    operators: BTreeSet<DeclId>,
}

fn uses(ir: &Ir) -> Uses {
    let mut uses = Uses {
        values: BTreeMap::new(),
        operators: BTreeSet::new(),
    };
    for node in &ir.exprs {
        if let Expr::Subst { bindings, .. } = &node.expr {
            for b in bindings {
                match &b.value {
                    Arg::Expr { expr, .. } => uses.values.entry(b.decl).or_default().push(*expr),
                    Arg::Op { .. } => {
                        uses.operators.insert(b.decl);
                    }
                }
            }
        }
        for r in node.expr.op_refs() {
            if let OpRef::Subst(d) = r {
                uses.operators.insert(*d);
            }
        }
    }
    uses
}

struct Resolver<'a> {
    ir: &'a Ir,
    uses: Uses,
    memo: BTreeMap<DeclId, Option<Target>>,
}

impl Resolver<'_> {
    /// The target every substitution of `decl` names, if there is one and
    /// every lookup of `decl` yields it.
    fn resolve(&mut self, decl: DeclId, depth: usize) -> Option<Target> {
        if let Some(found) = self.memo.get(&decl) {
            return *found;
        }
        // A cycle or an implausibly deep chain resolves to nothing.
        self.memo.insert(decl, None);
        let found = if depth > 64 {
            None
        } else {
            self.compute(decl, depth)
        };
        self.memo.insert(decl, found);
        found
    }

    fn compute(&mut self, decl: DeclId, depth: usize) -> Option<Target> {
        let d = self.ir.decls.get(decl.index())?;
        if d.arity != 0 || self.uses.operators.contains(&decl) {
            return None;
        }
        let values = self.uses.values.get(&decl)?.clone();
        let mut target: Option<Target> = None;
        for value in values {
            let this = match &self.ir.exprs.get(value.index())?.expr {
                Expr::Var { var, primed: false } => Target::Var(*var),
                Expr::Const(c) => Target::Const(*c),
                Expr::SubstRef {
                    decl: inner,
                    primed: false,
                } => self.resolve(*inner, depth + 1)?,
                _ => return None,
            };
            match target {
                Some(t) if t != this => return None,
                _ => target = Some(this),
            }
        }
        let target = target?;
        // A declaration in the root module's context is also read where no
        // instance binds it, as itself. Any other one is read only inside
        // the definitions of the modules instances bind it in, and SANY
        // requires each instance to bind every declaration of its module.
        let visible = self.ir.modules.get(self.ir.root.index()).is_some_and(|m| {
            m.context
                .iter()
                .any(|(_, symbol)| *symbol == Symbol::Decl(decl))
        });
        let admitted = match target {
            // TLC's cut-off lookup reads the root variable of the
            // declaration's name, so only a renaming to that name is exact.
            Target::Var(v) => {
                d.variable
                    && (!visible || d.var == Some(v))
                    && self
                        .ir
                        .vars
                        .get(v.index())
                        .and_then(|root| self.ir.decls.get(root.index()))
                        .is_some_and(|root| root.name == d.name)
            }
            Target::Const(c) => !d.variable && (!visible || d.constant == Some(c)),
        };
        admitted.then_some(target)
    }
}

impl Ir {
    /// A copy in which references to declarations that every instance
    /// substitutes by the same root variable of their name, or by the same
    /// unsubstituted constant, read that target directly, and substitution
    /// nodes whose bindings are all such renamings are replaced by their
    /// bodies. Definitions whose body was such a node are no longer marked
    /// as instantiated ([`crate::Def::source`]). Everything else is
    /// unchanged: a declaration substituted by anything else, or by
    /// different targets in different instances, keeps its
    /// [`Expr::SubstRef`]s.
    ///
    /// The copy evaluates as the original under TLC's substitution rules. It
    /// is meant for consumers that do not model dynamic substitution; bind
    /// configurations against the original.
    ///
    /// ```
    /// use dive_ir::{Expr, lower};
    /// use dive_sema::Options;
    ///
    /// let inner = "---- MODULE Inner ----\nVARIABLE x\nInit == x = 0\n====\n";
    /// let dir = std::env::temp_dir().join(format!("dive-ir-renaming-{}", std::process::id()));
    /// std::fs::create_dir_all(&dir)?;
    /// std::fs::write(dir.join("Inner.tla"), inner)?;
    /// std::fs::write(dir.join("Outer.tla"), "---- MODULE Outer ----\nVARIABLE x\nINSTANCE Inner\n====\n")?;
    /// let analysis = dive_sema::analyze_file(&dir.join("Outer.tla"), &Options::default())?;
    /// let ir = lower(&analysis).map_err(|e| format!("{e:?}"))?;
    /// let resolved = ir.with_renamings_resolved();
    /// let init = resolved.root_def("Init").ok_or("Init")?;
    /// assert!(resolved.def(init).source.is_none());
    /// assert!(resolved.nodes().iter().all(|n| !matches!(n.expr, Expr::SubstRef { .. })));
    /// # std::fs::remove_dir_all(&dir)?;
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn with_renamings_resolved(&self) -> Ir {
        let targets = self.renaming_targets();
        if targets.is_empty() {
            return self.clone();
        }
        let mut out = self.clone();
        for node in &mut out.exprs {
            if let Expr::SubstRef { decl, primed } = node.expr
                && let Some(target) = targets.get(&decl)
            {
                node.expr = match *target {
                    Target::Var(var) => Expr::Var { var, primed },
                    // A constant is the same in either state.
                    Target::Const(c) => Expr::Const(c),
                };
            }
        }
        let dissolved = |e: &Expr| {
            matches!(e, Expr::Subst { bindings, .. }
                if bindings.iter().all(|b| targets.contains_key(&b.decl)))
        };
        let mut replaced = Vec::new();
        for (i, node) in out.exprs.iter().enumerate() {
            if !dissolved(&node.expr) {
                continue;
            }
            let mut body = i;
            for _ in 0..=out.exprs.len() {
                match &out.exprs[body].expr {
                    Expr::Subst { body: b, .. } if dissolved(&out.exprs[body].expr) => {
                        body = b.index();
                    }
                    _ => break,
                }
            }
            if !dissolved(&out.exprs[body].expr) {
                replaced.push((i, out.exprs[body].clone()));
            }
        }
        let mut plain = BTreeSet::new();
        for (i, node) in replaced {
            if !matches!(node.expr, Expr::Subst { .. }) {
                plain.insert(i);
            }
            out.exprs[i] = node;
        }
        for def in &mut out.defs {
            if plain.contains(&def.body.index()) {
                def.source = None;
            }
        }
        crate::analysis::compute_effects(&mut out);
        crate::analysis::compute_hashes(&mut out);
        out
    }

    /// The substituted constants that [`Ir::with_renamings_resolved`]
    /// writes as another constant, each with that constant. The resolved
    /// copy no longer reads them.
    ///
    /// ```
    /// # fn example(ir: &dive_ir::Ir) {
    /// for (renamed, target) in ir.renamed_constants() {
    ///     assert_ne!(renamed, target);
    /// }
    /// # }
    /// ```
    #[must_use]
    pub fn renamed_constants(&self) -> BTreeMap<ConstId, ConstId> {
        self.renaming_targets()
            .into_iter()
            .filter_map(|(d, t)| match (self.decls.get(d.index())?.constant, t) {
                (Some(own), Target::Const(c)) if own != c => Some((own, c)),
                _ => None,
            })
            .collect()
    }

    fn renaming_targets(&self) -> BTreeMap<DeclId, Target> {
        let mut resolver = Resolver {
            ir: self,
            uses: uses(self),
            memo: BTreeMap::new(),
        };
        let substituted: Vec<DeclId> = resolver.uses.values.keys().copied().collect();
        substituted
            .into_iter()
            .filter_map(|d| resolver.resolve(d, 0).map(|t| (d, t)))
            .collect()
    }
}
