//! A conjunct `\A` over a large set in `Next` (#1654). Core ran each element
//! of the body as a continuation, one stack frame per element, and aborted
//! with a stack overflow on `1..20000`; TLC stops with a `StackOverflowError`
//! on these shapes. A body that only tests now runs in a loop, with Core's
//! counts and a validated counterexample in both profiles, and a body whose
//! continuation runs more than once refuses by name past a stack budget.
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

fn deadlock(report: &Value, name: &str, generated: u64, distinct: u64) {
    assert_eq!(report["verdict"], "deadlock", "{name}: {report:#}");
    assert_eq!(report["exit"], 11, "{name}");
    assert_eq!(report["statistics"]["generated"], generated, "{name}");
    assert_eq!(report["statistics"]["distinct"], distinct, "{name}");
    assert_eq!(report["statistics"]["depth"], distinct, "{name}");
}

/// Each holds, so `x' = 1` is the one successor and `x = 1` deadlocks; the
/// expected counts are main's at one worker where main finishes. The rows
/// from `Implies` on loop over a test-only `=>`, `LET`, `CASE`, `\/` or `\E`
/// body; main checks the last four at these sizes and refused none.
#[test]
fn a_conjunct_forall_over_a_large_set_is_checked() {
    let dir = std::env::temp_dir().join(format!("dive-wide-forall-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("private directory");
    let cases = [
        ("Member", "(\\A i \\in 1..100000 : i \\in {i, 2})", 2, 2),
        (
            "Both",
            "(\\A i \\in 1..100000 : i > 0 /\\ i < 200000)",
            2,
            2,
        ),
        (
            "Branch",
            "(\\A i \\in 1..100000 : IF i > 5 THEN i > 0 ELSE i < 9)",
            2,
            2,
        ),
        (
            "Nested",
            "(\\A i \\in 1..300 : \\A j \\in 1..300 : i + j > 0)",
            2,
            2,
        ),
        ("Functions", "(\\A f \\in [1..3 -> 1..40] : f[1] > 0)", 2, 2),
        (
            "Two",
            "(\\A i \\in 1..100000 : i > 0) /\\ (\\A i \\in 1..50000 : i < 60000)",
            2,
            2,
        ),
        (
            "Drawn",
            "(\\A i \\in 1..100000 : RandomElement({1, 2}) \\in {1, 2})",
            2,
            2,
        ),
        ("Half", "(\\A i \\in 1..100000 : i < 50000)", 1, 1),
        (
            "Implies",
            "(\\A i \\in 1..100000 : i > 0 => i < 100000000)",
            2,
            2,
        ),
        (
            "Let",
            "(\\A i \\in 1..100000 : LET j == i + 1 IN j > 0)",
            2,
            2,
        ),
        (
            "Case",
            "(\\A i \\in 1..100000 : CASE i < 5 -> i > 0 [] OTHER -> i > 4)",
            2,
            2,
        ),
        ("Or", "(\\A i \\in 1..10000 : i = 0 \\/ i > 0)", 2, 2),
        (
            "Exists",
            "(\\A i \\in 1..4100 : \\E j \\in {i} : j > 0)",
            2,
            2,
        ),
        ("OrTwice", "(\\A i \\in 1..3 : i > 0 \\/ i > 1)", 5, 2),
        // The elements run first, then last first: 1, 3 stops before 2.
        (
            "Skip",
            "(\\A i \\in 1..3 : IF i = 2 THEN 1 \\div 0 = 0 ELSE i # 3)",
            1,
            1,
        ),
    ];
    for (name, conjunct, generated, distinct) in cases {
        let spec = module(&dir, name, conjunct);
        for compat in [false, true] {
            for workers in [1, 4, 8] {
                deadlock(&run(&spec, compat, workers), name, generated, distinct);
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

/// The elements are evaluated in the order main and TLC use: the first,
/// then the others from the last, so an error, a draw or a print in the
/// body is the one main gives.
#[test]
fn a_conjunct_forall_keeps_its_evaluation_order() {
    let dir = std::env::temp_dir().join(format!("dive-wide-forall-order-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("private directory");
    let error = module(
        &dir,
        "Error",
        "(\\A i \\in 1..3 : IF i = 3 THEN 1 \\div 0 = 0 ELSE i # 2)",
    );
    let drawn = module(&dir, "Draws", "(\\A i \\in 1..6 : RandomElement(1..6) # i)");
    let printed = dir.join("Printed.tla");
    std::fs::write(
        &printed,
        "---- MODULE Printed ----\nEXTENDS Naturals, TLC\nVARIABLE x\nInit == x = 0\n\
         Next == (x = 0 /\\ (\\A i \\in 1..4 : PrintT(i)) /\\ x' = 1) \\/ (x = 1 /\\ UNCHANGED x)\n====\n",
    )
    .expect("module");
    std::fs::write(printed.with_extension("cfg"), "INIT Init\nNEXT Next\n").expect("config");
    // Main's distinct counts for seeds 0 to 9, by profile.
    let seeded = [
        (false, [1, 2, 1, 1, 2, 1, 2, 2, 1, 1]),
        (true, [1, 2, 2, 1, 1, 1, 2, 1, 2, 1]),
    ];
    for (compat, distinct) in seeded {
        for workers in [1, 4, 8] {
            let report = run(&error, compat, workers);
            assert_eq!(report["verdict"], "evaluation-error", "{report:#}");
            assert!(
                report["message"].to_string().contains("\\\\div is 0"),
                "{report:#}"
            );
            let report = run(&printed, compat, workers);
            assert_eq!(report["verdict"], "success", "{report:#}");
            assert_eq!(report["output"], serde_json::json!(["1", "4", "3", "2"]));
        }
        for (seed, &expected) in distinct.iter().enumerate() {
            let report = check_file(&CheckRequest {
                config: Some(drawn.with_extension("cfg")),
                file: drawn.clone(),
                workers: Some(1),
                seed: Some(i64::try_from(seed).expect("seed")),
                fp: Some(0),
                compat_tlc: compat,
                ..CheckRequest::default()
            })
            .expect("check runs")
            .to_json();
            assert_eq!(report["statistics"]["distinct"], expected, "seed {seed}");
        }
    }
    std::fs::remove_dir_all(dir).expect("cleanup");
}

/// A `\/` in the body runs the rest of `Next` once per true disjunct, so
/// each element nests a rule. Past the generator's stack budget Core refuses
/// by name instead of exhausting the stack.
#[test]
fn a_branching_forall_body_refuses_by_name_past_the_stack_budget() {
    let dir = std::env::temp_dir().join(format!("dive-wide-forall-or-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("private directory");
    let large = module(&dir, "OrLarge", "(\\A i \\in 1..2000000 : i = 0 \\/ i > 0)");
    for compat in [false, true] {
        let report = run(&large, compat, 1);
        assert_eq!(report["verdict"], "unsupported", "{report:#}");
        assert!(
            report
                .to_string()
                .contains("successor-generation stack budget"),
            "{report:#}"
        );
    }
    std::fs::remove_dir_all(dir).expect("cleanup");
}

/// A long `\/` chain under simulation and a temporal check, which ran on
/// 256 MiB threads with no generation budget before #1654: at 300,000
/// elements they give main's results, a validated `Live` violation from
/// both, on the 1 GiB worker stack. Slow in an unoptimized
/// build; run with `cargo nextest run --release --run-ignored only`.
#[test]
#[ignore = "slow: a 300,000-element nested generation"]
fn a_long_branching_forall_runs_under_simulation_and_temporal_checking() {
    let dir = std::env::temp_dir().join(format!("dive-wide-forall-live-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("private directory");
    let spec = dir.join("Live.tla");
    std::fs::write(
        &spec,
        "---- MODULE Live ----\nEXTENDS Naturals, TLC\nVARIABLE x\nInit == x = 0\n\
         Next == x = 0 /\\ (\\A i \\in 1..300000 : (x = i \\/ x >= 0)) /\\ x' = 1\n\
         Live == <>(x = 1)\n====\n",
    )
    .expect("module");
    std::fs::write(
        spec.with_extension("cfg"),
        "INIT Init\nNEXT Next\nPROPERTY Live\nCHECK_DEADLOCK FALSE\n",
    )
    .expect("config");
    for compat in [false, true] {
        let mut request = dive_api::SimulateRequest::default();
        request.file.clone_from(&spec);
        request.compat_tlc = compat;
        request.seed = Some(0);
        request.traces = 3;
        request.depth = Some(5);
        let simulated = dive_api::simulate_file(&request).expect("simulation runs");
        let simulated = simulated.to_json();
        assert_eq!(simulated["result"], "violation", "{simulated}");
        assert_eq!(simulated["observed_violation"]["name"], "Live");
        assert_eq!(simulated["violation_validated"], true);
        for workers in [1, 4] {
            let report = run(&spec, compat, workers);
            assert_eq!(report["property"], "Live", "{report:#}");
            assert_eq!(report["verdict"], "liveness-violation", "{report:#}");
        }
    }
    std::fs::remove_dir_all(dir).expect("cleanup");
}
