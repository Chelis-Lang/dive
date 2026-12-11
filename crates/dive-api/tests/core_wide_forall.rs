//! A conjunct `\A` over a large set in `Next` (#1654). Core ran each element
//! of the body as a continuation, one stack frame per element, and aborted
//! with a stack overflow on `1..20000`; TLC stops with a `StackOverflowError`
//! on these shapes. A body that only tests now runs in a loop, with Core's
//! counts and a validated counterexample in both profiles, and a body whose
//! continuation runs more than once refuses by name at depth.
#![allow(clippy::expect_used, clippy::panic, reason = "test fixtures")]

use std::path::{Path, PathBuf};

use dive_api::{CheckRequest, check_file};
use serde_json::Value;

fn module(dir: &Path, name: &str, conjunct: &str) -> PathBuf {
    let spec = dir.join(format!("{name}.tla"));
    std::fs::write(
        &spec,
        format!(
            "---- MODULE {name} ----\nEXTENDS Naturals, TLC\nVARIABLE x\nInit == x = 0\n\
             Next == x = 0 /\\ {conjunct} /\\ x' = 1\n====\n"
        ),
    )
    .expect("module");
    std::fs::write(spec.with_extension("cfg"), "INIT Init\nNEXT Next\n").expect("config");
    spec
}

fn run(spec: &Path, compat_tlc: bool, workers: usize) -> Value {
    let report = check_file(&CheckRequest {
        config: Some(spec.with_extension("cfg")),
        file: spec.to_path_buf(),
        workers: Some(workers),
        seed: Some(0),
        fp: Some(0),
        compat_tlc,
        ..CheckRequest::default()
    })
    .expect("check runs");
    let mut j = report.to_json();
    j["exit"] = Value::from(report.exit_code());
    j
}

fn validation(spec: &Path, compat_tlc: bool, trace: &Value) -> dive_api::trace::Validation {
    let model = dive_api::trace::SpecModel::load(
        spec,
        &spec.with_extension("cfg"),
        &dive_api::trace::TraceOptions {
            compat_tlc,
            run: Some((0, 0)),
            ..Default::default()
        },
    )
    .expect("trace model");
    let trace = dive_api::trace::TraceDoc::from_json(trace).expect("trace document");
    model.validate(&trace).validation
}

#[test]
fn a_conjunct_forall_over_a_large_set_is_checked() {
    let dir = std::env::temp_dir().join(format!("dive-wide-forall-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("private directory");
    // Each holds, so `x' = 1` is the one successor and `x = 1` deadlocks,
    // except `Half`, which fails and leaves `x = 0` without a successor.
    let cases = [
        ("Member", "(\\A i \\in 1..100000 : i \\in {i, 2})", 2),
        ("Both", "(\\A i \\in 1..100000 : i > 0 /\\ i < 200000)", 2),
        (
            "Branch",
            "(\\A i \\in 1..100000 : IF i > 5 THEN i > 0 ELSE i < 9)",
            2,
        ),
        (
            "Nested",
            "(\\A i \\in 1..300 : \\A j \\in 1..300 : i + j > 0)",
            2,
        ),
        ("Functions", "(\\A f \\in [1..3 -> 1..40] : f[1] > 0)", 2),
        (
            "Two",
            "(\\A i \\in 1..100000 : i > 0) /\\ (\\A i \\in 1..50000 : i < 60000)",
            2,
        ),
        (
            "Drawn",
            "(\\A i \\in 1..100000 : RandomElement({1, 2}) \\in {1, 2})",
            2,
        ),
        ("Half", "(\\A i \\in 1..100000 : i < 50000)", 1),
    ];
    for (name, conjunct, states) in cases {
        let spec = module(&dir, name, conjunct);
        for compat in [false, true] {
            for workers in [1, 4] {
                let report = run(&spec, compat, workers);
                assert_eq!(report["verdict"], "deadlock", "{name}: {report:#}");
                assert_eq!(report["exit"], 11, "{name}");
                assert_eq!(report["statistics"]["generated"], states, "{name}");
                assert_eq!(report["statistics"]["distinct"], states, "{name}");
                assert_eq!(report["statistics"]["depth"], states, "{name}");
            }
            if name != "Drawn" {
                let report = run(&spec, compat, 1);
                assert_eq!(
                    validation(&spec, compat, &report["counterexample"]["trace"]),
                    dive_api::trace::Validation::Valid,
                    "{name}"
                );
            }
        }
    }
    std::fs::remove_dir_all(dir).expect("cleanup");
}

/// A disjunction in the body runs the rest of `Next` once per true
/// disjunct, so each element nests. A small set is checked; a large one
/// refuses by name instead of exhausting the stack.
#[test]
fn a_branching_forall_body_refuses_by_name_at_depth() {
    let dir = std::env::temp_dir().join(format!("dive-wide-forall-or-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("private directory");
    let small = module(&dir, "OrSmall", "(\\A i \\in 1..1000 : i = 0 \\/ i > 0)");
    let large = module(&dir, "OrLarge", "(\\A i \\in 1..100000 : i = 0 \\/ i > 0)");
    for compat in [false, true] {
        let report = run(&small, compat, 1);
        assert_eq!(report["verdict"], "deadlock", "{report:#}");
        assert_eq!(report["statistics"]["distinct"], 2);
        let report = run(&large, compat, 1);
        assert_eq!(report["verdict"], "unsupported", "{report:#}");
        assert!(
            report
                .to_string()
                .contains("successor-generation depth limit"),
            "{report:#}"
        );
    }
    std::fs::remove_dir_all(dir).expect("cleanup");
}
