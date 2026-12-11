//! Early declaration stages against normal pinned TLC runs.
#![allow(clippy::unwrap_used, reason = "test assertions")]

use std::path::Path;
use std::sync::Arc;

use dive_model::symmetry::{Limits, Mode};
use dive_model::{BindOptions, ErrorKind, Model};

fn model(name: &str, source: &str, config: &str) -> Model {
    let analysis = dive_sema::analyze_source(
        &format!("{name}.tla"),
        source,
        &dive_sema::Options::default(),
    );
    assert!(analysis.accepted(), "{:?}", analysis.diagnostics());
    let ir = Arc::new(dive_ir::lower(&analysis).unwrap());
    let config = dive_config::parse(config).into_config().unwrap();
    dive_model::bind(ir, &config, &BindOptions::tlc()).unwrap()
}

fn fixture(name: &str) -> Model {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/symmetry-group/specs")
        .join(name);
    model(
        name,
        &std::fs::read_to_string(root.join(format!("{name}.tla"))).unwrap(),
        &std::fs::read_to_string(root.join(format!("{name}.cfg"))).unwrap(),
    )
}

#[test]
fn early_errors_match_clean_pinned_tlc_messages() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/symmetry-group/tlc-2026.10.06.014338");
    for name in [
        "SyMissing",
        "SyConstant",
        "SyNotSet",
        "SyTuple",
        "SyAssignment",
    ] {
        let model = fixture(name);
        let error = model.symmetry_declaration().unwrap_err();
        let transcript = std::fs::read_to_string(root.join(format!("{name}.stdout"))).unwrap();
        assert!(transcript.contains(&error.tool_text()), "{name}: {error}");
        assert_eq!(
            error.code(),
            Some(if name == "SyMissing" { 2229 } else { 1000 })
        );
    }
}

#[test]
fn original_definition_survives_constant_evaluation_and_keeps_identity_functions() {
    for (name, count) in [
        ("SySmall", 1),
        ("SyUnused", 3),
        ("SyNonBiject", 2),
        ("SyEmpty", 0),
        ("SyNonModel", 2),
        ("SySubstitution", 2),
    ] {
        let model = fixture(name);
        let declaration = model.symmetry_declaration().unwrap().unwrap();
        assert_eq!(declaration.name, "Sym");
        assert_eq!(declaration.functions.len(), count, "{name}");
        assert!(
            model
                .unsupported
                .iter()
                .any(|f| f.feature == "SYMMETRY Sym")
        );
        assert_eq!(
            model
                .eval(&declaration.predicate, &dive_eval::St::constant())
                .unwrap()
                .as_set()
                .unwrap()
                .elements(model.evaluator.options().ctx)
                .unwrap(),
            declaration.functions
        );
    }
}

#[test]
fn snapshot_preserves_cfg_substitution_and_assignment_distinction() {
    let source = "---- MODULE M ----\nEXTENDS TLC\nCONSTANT S\nVARIABLE x\nInit == x = TRUE\nNext == UNCHANGED x\nSym == TRUE\nOther == Permutations(S)\n====\n";
    let base = "CONSTANT S={a,b}\nINIT Init\nNEXT Next\nSYMMETRY Sym\n";
    let replaced = model("M", source, &format!("{base}CONSTANT Sym <- Other\n"));
    assert_eq!(
        replaced
            .symmetry_declaration()
            .unwrap()
            .unwrap()
            .functions
            .len(),
        2
    );
    let assigned = model("M", source, &format!("{base}CONSTANT Sym = TRUE\n"));
    let error = assigned.symmetry_declaration().unwrap_err();
    assert_eq!(error.code(), Some(1000));
    assert!(error.message.contains("symmetry function Sym"));
}

