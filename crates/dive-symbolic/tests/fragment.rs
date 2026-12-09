//! The Dialect audit (slice K8a).
//!
//! The Python engine specialises `SourceModel` by subclassing. A scan of
//! `scripts/symbolic/*.py` lists every member a subclass of `SourceModel`
//! overrides (methods and class attributes, constructors aside), and
//! [`OVERRIDES`] says where each one lives in Rust: a hook of
//! `dive_symbolic::dialect::Dialect`, or the whole-values model, which is
//! not a dialect. The tests check that the table and the scan agree in both
//! directions, that every hook exists in the trait with its dispatcher, that
//! every hook serves an override, and that a hook without a call site on
//! the base path yet is one the base body has not been ported for.
//!
//! The scan reads the Python source as text: class headers, then `def`s and
//! attribute assignments at the class body's indentation, skipping
//! triple-quoted strings. It runs until the Python engine is deleted (X7).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Where an overridden Python member lives in Rust.
#[derive(Clone, Copy, Debug)]
enum Home {
    /// A hook of the `Dialect` trait, and the free function of `dialect.rs`
    /// that asks it before the base body (`None` when the base path asks
    /// `cx.dialect` itself: the flags, and `eval`, whose dispatcher is
    /// `eval::eval`).
    Hook {
        hook: &'static str,
        dispatcher: Option<&'static str>,
    },
    /// The whole-values model. `FiniteValueModel` never runs
    /// `SourceModel.__init__`: it has its own manager and evaluator, and
    /// Rust ports it as `whole::Model`. The file is where the member's body
    /// goes.
    Whole(&'static str),
}

const fn hook(hook: &'static str) -> Home {
    Home::Hook {
        hook,
        dispatcher: Some(hook),
    }
}

const fn direct(hook: &'static str) -> Home {
    Home::Hook {
        hook,
        dispatcher: None,
    }
}

/// Every member a subclass of `SourceModel` overrides, by class.
const OVERRIDES: &[(&str, &str, Home)] = &[
    // test_fragment.py's instrumented models.
    ("Cartesian", "pair_exclusion", direct("pair_exclusion")),
    ("Factored", "pair_exclusion", direct("pair_exclusion")),
    // orbit_proof.py
    (
        "FiniteProof",
        "literal",
        Home::Hook {
            hook: "admits_unbound_constants",
            dispatcher: Some("constant"),
        },
    ),
    ("FiniteProof", "eval", direct("eval")),
    ("FiniteProof", "same", hook("same")),
    ("FiniteProof", "pair_exclusion", direct("pair_exclusion")),
    ("FiniteProof", "record_initial", hook("record_initial")),
    // finite_values.py
    ("FiniteValueModel", "node", Home::Whole("src/whole/eval.rs")),
    (
        "FiniteValueModel",
        "branches",
        Home::Whole("src/whole/branches.rs"),
    ),
    (
        "FiniteValueModel",
        "decode",
        Home::Whole("src/whole/search.rs"),
    ),
    (
        "FiniteValueModel",
        "check",
        Home::Whole("src/whole/search.rs"),
    ),
    // check_named_induction.py
    ("InductionModel", "layout_escape", hook("layout_escape")),
    ("InductionModel", "eval", direct("eval")),
    ("InductionModel", "branches", hook("branches")),
    // bounded_path.py
    ("PathModel", "layout_escape", hook("layout_escape")),
    // engine.py
    ("PermutedModel", "counts", hook("counts")),
    (
        "PermutedModel",
        "same_encoding_and_admission",
        hook("same_encoding_and_admission"),
    ),
    // property_proof.py
    (
        "PropertyModel",
        "cluster_record_fields",
        direct("cluster_record_fields"),
    ),
    ("PropertyModel", "layout_types", hook("layout_types")),
    ("PropertyModel", "layout_escape", hook("layout_escape")),
    (
        "PropertyModel",
        "layout_expression",
        hook("layout_expression"),
    ),
    ("PropertyModel", "complete_layout", hook("complete_layout")),
    ("PropertyModel", "eval", direct("eval")),
    ("PropertyModel", "static_set", hook("static_set")),
    ("PropertyModel", "contains", hook("contains")),
    ("PropertyModel", "member_domain", hook("member_domain")),
    ("PropertyModel", "initial_choices", hook("initial_choices")),
    ("PropertyModel", "atom", hook("atom")),
    ("PropertyModel", "bindings", hook("bindings")),
    ("PropertyModel", "boolean", hook("boolean")),
    ("PropertyModel", "encode", hook("encode")),
    ("PropertyModel", "decode", hook("decode")),
    ("PropertyModel", "witness", hook("witness")),
    ("PropertyModel", "build_initial", hook("build_initial")),
    ("PropertyModel", "branches", hook("branches")),
];

/// Hooks whose base-path caller is not ported yet, with the Python caller.
/// A hook leaves this list when its caller lands; K8b empties it.
const PENDING_CALL_SITES: &[(&str, &str)] = &[
    ("cluster_record_fields", "SourceModel.allocate"),
    ("layout_expression", "SourceModel.layout_types"),
    ("complete_layout", "SourceModel.infer_types"),
    ("layout_escape", "SourceModel.encode"),
    (
        "member_domain",
        "SourceModel.bindings, SourceModel.eval, SourceModel.branches",
    ),
    ("initial_choices", "SourceModel.branches"),
    ("bindings", "SourceModel.eval, SourceModel.branches"),
    (
        "static_set",
        "SourceModel.infer_types, SourceModel.allocate, PermutedModel.verify_domain",
    ),
    ("record_initial", "SourceModel.build_initial"),
    ("decode", "SourceModel.witness"),
    (
        "same_encoding_and_admission",
        "SourceModel.same_relation, SourceModel.recheck_refined, SourceModel.check",
    ),
];

/// The hooks that are not overrides: the model kind and the downcast.
const NOT_OVERRIDES: &[&str] = &["kind", "as_any"];

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
}

