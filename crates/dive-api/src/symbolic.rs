//! The input document of the symbolic safety engine.
//!
//! [`SymbolicInput`] is one bound finite safety question: the lowered
//! specification, the values of its constants, and the expressions the
//! configuration names as `INIT`, `NEXT`, `INVARIANT` and `CONSTRAINT`.
//! [`export`] builds it from an analysed specification and the text of a
//! model configuration; [`export_file`] reads both from disk.
//!
//! The JSON form (`serde`) is the interchange format the symbolic worker
//! reads. It is private to one checkout: build the worker and the exporter
//! from the same source. Object keys are written in sorted order.
//! The module belongs to the symbolic preview planned for dive 0.3 and may
//! change before that release.
//!
//! Anything the symbolic engine does not model is refused with an
//! [`ExportError`] naming it; no partial document is produced.
//!
//! # Example
//!
//! ```
//! use dive_api::symbolic::{self, InputFormat, SymbolicInput};
//!
//! let analysis = dive_api::dive_sema::analyze_source(
//!     "Flag.tla",
//!     "---- MODULE Flag ----\n\
//!      VARIABLE on\n\
//!      Init == on = FALSE\n\
//!      Next == on' = ~on\n\
//!      TypeOK == on \\in BOOLEAN\n\
//!      ====\n",
//!     &dive_api::dive_sema::Options::default(),
//! );
//! let input = symbolic::export(
//!     &analysis,
//!     "INIT Init\nNEXT Next\nINVARIANT TypeOK\n",
//!     InputFormat::Safety,
//! )?;
//! assert_eq!(input.invariants[0].name, "TypeOK");
//! assert!(input.check_deadlock);
//!
//! let json = serde_json::to_string(&input)?;
//! let read: SymbolicInput = serde_json::from_str(&json)?;
//! assert_eq!(read, input);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use dive_eval::ConstBinding;
use serde::{Deserialize, Serialize};

pub use dive_ir::{DefId, ExprId, Ir};

pub mod finite;

/// Why no document or report was produced.
///
/// `Display` prints the same text for every class: the message the exporter
/// prints.
///
/// ```
/// use dive_api::symbolic::{self, ExportError, InputFormat};
///
/// let analysis = dive_api::dive_sema::analyze_source(
///     "Flag.tla",
///     "---- MODULE Flag ----\nVARIABLE on\nInit == on = FALSE\nNext == on' = ~on\n====\n",
///     &dive_api::dive_sema::Options::default(),
/// );
/// let refused = symbolic::export(&analysis, "INIT Init\nNEXT Next\nVIEW on\n", InputFormat::Safety);
/// let Err(ExportError::Unsupported { feature }) = refused else {
///     return Err("expected a named refusal".into());
/// };
/// assert_eq!(feature, "symbolic checking admits safety invariants and deadlock only");
///
/// let rejected = symbolic::export(&analysis, "INIT Missing\nNEXT Next\n", InputFormat::Safety);
/// assert!(matches!(rejected, Err(ExportError::Rejected { .. })));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ExportError {
    /// A file could not be read.
    Io {
        /// The file.
        path: PathBuf,
        /// The system's error text.
        message: String,
    },
    /// The specification or configuration has errors, or the model cannot
    /// be bound.
    Rejected {
        /// What is wrong.
        message: String,
    },
    /// The model is valid but uses something the symbolic engine does not
    /// model. Nothing was approximated.
    Unsupported {
        /// The feature, as the exporter names it.
        feature: String,
    },
    /// A supplied finite predicate is malformed: not the expected JSON
    /// shape, the wrong width, an unreadable value, or duplicate or
    /// inadmissible rows.
    Candidate {
        /// What is wrong.
        message: String,
    },
    /// The finite check did not establish its claim: a target invariant is
    /// false, the predicate is not closed or misses an initial state, an
    /// admitted state deadlocks, or evaluation raised an error.
    Failed {
        /// What failed.
        message: String,
    },
    /// A size limit of finite induction was reached.
    Limit {
        /// The limit.
        message: String,
    },
    /// An internal invariant did not hold. This is a bug in dive.
    Internal {
        /// What did not hold.
        message: String,
    },
}

impl ExportError {
    /// The reason, as the exporter prints it.
    ///
    /// ```
    /// use dive_api::symbolic::ExportError;
    ///
    /// let error = ExportError::Unsupported { feature: "VIEW".into() };
    /// assert_eq!(error.message(), "VIEW");
    /// assert_eq!(error.to_string(), "VIEW");
    /// ```
    #[must_use]
    pub fn message(&self) -> &str {
        match self {
            Self::Unsupported { feature: message }
            | Self::Io { message, .. }
            | Self::Rejected { message }
            | Self::Candidate { message }
            | Self::Failed { message }
            | Self::Limit { message }
            | Self::Internal { message } => message,
        }
    }