#[test]
fn oversized_permutation_declarations_stop_before_startup_allocates_their_maps() {
    let config = "CONSTANT Owners = {o1,o2,o3,o4,o5,o6,o7,o8,o9,o10,o11,o12}\n\
                  INIT Init\nNEXT Next\nSYMMETRY Sym\n";
    for (declaration, computed_definition) in [
        ("Sym == Permutations(Owners)", "Sym"),
        (
            "Wrap(Op(_), S) == Op(S)\nMaps == Wrap(Permutations, Owners)\nSym == Maps",
            "Maps",
        ),
        (
            "Maps == LET Local == Permutations(Owners) IN Local\nSym == Maps",
            "Maps",
        ),
    ] {
        let source = format!(
            "---- MODULE M ----\nEXTENDS TLC\nCONSTANT Owners\nVARIABLE x\n\
             Init == x = TRUE\nNext == UNCHANGED x\nSmall == Permutations({{1,2,3}})\n\
             {declaration}\n====\n"
        );
        let model = model("M", &source, config);
        let def = model.ir.root_def(computed_definition).unwrap();
        assert!(model.evaluator.precomputed(def).is_none());
        let small = model.ir.root_def("Small").unwrap();
        assert!(model.evaluator.precomputed(small).is_some());
        let error = model.symmetry_declaration().unwrap_err();
        assert_eq!(
            error.kind,
            ErrorKind::Unsupported {
                feature: "SYMMETRY generator work limit".to_owned(),
            }
        );
    }
}

#[test]
fn optional_symmetry_precomputation_does_not_follow_ordinary_role_demand() {
    let config = "CONSTANT S = {a,b,c,d,e,f,g,h,i,j,k,l}\nINIT Init\nNEXT Next\nSYMMETRY Sym\n";
    for used in ["FALSE", "TRUE"] {
        let source = format!(
            "---- MODULE M ----\nEXTENDS TLC, FiniteSets\nCONSTANT S\nVARIABLE x\n\
             Via(T) == Permutations(T)\nShared == Via(S)\n\
             Init == IF {used} THEN x = Cardinality(Shared) ELSE x = TRUE\n\
             Next == UNCHANGED x\nSym == Shared\n====\n"
        );
        let model = model("M", &source, config);
        let shared = model.ir.root_def("Shared").unwrap();
        assert!(model.evaluator.precomputed(shared).is_none());
        let error = model.symmetry_declaration().unwrap_err();
        assert_eq!(
            error.kind,
            ErrorKind::Unsupported {
                feature: "SYMMETRY generator work limit".to_owned(),
            }
        );
    }
}

#[test]
fn configured_symmetry_shared_with_an_invariant_keeps_its_bound() {
    let source = "---- MODULE M ----\nEXTENDS TLC\nCONSTANT S\nVARIABLE x\n\
                  Init == x = TRUE\nNext == UNCHANGED x\n\
                  Other == FALSE\nSym == Permutations(S)\n====\n";
    let analysis = dive_sema::analyze_source("M.tla", source, &dive_sema::Options::default());
    assert!(analysis.accepted(), "{:?}", analysis.diagnostics());
    let ir = Arc::new(dive_ir::lower(&analysis).unwrap());
    let base = "INIT Init\nNEXT Next\nSYMMETRY Sym\n";
    for opts in [BindOptions::dive(), BindOptions::tlc()] {
        let small = dive_config::parse(&format!("{base}CONSTANT S={{a,b,c}}\nINVARIANT Sym\n"))
            .into_config()
            .unwrap();
        let error = dive_model::bind(ir.clone(), &small, &opts)
            .err()
            .unwrap()
            .error;
        assert_eq!(error.code(), Some(2230));
        for invariant in ["INVARIANT Sym", "INVARIANT Other\nCONSTANT Other <- Sym"] {
            let large = dive_config::parse(&format!(
                "{base}CONSTANT S={{a,b,c,d,e,f,g,h,i,j,k,l}}\n{invariant}\n"
            ))
            .into_config()
            .unwrap();
            let error = dive_model::bind(ir.clone(), &large, &opts)
                .err()
                .unwrap()
                .error;
            assert_eq!(
                error.kind,
                ErrorKind::Unsupported {
                    feature: "SYMMETRY generator work limit".to_owned(),
                }
            );
        }
    }
}

#[test]
fn oversized_permutation_interval_is_refused_before_enumerating_its_domain() {
    let source = "---- MODULE M ----\nEXTENDS TLC, Naturals\nCONSTANT N\nVARIABLE x\n\
                  Init == x = TRUE\nNext == UNCHANGED x\nSym == Permutations(1..N)\n====\n";
    let config = "CONSTANT N = 50000000\nINIT Init\nNEXT Next\nSYMMETRY Sym\n";
    let model = model("M", source, config);
    let error = model.symmetry_declaration().unwrap_err();
    assert_eq!(
        error.kind,
        ErrorKind::Unsupported {
            feature: "SYMMETRY generator work limit".to_owned(),
        }
    );
}