/// A class of the Python source.
#[derive(Debug)]
struct Class {
    file: String,
    line: usize,
    bases: Vec<String>,
    members: BTreeSet<String>,
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn identifier(text: &str) -> &str {
    let end = text
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(text.len());
    &text[..end]
}

/// The member a line at a class body's indentation defines, if any.
fn member(code: &str) -> Option<&str> {
    let code = code.strip_prefix("async ").unwrap_or(code);
    if let Some(rest) = code.strip_prefix("def ") {
        let name = identifier(rest);
        return (!name.is_empty()).then_some(name);
    }
    let name = identifier(code);
    if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let rest = code[name.len()..].trim_start();
    let assignment = (rest.starts_with('=') && !rest.starts_with("=="))
        || (rest.starts_with(':') && rest.contains('='));
    assignment.then_some(name)
}

/// The classes of one Python file, keyed by name.
fn scan(file: &str, source: &str, classes: &mut Vec<(String, Class)>) -> Result<(), String> {
    // Open classes: (header indentation, body indentation once known, index).
    let mut open: Vec<(usize, Option<usize>, usize)> = Vec::new();
    let mut in_string = false;
    for (number, line) in source.lines().enumerate() {
        let quotes = line.matches("\"\"\"").count() + line.matches("'''").count();
        let toggles = quotes % 2 == 1;
        if in_string {
            in_string ^= toggles;
            continue;
        }
        let code = line.trim_start();
        if code.is_empty() || code.starts_with('#') {
            continue;
        }
        let depth = indent(line);
        while open.last().is_some_and(|&(header, _, _)| depth <= header) {
            open.pop();
        }
        if let Some(last) = open.last_mut() {
            let body = *last.1.get_or_insert(depth);
            if depth == body
                && let Some(name) = member(code)
            {
                classes[last.2].1.members.insert(name.to_owned());
            }
        }
        if let Some(rest) = code.strip_prefix("class ") {
            let name = identifier(rest).to_owned();
            let header = rest[name.len()..].trim_end();
            let bases = if let Some(inner) = header.strip_prefix('(') {
                let inner = inner
                    .strip_suffix("):")
                    .ok_or_else(|| format!("{file}:{}: class header spans lines", number + 1))?;
                inner
                    .split(',')
                    .map(str::trim)
                    .filter(|base| !base.is_empty() && !base.contains('='))
                    .map(|base| base.rsplit('.').next().unwrap_or(base).to_owned())
                    .collect()
            } else if header == ":" {
                Vec::new()
            } else {
                return Err(format!("{file}:{}: unreadable class header", number + 1));
            };
            open.push((depth, None, classes.len()));
            classes.push((
                name,
                Class {
                    file: file.to_owned(),
                    line: number + 1,
                    bases,
                    members: BTreeSet::new(),
                },
            ));
        }
        in_string ^= toggles;
    }
    Ok(())
}

fn python_classes() -> Result<Vec<(String, Class)>, String> {
    let dir = crate_dir().join("../../scripts/symbolic");
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .map_err(|error| format!("{}: {error}", dir.display()))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "py"))
        .collect();
    files.sort();
    let mut classes = Vec::new();
    for path in &files {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        scan(&name, &read(path)?, &mut classes)?;
    }
    Ok(classes)
}