    /// The same class of error with `prefix` before its message.
    fn prefixed(mut self, prefix: &str) -> Self {
        match &mut self {
            Self::Unsupported { feature: message }
            | Self::Io { message, .. }
            | Self::Rejected { message }
            | Self::Candidate { message }
            | Self::Failed { message }
            | Self::Limit { message }
            | Self::Internal { message } => message.insert_str(0, prefix),
        }
        self
    }
}

impl std::fmt::Display for ExportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for ExportError {}

fn io(path: &Path, error: &std::io::Error) -> ExportError {
    ExportError::Io {
        path: path.to_path_buf(),
        message: error.to_string(),
    }
}

fn rejected(message: impl Into<String>) -> ExportError {
    ExportError::Rejected {
        message: message.into(),
    }
}

fn unsupported(feature: impl Into<String>) -> ExportError {
    ExportError::Unsupported {
        feature: feature.into(),
    }
}

fn candidate(message: impl Into<String>) -> ExportError {
    ExportError::Candidate {
        message: message.into(),
    }
}

fn failed(message: impl Into<String>) -> ExportError {
    ExportError::Failed {
        message: message.into(),
    }
}

fn limit(message: impl Into<String>) -> ExportError {
    ExportError::Limit {
        message: message.into(),
    }
}

fn internal(message: impl Into<String>) -> ExportError {
    ExportError::Internal {
        message: message.into(),
    }
}

/// Which document to build. The JSON form is the document's `format` string.
///
/// ```
/// use dive_api::symbolic::InputFormat;
///
/// assert_eq!(
///     serde_json::to_string(&InputFormat::Safety)?,
///     "\"dive-symbolic-input-v2\""
/// );
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum InputFormat {
    /// Invariants and deadlock of a fully bound model.
    #[serde(rename = "dive-symbolic-input-v2")]
    Safety,
    /// The orbit-proof question: constants may stay unbound and the
    /// configured `[][A]_v` properties are exported as
    /// [`SymbolicInput::step_properties`].
    #[serde(rename = "dive-orbit-proof-input-v1")]
    OrbitProof,
}

/// A configured name and the expression it denotes, written `[name, expr]`.
///
/// ```
/// use dive_api::symbolic::{ExprId, NamedExpr};
///
/// let named = NamedExpr { name: "TypeOK".into(), expr: ExprId(7) };
/// assert_eq!(serde_json::to_string(&named)?, "[\"TypeOK\",7]");
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "(String, ExprId)", into = "(String, ExprId)")]
pub struct NamedExpr {
    /// The name. An unnamed `ASSUME` has the empty name.
    pub name: String,
    /// The expression in [`SymbolicInput::ir`].
    pub expr: ExprId,
}

impl From<(String, ExprId)> for NamedExpr {
    fn from((name, expr): (String, ExprId)) -> Self {
        Self { name, expr }
    }
}

impl From<NamedExpr> for (String, ExprId) {
    fn from(named: NamedExpr) -> Self {
        (named.name, named.expr)
    }
}

/// The value of one declared constant.
///
/// ```
/// use dive_api::symbolic::Constant;
///
/// let unbound: Constant = serde_json::from_str("{\"unbound\":\"N\"}")?;
/// assert_eq!(unbound, Constant::Unbound { unbound: "N".into() });
/// let set: Constant = serde_json::from_str("{\"set\":[1,2]}")?;
/// assert!(matches!(set, Constant::Value(_)));
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Constant {
    /// The configuration leaves the constant unassigned
    /// ([`InputFormat::OrbitProof`] only).
    Unbound {
        /// The constant's name.
        unbound: String,
    },
    /// The assigned value, in the trace value form
    /// ([`crate::trace`], `{"set": [...]}`, `{"model": "a"}` and so on).
    Value(serde_json::Value),
}

/// The configured `SYMMETRY` as explicit permutations of model values.
///
/// ```
/// use dive_api::symbolic::Symmetry;
///
/// let swap = Symmetry { atoms: vec!["a".into(), "b".into()], maps: vec![vec![1, 0]] };
/// assert_eq!(
///     serde_json::to_string(&swap)?,
///     "{\"atoms\":[\"a\",\"b\"],\"maps\":[[1,0]]}"
/// );
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Symmetry {
    /// The model values the permutations move.
    pub atoms: Vec<String>,
    /// Every non-identity permutation of the group: `maps[k][i]` is the
    /// index in `atoms` of the image of `atoms[i]`.
    pub maps: Vec<Vec<usize>>,
}

