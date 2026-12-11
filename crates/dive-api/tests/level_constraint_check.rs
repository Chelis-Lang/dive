//! An invariant is checked on every successor a CONSTRAINT excludes, even a
//! state already seen, when the check can read the BFS level (#1594).
#![allow(clippy::expect_used, reason = "pinned finite oracle controls")]

use std::path::PathBuf;

use dive_api::trace::{SpecModel, TraceDoc, TraceOptions, Validation};
use dive_api::{CheckRequest, ExitConvention, check_file};
use serde_json::json;

#[test]
fn a_seen_successor_outside_a_level_constraint_is_checked() {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../conformance/corpus/level-constraint-check/specifications/LevelBound/LevelBound.tla",
    );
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
            let at = format!("compat_tlc={compat_tlc} workers={workers}: {result}");
            assert_eq!(result["verdict"], "invariant-violation", "{at}");
            assert_eq!(result["property"], "Inv", "{at}");
            assert_eq!(report.exit_code_for(ExitConvention::Tlc), 12, "{at}");
            if workers == 1 {
                assert_eq!(result["statistics"]["generated"], 3, "{at}");
                assert_eq!(result["statistics"]["distinct"], 2, "{at}");
                assert_eq!(result["statistics"]["depth"], 2, "{at}");
            }
            let trace = TraceDoc::from_json(&result["counterexample"]["trace"]).expect("trace");
            let word: Vec<_> = trace.states.iter().map(|s| s["x"].clone()).collect();
            assert_eq!(word, [json!(0), json!(1), json!(0)], "{at}");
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