/// Adds the members `class` inherits, through every base the scan knows.
fn inherited(
    by_name: &BTreeMap<&str, Vec<&Class>>,
    class: &Class,
    out: &mut BTreeSet<String>,
) -> Result<(), String> {
    for base in &class.bases {
        match by_name.get(base.as_str()).map(Vec::as_slice) {
            None => {}
            Some([parent]) => {
                out.extend(parent.members.iter().cloned());
                inherited(by_name, parent, out)?;
            }
            Some(_) => {
                return Err(format!(
                    "{}:{}: ambiguous base {base}",
                    class.file, class.line
                ));
            }
        }
    }
    Ok(())
}

/// `(class, member)` for every override in the subtree of `SourceModel`.
fn python_overrides() -> Result<BTreeSet<(String, String)>, String> {
    let classes = python_classes()?;
    let mut by_name: BTreeMap<&str, Vec<&Class>> = BTreeMap::new();
    for (name, class) in &classes {
        by_name.entry(name.as_str()).or_default().push(class);
    }
    let Some(root) = by_name.get("SourceModel") else {
        return Err("no class SourceModel in scripts/symbolic".to_owned());
    };
    if root.len() != 1 {
        return Err("more than one class SourceModel".to_owned());
    }
    // The subtree, by class name.
    let mut subtree: BTreeSet<&str> = BTreeSet::from(["SourceModel"]);
    loop {
        let before = subtree.len();
        for (name, class) in &classes {
            if class
                .bases
                .iter()
                .any(|base| subtree.contains(base.as_str()))
            {
                subtree.insert(name.as_str());
            }
        }
        if subtree.len() == before {
            break;
        }
    }
    let mut overrides = BTreeSet::new();
    for (name, class) in &classes {
        if name == "SourceModel" || !subtree.contains(name.as_str()) {
            continue;
        }
        let mut from_bases = BTreeSet::new();
        inherited(&by_name, class, &mut from_bases)?;
        for member in class.members.intersection(&from_bases) {
            if member != "__init__" {
                overrides.insert((name.clone(), member.clone()));
            }
        }
    }
    Ok(overrides)
}

fn table() -> BTreeSet<(String, String)> {
    OVERRIDES
        .iter()
        .map(|&(class, member, _)| (class.to_owned(), member.to_owned()))
        .collect()
}

/// The text of `pub trait Dialect { ... }`.
fn trait_body(dialect: &str) -> Result<&str, String> {
    let start = dialect
        .find("pub trait Dialect {")
        .ok_or("no `pub trait Dialect` in dialect.rs")?;
    let end = dialect[start..]
        .find("\n}\n")
        .ok_or("unterminated `pub trait Dialect`")?;
    Ok(&dialect[start..start + end])
}

/// The hooks the trait declares, by name.
fn trait_hooks(dialect: &str) -> Result<BTreeSet<String>, String> {
    Ok(trait_body(dialect)?
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("fn "))
        .map(|rest| identifier(rest).to_owned())
        .collect())
}

/// Every Rust source of the crate except `dialect.rs`, concatenated.
fn engine_sources(dir: &Path, out: &mut String) -> Result<(), String> {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|error| format!("{}: {error}", dir.display()))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            engine_sources(&path, out)?;
        } else if path.extension().is_some_and(|ext| ext == "rs")
            && !path.ends_with("src/dialect.rs")
        {
            out.push_str(&read(&path)?);
            out.push('\n');
        }
    }
    Ok(())
}

#[test]
fn every_python_override_is_in_the_table_and_no_other() -> Result<(), String> {
    let scanned = python_overrides()?;
    let listed = table();
    if listed.len() != OVERRIDES.len() {
        return Err("OVERRIDES lists a (class, member) twice".to_owned());
    }
    let missing: Vec<_> = scanned.difference(&listed).collect();
    let stale: Vec<_> = listed.difference(&scanned).collect();
    if missing.is_empty() && stale.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "overrides without a Rust home: {missing:?}; table entries Python no longer overrides: {stale:?}"
        ))
    }
}