/// One bound finite safety question for the symbolic engine.
///
/// Expression and definition ids index [`SymbolicInput::ir`]. Every role is a
/// plain definition body: the exporter refuses roles that capture
/// substitutions or bound parameters.
///
/// ```
/// use dive_api::symbolic::{self, InputFormat};
///
/// let analysis = dive_api::dive_sema::analyze_source(
///     "Flag.tla",
///     "---- MODULE Flag ----\nVARIABLE on\nInit == on = FALSE\nNext == on' = ~on\n====\n",
///     &dive_api::dive_sema::Options::default(),
/// );
/// let input = symbolic::export(&analysis, "INIT Init\nNEXT Next\n", InputFormat::Safety)?;
/// assert_eq!(input.format, InputFormat::Safety);
/// assert!(input.invariants.is_empty() && input.symmetry.is_none());
/// assert!(serde_json::to_string(&input)?.starts_with("{\"assumptions\":[]"));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolicInput {
    /// The `ASSUME`s of the bound model, in declaration order.
    pub assumptions: Vec<NamedExpr>,
    /// Whether deadlock is checked, after defaults.
    pub check_deadlock: bool,
    /// One entry per declared constant, in [`Ir::consts`] order.
    pub constants: Vec<Constant>,
    /// The `CONSTRAINT` predicates.
    pub constraints: Vec<ExprId>,
    /// Whether the configuration itself says `CHECK_DEADLOCK TRUE`.
    pub explicit_deadlock: bool,
    /// Which document this is.
    pub format: InputFormat,
    /// The initial predicate.
    pub init: ExprId,
    /// The `INVARIANT`s, in configuration order.
    pub invariants: Vec<NamedExpr>,
    /// The lowered specification, standard modules included.
    #[serde(with = "sorted_ir")]
    pub ir: Arc<Ir>,
    /// The next-state action.
    pub next: ExprId,
    /// Definitions the configuration replaces by a value, in the trace value
    /// form. JSON keys are the decimal definition ids.
    #[serde(with = "overrides")]
    pub overrides: BTreeMap<DefId, serde_json::Value>,
    /// The `SPECIFICATION` name, when the configuration uses one.
    pub specification: Option<String>,
    /// The configured `[][A]_v` properties as step predicates
    /// ([`InputFormat::OrbitProof`] only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step_properties: Option<Vec<NamedExpr>>,
    /// The configured `SYMMETRY`, when there is one.
    pub symmetry: Option<Symmetry>,
}