#[test]
fn permutation_declaration_uses_the_preparation_work_limit() {
    let source = "---- MODULE M ----\nEXTENDS TLC\nCONSTANT S\nVARIABLE x\n\
                  Init == x = TRUE\nNext == UNCHANGED x\nSym == Permutations(S)\n====\n";
    let config = "CONSTANT S={a,b}\nINIT Init\nNEXT Next\nSYMMETRY Sym\n";
    let model = model("M", source, config);
    let cfg = dive_config::parse(config).into_config().unwrap();
    let accepted = model
        .prepare_symmetry(&cfg, Mode::Checked, Limits::default())
        .unwrap()
        .unwrap();
    assert_eq!(accepted.reduction.unwrap().maps().len(), 1);
    let error = model
        .prepare_symmetry(
            &cfg,
            Mode::Checked,
            Limits {
                entries: 3,
                ..Limits::default()
            },
        )
        .unwrap_err();
    assert_eq!(
        error.kind,
        ErrorKind::Unsupported {
            feature: "SYMMETRY generator work limit".to_owned(),
        }
    );
    assert_eq!(
        model
            .symmetry_declaration()
            .unwrap()
            .unwrap()
            .functions
            .len(),
        2
    );
}

#[test]
fn effectful_or_state_dependent_declarations_are_named_refusals() {
    for declaration in [
        "Sym == Print(\"sym\", {<<>>})",
        "Sym == IF x THEN {} ELSE {}",
        "Sym(p) == {}",
    ] {
        let source = format!(
            "---- MODULE M ----\nEXTENDS TLC\nVARIABLE x\nInit == x = TRUE\nNext == UNCHANGED x\n{declaration}\n====\n"
        );
        let model = model("M", &source, "INIT Init\nNEXT Next\nSYMMETRY Sym\n");
        let _ = model.take_output();
        let error = model.symmetry_declaration().unwrap_err();
        assert!(matches!(error.kind, ErrorKind::Unsupported { .. }));
        assert!(error.message.contains("SYMMETRY Sym"));
        assert_eq!(model.take_output(), Vec::<String>::new());
    }
    let no_symmetry = model(
        "M",
        "---- MODULE M ----\nVARIABLE x\nInit == x = TRUE\nNext == UNCHANGED x\n====\n",
        "INIT Init\nNEXT Next\n",
    );
    assert!(no_symmetry.symmetry_declaration().unwrap().is_none());
}

#[test]
fn measured_startup_errors_match_general_exception_wrapping() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/symmetry-group/tlc-2026.10.06.014338");
    for name in ["SyDivZero", "SyMixedElements"] {
        let model = fixture(name);
        let error = model.symmetry_declaration().unwrap_err();
        assert_eq!(error.kind, ErrorKind::Tlc(dive_model::Ec::General));
        assert_eq!(error.code(), Some(1000));
        let raw = std::fs::read_to_string(root.join(format!("{name}.stdout"))).unwrap();
        assert!(raw.contains("STARTMSG 1000:1"));
        assert!(raw.contains(&error.tool_text()), "{name}: {error}");
        assert_eq!(
            std::fs::read_to_string(root.join(format!("{name}.exit")))
                .unwrap()
                .trim(),
            "255"
        );
    }
}

#[test]
fn other_declaration_evaluation_errors_remain_named_refusals() {
    let model = model(
        "M",
        "---- MODULE M ----\nEXTENDS Integers\nVARIABLE x\nInit == x = TRUE\nNext == UNCHANGED x\nSym == 0^0\n====\n",
        "INIT Init\nNEXT Next\nSYMMETRY Sym\n",
    );
    let error = model.symmetry_declaration().unwrap_err();
    assert!(matches!(error.kind, ErrorKind::Unsupported { .. }));
    assert_eq!(error.code(), None);
    assert!(
        error
            .message
            .contains("SYMMETRY Sym declaration evaluation error (2180)")
    );
}