#[test]
fn every_hook_is_declared_and_dispatched() -> Result<(), String> {
    let dialect = read(&crate_dir().join("src/dialect.rs"))?;
    let hooks = trait_hooks(&dialect)?;
    let mut errors = Vec::new();
    for &(class, member, home) in OVERRIDES {
        match home {
            Home::Hook { hook, dispatcher } => {
                if !hooks.contains(hook) {
                    errors.push(format!("{class}.{member}: no hook `{hook}` in Dialect"));
                }
                if let Some(function) = dispatcher {
                    let asks = format!("dialect.{hook}(");
                    let declared = dialect.contains(&format!("\npub fn {function}("));
                    if !declared || !dialect.contains(&asks) {
                        errors.push(format!(
                            "{class}.{member}: dialect.rs has no `pub fn {function}` asking `{asks}`"
                        ));
                    }
                }
            }
            Home::Whole(file) => {
                if !crate_dir().join(file).is_file() {
                    errors.push(format!("{class}.{member}: no file {file}"));
                }
            }
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

#[test]
fn every_hook_serves_an_override() -> Result<(), String> {
    let dialect = read(&crate_dir().join("src/dialect.rs"))?;
    let used: BTreeSet<&str> = OVERRIDES
        .iter()
        .filter_map(|&(_, _, home)| match home {
            Home::Hook { hook, .. } => Some(hook),
            Home::Whole(_) => None,
        })
        .chain(NOT_OVERRIDES.iter().copied())
        .collect();
    let orphans: Vec<String> = trait_hooks(&dialect)?
        .into_iter()
        .filter(|hook| !used.contains(hook.as_str()))
        .collect();
    if orphans.is_empty() {
        Ok(())
    } else {
        Err(format!("hooks no Python override needs: {orphans:?}"))
    }
}

#[test]
fn every_hook_has_a_base_path_call_site_or_is_pending() -> Result<(), String> {
    let mut sources = String::new();
    engine_sources(&crate_dir().join("src"), &mut sources)?;
    let mut errors = Vec::new();
    let pending: BTreeSet<&str> = PENDING_CALL_SITES.iter().map(|&(hook, _)| hook).collect();
    let mut checked = BTreeSet::new();
    for &(_, _, home) in OVERRIDES {
        let Home::Hook { hook, dispatcher } = home else {
            continue;
        };
        if !checked.insert(hook) {
            continue;
        }
        let called = sources.contains(&format!("dialect.{hook}("))
            || dispatcher
                .is_some_and(|function| sources.contains(&format!("dialect::{function}(")));
        if !called && !pending.contains(hook) {
            errors.push(format!(
                "hook `{hook}` has no call site outside dialect.rs and is not pending"
            ));
        }
    }
    for hook in &pending {
        if !checked.contains(hook) {
            errors.push(format!(
                "pending hook `{hook}` is not a hook of any override"
            ));
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

#[test]
fn the_scanner_reads_members_and_skips_strings() -> Result<(), String> {
    let source = "class SourceModel(FiniteRelation):\n    \"\"\"Doc.\n    def hidden(self):\n    \"\"\"\n    flag = False\n\n    def run(self):\n        x = 1\n        def inner():\n            pass\n\n\ndef helper():\n    class Local(engine.SourceModel):\n        def run(self, a,\n                b):\n            return a == b\n        flag = True\n    return Local\n";
    let mut classes = Vec::new();
    scan("t.py", source, &mut classes)?;
    let summary: Vec<(String, Vec<String>, Vec<String>)> = classes
        .iter()
        .map(|(name, class)| {
            (
                name.clone(),
                class.bases.clone(),
                class.members.iter().cloned().collect(),
            )
        })
        .collect();
    let expected = vec![
        (
            "SourceModel".to_owned(),
            vec!["FiniteRelation".to_owned()],
            vec!["flag".to_owned(), "run".to_owned()],
        ),
        (
            "Local".to_owned(),
            vec!["SourceModel".to_owned()],
            vec!["flag".to_owned(), "run".to_owned()],
        ),
    ];
    if summary == expected {
        Ok(())
    } else {
        Err(format!("{summary:?}"))
    }
}