/// Writes the specification with sorted object keys, the worker's form.
mod sorted_ir {
    use super::{Arc, Ir};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub(super) fn serialize<S: Serializer>(ir: &Arc<Ir>, serializer: S) -> Result<S::Ok, S::Error> {
        serde_json::to_value(&**ir)
            .map_err(serde::ser::Error::custom)?
            .serialize(serializer)
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Arc<Ir>, D::Error> {
        Ir::deserialize(deserializer).map(Arc::new)
    }
}

/// Writes the overrides as an object keyed by decimal definition id, in the
/// string order of those keys.
mod overrides {
    use super::{BTreeMap, DefId};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub(super) fn serialize<S: Serializer>(
        overrides: &BTreeMap<DefId, serde_json::Value>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        overrides
            .iter()
            .map(|(id, value)| (id.0.to_string(), value))
            .collect::<BTreeMap<_, _>>()
            .serialize(serializer)
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<BTreeMap<DefId, serde_json::Value>, D::Error> {
        BTreeMap::<String, serde_json::Value>::deserialize(deserializer)?
            .into_iter()
            .map(|(key, value)| {
                let id = key.parse().map_err(|_| {
                    serde::de::Error::custom(format!("override key {key:?} is not a definition id"))
                })?;
                Ok((DefId(id), value))
            })
            .collect()
    }
}

fn role(m: &dive_model::Model, p: &dive_model::Pred) -> Result<ExprId, ExportError> {
    let def = m.ir.def(p.scope.def());
    if p.scope.has_substitutions() || def.source.is_some() || !def.params.is_empty() {
        return Err(unsupported("unsupported captured role"));
    }
    for i in 0..def.frame.len() {
        let slot = dive_ir::Slot(u32::try_from(i).map_err(|e| internal(e.to_string()))?);
        let view = m
            .evaluator
            .scope_slot(&p.scope, dive_ir::LocalRef { up: 0, slot });
        if !matches!(view, dive_eval::SlotView::Unset) {
            return Err(unsupported("unsupported bound role slot"));
        }
    }
    Ok(p.expr)
}

fn named(
    m: &dive_model::Model,
    roles: &[dive_model::Named],
) -> Result<Vec<NamedExpr>, ExportError> {
    roles
        .iter()
        .map(|x| {
            Ok(NamedExpr {
                name: x.name.clone(),
                expr: role(m, &x.pred)?,
            })
        })
        .collect()
}

fn check_config(cfg: &dive_config::ModelConfig, orbits: bool) -> Result<(), ExportError> {
    if (!orbits && !cfg.properties.is_empty())
        || !cfg.action_constraints.is_empty()
        || cfg.view.is_some()
        || cfg.alias.is_some()
        || !cfg.postconditions.is_empty()
        || cfg.periodic.is_some()
        || cfg.rl_reward.is_some()
        || !cfg.possible.is_empty()
    {
        return Err(unsupported(
            "symbolic checking admits safety invariants and deadlock only",
        ));
    }
    if cfg.constants.iter().any(|entry| {
        !matches!(entry,
        dive_config::ConstantEntry::Assignment { args, module: None, .. } if args.is_empty())
    }) {
        return Err(unsupported(
            "unsupported scoped or operator constant binding",
        ));
    }
    Ok(())
}

fn constants(m: &dive_model::Model, orbits: bool) -> Result<Vec<Constant>, ExportError> {
    let mut constants = Vec::new();
    for &decl in m.ir.consts() {
        let c = m.ir.decl(decl);
        let binding = m
            .evaluator
            .constant_binding(c.constant.ok_or_else(|| internal("constant"))?);
        constants.push(match binding {
            Some(ConstBinding::Value(v)) => Constant::Value(
                dive_trace::value_json::to_json(&v, m.evaluator.options().ctx)
                    .map_err(unsupported)?,
            ),
            None if orbits => Constant::Unbound {
                unbound: c.name.clone(),
            },
            _ => {
                return Err(unsupported(format!(
                    "unsupported constant binding {}",
                    c.name
                )));
            }
        });
    }
    Ok(constants)
}

fn value_overrides(
    m: &dive_model::Model,
) -> Result<BTreeMap<DefId, serde_json::Value>, ExportError> {
    let ctx = m.evaluator.options().ctx;
    let mut overrides = BTreeMap::new();
    for (i, _) in m.ir.defs().iter().enumerate() {
        let id = DefId(u32::try_from(i).map_err(|e| internal(e.to_string()))?);
        if m.evaluator.redirected(id) != id {
            return Err(unsupported("unsupported operator substitution"));
        }
        if let Some(v) = m.evaluator.value_override(id) {
            overrides.insert(
                id,
                dive_trace::value_json::to_json(&v, ctx).map_err(unsupported)?,
            );
        }
    }
    Ok(overrides)
}

fn bind(ir: &Arc<Ir>, config: &str, format: InputFormat) -> Result<SymbolicInput, ExportError> {
    let orbits = format == InputFormat::OrbitProof;
    let cfg = dive_config::parse(config)
        .into_config()
        .ok_or_else(|| rejected("invalid configuration"))?;
    check_config(&cfg, orbits)?;
    let m = dive_model::bind_reachable(ir.clone(), &cfg, &dive_model::BindOptions::tlc())
        .map_err(|e| rejected(format!("{e:?}")))?;
    let symmetry = m
        .prepare_symmetry(
            &cfg,
            dive_model::symmetry::Mode::Checked,
            dive_model::symmetry::Limits::default(),
        )
        .map_err(|e| rejected(format!("{e:?}")))?;
    if symmetry.as_ref().is_some_and(|p| !p.warnings.is_empty()) {
        return Err(unsupported("symmetry startup warning"));
    }
    let symmetry_flag = m.symmetry.as_ref().map(|name| format!("SYMMETRY {name}"));
    if let Some(reason) = m
        .unsupported
        .iter()
        .find(|reason| Some(&reason.feature) != symmetry_flag.as_ref())
    {
        return Err(unsupported(reason.feature.clone()));
    }
    if !m.output.is_empty() {
        return Err(unsupported(format!(
            "unsupported startup diagnostic {:?}",
            m.output
        )));
    }
    if !m.temporals.is_empty()
        || (!orbits && !m.implied_actions.is_empty())
        || !m.implied_inits.is_empty()
        || !m.implied_temporals.is_empty()
    {
        return Err(unsupported("temporal or implied obligations"));
    }
    if m.init.len() != 1 || m.stateful_checking().is_some() {
        return Err(unsupported(
            "unsupported initial-role multiplicity or stateful operator",
        ));
    }
    let init = role(&m, &m.init[0].pred)?;
    let next = role(&m, m.next.as_ref().ok_or_else(|| rejected("missing NEXT"))?)?;
    let invariants = named(&m, &m.invariants)?;
    let assumptions = m
        .assumptions
        .iter()
        .map(|id| {
            let def = ir.def(*id);
            NamedExpr {
                name: def.name.clone(),
                expr: def.body,
            }
        })
        .collect();
    let constraints = m
        .constraints
        .iter()
        .map(|p| role(&m, &p.pred))
        .collect::<Result<Vec<_>, _>>()?;
    let symmetry = symmetry.and_then(|p| p.reduction).map(|r| Symmetry {
        atoms: r
            .universe()
            .iter()
            .map(|atom| atom.as_str().to_owned())
            .collect(),
        maps: r.maps().iter().map(|map| map.images().to_vec()).collect(),
    });
    let constants = constants(&m, orbits)?;
    let overrides = value_overrides(&m)?;
    let step_properties = if orbits {
        Some(named(&m, &m.implied_actions)?)
    } else {
        None
    };
    Ok(SymbolicInput {
        assumptions,
        check_deadlock: m.settings.check_deadlock,
        constants,
        constraints,
        explicit_deadlock: cfg.check_deadlock.as_ref().is_some_and(|flag| flag.value),
        format,
        init,
        invariants,
        ir: Arc::clone(ir),
        next,
        overrides,
        specification: cfg.specification.as_ref().map(|n| n.text.clone()),
        step_properties,
        symmetry,
    })
}

fn lower(analysis: &dive_sema::Analysis) -> Result<Arc<Ir>, ExportError> {
    if !analysis.accepted() {
        return Err(rejected(format!(
            "semantic analysis: {:?}",
            analysis.diagnostics()
        )));
    }
    Ok(Arc::new(
        dive_ir::lower(analysis).map_err(|e| rejected(format!("{e:?}")))?,
    ))
}

/// Builds the document for an analysed specification and the text of its
/// model configuration.
///
/// # Errors
///
/// The specification or configuration is rejected, the model cannot be
/// bound, or it uses something the symbolic engine does not model: temporal
/// properties (outside [`InputFormat::OrbitProof`]), `VIEW`, `ALIAS`, action
/// constraints, operator or scoped constant bindings, roles reached through
/// an instance substitution, or a `SYMMETRY` that starts with a warning.
///
/// ```
/// use dive_api::symbolic::{self, Constant, InputFormat};
///
/// let analysis = dive_api::dive_sema::analyze_source(
///     "Pick.tla",
///     "---- MODULE Pick ----\n\
///      CONSTANT Values\n\
///      VARIABLE x\n\
///      Init == x \\in Values\n\
///      Next == x' \\in Values\n\
///      ====\n",
///     &dive_api::dive_sema::Options::default(),
/// );
/// let input = symbolic::export(
///     &analysis,
///     "INIT Init\nNEXT Next\nCONSTANT Values = {a, b}\n",
///     InputFormat::Safety,
/// )?;
/// assert_eq!(
///     input.constants,
///     [Constant::Value(serde_json::json!({"set": [{"model": "a"}, {"model": "b"}]}))]
/// );
/// # Ok::<(), symbolic::ExportError>(())
/// ```
pub fn export(
    analysis: &dive_sema::Analysis,
    config: &str,
    format: InputFormat,
) -> Result<SymbolicInput, ExportError> {
    bind(&lower(analysis)?, config, format)
}

/// Reads a module and a model configuration from disk and builds the
/// document, as [`export`] does. Extended and instantiated modules are found
/// beside the root module.
///
/// # Errors
///
/// A file cannot be read, or [`export`] refuses the model.
///
/// ```no_run
/// use dive_api::symbolic::{self, InputFormat};
/// use std::path::{Path, PathBuf};
///
/// let input = symbolic::export_file(
///     Path::new("Spec.tla"),
///     Path::new("Spec.cfg"),
///     InputFormat::Safety,
/// )?;
/// println!("{}", serde_json::to_string(&input)?);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn export_file(
    module: &Path,
    config: &Path,
    format: InputFormat,
) -> Result<SymbolicInput, ExportError> {
    let analysis = dive_sema::analyze_file(module, &dive_sema::Options::default())
        .map_err(|e| io(module, &e))?;
    let ir = lower(&analysis)?;
    let text = std::fs::read_to_string(config).map_err(|e| io(config, &e))?;
    bind(&ir, &text, format)
}
