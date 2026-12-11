//! An invariant is checked on every successor a CONSTRAINT or
//! `ACTION_CONSTRAINT` excludes, even a state already seen, when the check can
//! read the BFS level (#1594).
#![allow(clippy::expect_used, reason = "pinned finite oracle controls")]

use std::path::PathBuf;

use dive_api::trace::{SpecModel, TraceDoc, TraceOptions, Validation};
use dive_api::{CheckRequest, ExitConvention, check_file};
use serde_json::Value;

#[test]
fn an_invariant_prints_again_on_a_seen_successor_outside_the_model() {
    // Pinned TLC prints <<"inv", 3>> twice: on 3 from 1 and on the excluded 3
    // from 2. Parallel workers must not drop the second as a same-wave
    // duplicate; repeat to give the race room.
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/level-constraint-check/PrDup.tla");
    for compat_tlc in [false, true] {
        for workers in [1, 4, 8] {
            for _ in 0..5 {
                let result = check_file(&CheckRequest {
                    file: file.clone(),
                    config: Some(file.with_extension("cfg")),
                    compat_tlc,
                    workers: Some(workers),
                    seed: Some(0),
                    fp: Some(0),
                    ..CheckRequest::default()
                })
                .expect("check")
                .to_json();
                let at = format!("compat_tlc={compat_tlc} workers={workers}: {result}");
                assert_eq!(result["verdict"], "success", "{at}");
                let threes = result["output"]
                    .as_array()
                    .expect("output")
                    .iter()
                    .filter(|line| line.as_str().is_some_and(|l| l.contains("\"inv\", 3")))
                    .count();
                assert_eq!(threes, 2, "{at}");
            }
        }
    }
}

#[test]
fn a_seen_successor_outside_a_level_constraint_is_checked() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../conformance");
    for name in ["LevelBound", "ActCon"] {
        let file = root.join(format!(
            "corpus/level-constraint-check/specifications/{name}/{name}.tla"
        ));
        let golden: Value = serde_json::from_str(
            &std::fs::read_to_string(root.join(format!(
                "golden/tlc-2026.10.06.014338/level-constraint-check/specifications/{name}/{name}.cfg.json"
            )))
            .expect("golden"),
        )
        .expect("golden json");
        let pinned = &golden["result"];
        assert_eq!(pinned["verdict"], "safety-violation");
        let pinned_word: Vec<_> = pinned["trace"]["json"]["counterexample"]["state"]
            .as_array()
            .expect("pinned trace")
            .iter()
            .map(|s| s[1]["x"].clone())
            .collect();
        for compat_tlc in [false, true] {
            for workers in [1, 4] {
                let report = check_file(&CheckRequest {
                    file: file.clone(),
                    config: Some(file.with_extension("cfg")),
                    compat_tlc,
                    workers: Some(workers),
                    seed: Some(0),
                    fp: Some(0),
                    ..CheckRequest::default()
                })
                .expect("check");
                let result = report.to_json();
                let at = format!("{name} compat_tlc={compat_tlc} workers={workers}: {result}");
                assert_eq!(result["verdict"], "invariant-violation", "{at}");
                assert_eq!(result["property"], pinned["violated_property"], "{at}");
                assert_eq!(
                    i64::from(report.exit_code_for(ExitConvention::Tlc)),
                    pinned["exit_code"].as_i64().expect("exit"),
                    "{at}"
                );
                if workers == 1 {
                    let counts = &pinned["counts"];
                    let stats = &result["statistics"];
                    assert_eq!(stats["generated"], counts["states_generated"], "{at}");
                    assert_eq!(stats["distinct"], counts["distinct_states"], "{at}");
                    assert_eq!(stats["depth"], counts["depth"], "{at}");
                }
                let trace = TraceDoc::from_json(&result["counterexample"]["trace"]).expect("trace");
                let word: Vec<_> = trace.states.iter().map(|s| s["x"].clone()).collect();
                assert_eq!(word, pinned_word, "{at}");
                let model = SpecModel::load(
                    &file,
                    &file.with_extension("cfg"),
                    &TraceOptions {
                        compat_tlc,
                        ..TraceOptions::default()
                    },
                )
                .expect("model");
                // The trace validator proves the level only once #1577 lands;
                // until then it may decline, but must never reject the trace.
                assert!(
                    !matches!(model.validate(&trace).validation, Validation::Invalid(_)),
                    "{at}"
                );
            }
        }
    }
}
