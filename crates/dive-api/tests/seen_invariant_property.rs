//! TLC checks invariants only on a successor it has not recorded. An
//! action-property trace whose last state was recorded at an earlier level
//! validates even when an invariant that reads `TLCGet("level")` is false
//! there at its position's level; a trace whose last state is new at that
//! level, or whose step the constraints exclude, does not (#1621). The same
//! holds for an invariant that errors or is not a Boolean there.
#![allow(clippy::expect_used, reason = "pinned finite oracle controls")]

use std::path::PathBuf;

use dive_api::trace::{Check, Ending, SpecModel, TraceDoc, TraceOptions, Validation};
use dive_api::{CheckRequest, ExitConvention, check_file};
use serde_json::{Value, json};

fn conformance() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../conformance")
}

fn spec() -> PathBuf {
    conformance().join("corpus/seen-state-property/specifications/SeenInvProp/SeenInvProp.tla")
}

fn options(compat_tlc: bool) -> TraceOptions {
    TraceOptions {
        compat_tlc,
        ..TraceOptions::default()
    }
}

/// A trace of `x` values claiming `Prop`, in dive's form or TLC's.
fn claim(word: &[i64], lossy: bool) -> TraceDoc {
    if lossy {
        TraceDoc::from_json(&json!({
            "vars": ["x"],
            "counterexample": {
                "action": [],
                "state": word
                    .iter()
                    .enumerate()
                    .map(|(k, x)| json!([k + 1, {"x": x}]))
                    .collect::<Vec<_>>(),
            },
        }))
        .expect("lossy")
    } else {
        TraceDoc::behavior(word.iter().map(|x| json!({ "x": x })).collect()).expect("plain")
    }
    .with_ending(Ending::Property("Prop".into()))
}

fn invalid_at(validation: &Validation) -> Option<(usize, Check, String)> {
    match validation {
        Validation::Invalid(failure) => {
            Some((failure.state, failure.check, failure.detail.clone()))
        }
        _ => None,
    }
}

#[test]
fn the_pinned_trace_into_a_recorded_state_validates_and_core_agrees() {
    let file = spec();
    let golden: Value = serde_json::from_str(
        &std::fs::read_to_string(conformance().join(
            "golden/tlc-2026.10.06.014338/seen-state-property/specifications/SeenInvProp/SeenInvProp.cfg.json",
        ))
        .expect("golden"),
    )
    .expect("golden json");
    let pinned = &golden["result"];
    assert_eq!(pinned["violated_property"], "Prop", "{pinned}");
    let pinned_word: Vec<Value> = pinned["trace"]["json"]["counterexample"]["state"]
        .as_array()
        .expect("pinned trace")
        .iter()
        .map(|s| s[1]["x"].clone())
        .collect();
    assert_eq!(pinned_word, [json!(0), json!(1), json!(2), json!(1)]);
    for compat_tlc in [false, true] {
        let model = SpecModel::load(&file, &file.with_extension("cfg"), &options(compat_tlc))
            .expect("model");
        for lossy in [false, true] {
            assert_eq!(
                model.validate(&claim(&[0, 1, 2, 1], lossy)).validation,
                Validation::Valid,
                "compat_tlc={compat_tlc} lossy={lossy}"
            );
        }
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
            assert_eq!(result["verdict"], "action-property-violation", "{at}");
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
            let word: Vec<Value> = trace.states.iter().map(|s| s["x"].clone()).collect();
            assert_eq!(word, pinned_word, "{at}");
            assert_eq!(model.validate(&trace).validation, Validation::Valid, "{at}");
        }
    }
}

#[test]
fn a_longer_path_into_the_recorded_state_is_rejected() {
    let file = spec();
    for compat_tlc in [false, true] {
        let model = SpecModel::load(&file, &file.with_extension("cfg"), &options(compat_tlc))
            .expect("model");
        for lossy in [false, true] {
            // Inv is false on state 3 at its position's level 4, and the
            // search would have stopped there before the step that violates
            // Prop again; only the last state can be a recorded one.
            let validation = model
                .validate(&claim(&[0, 1, 2, 1, 2, 1], lossy))
                .validation;
            let (state, check, _) = invalid_at(&validation).expect("invalid");
            assert_eq!((state, check), (3, Check::Invariant), "{validation:?}");
        }
    }
}

const NEW_SPEC: &str = r#"---- MODULE Lv ----
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 0
Next == \/ x = 0 /\ x' = 2
        \/ x = 2 /\ x' = 1
        \/ x = 1 /\ x' = 1
Inv == x = 1 => TLCGet("level") <= 2
Prop == [][~(x = 2 /\ x' = 1)]_x
====
"#;

fn inline(src: &str, cfg: &str, compat_tlc: bool) -> SpecModel {
    SpecModel::from_source("Lv.tla", src, cfg, &options(compat_tlc)).expect("model")
}

#[test]
fn a_last_state_new_at_its_level_is_rejected() {
    // 1 is first reached at level 3, where TLC checks Inv and stops: it
    // reports Inv, never Prop.
    for compat_tlc in [false, true] {
        let model = inline(
            NEW_SPEC,
            "INIT Init\nNEXT Next\nINVARIANT Inv\nPROPERTY Prop\n",
            compat_tlc,
        );
        for lossy in [false, true] {
            let validation = model.validate(&claim(&[0, 2, 1], lossy)).validation;
            let (state, check, detail) = invalid_at(&validation).expect("invalid");
            assert_eq!((state, check), (2, Check::Invariant), "{validation:?}");
            assert!(detail.contains("does not record this state"), "{detail}");
        }
    }
}

#[test]
fn a_recorded_last_state_outside_the_action_constraint_is_rejected() {
    // The constraint excludes the step from 2 to 1, so TLC checks Inv on 1
    // at level 4 without recording it, and reports Inv.
    let src = std::fs::read_to_string(spec())
        .expect("spec")
        .replace("MODULE SeenInvProp", "MODULE Lv")
        .replace("====", "Keep == ~(x = 2 /\\ x' = 1)\n====");
    for compat_tlc in [false, true] {
        let model = inline(
            &src,
            "INIT Init\nNEXT Next\nINVARIANT Inv\nPROPERTY Prop\nACTION_CONSTRAINT Keep\n",
            compat_tlc,
        );
        for lossy in [false, true] {
            let validation = model.validate(&claim(&[0, 1, 2, 1], lossy)).validation;
            let (state, check, detail) = invalid_at(&validation).expect("invalid");
            assert_eq!((state, check), (3, Check::Invariant), "{validation:?}");
            assert!(detail.contains("constraints exclude"), "{detail}");
        }
    }
}

/// `SeenInvProp` with `Inv` replaced by `inv`.
fn with_inv(inv: &str, compat_tlc: bool) -> SpecModel {
    let src = std::fs::read_to_string(spec())
        .expect("spec")
        .replace("MODULE SeenInvProp", "MODULE Lv")
        .replace(
            "Inv == x = 1 => TLCGet(\"level\") <= 2",
            &format!("Inv == {inv}"),
        );
    inline(
        &src,
        "INIT Init\nNEXT Next\nINVARIANT Inv\nPROPERTY Prop\n",
        compat_tlc,
    )
}

#[test]
fn an_invariant_that_fails_otherwise_on_a_recorded_state_validates() {
    // At level 4 the first errors and the second is not a Boolean; at the
    // discovery level 2, where TLC checked them, both hold.
    for inv in [
        "x = 1 => 10 \\div (4 - TLCGet(\"level\")) > 0",
        "IF x = 1 /\\ TLCGet(\"level\") = 4 THEN 7 ELSE TRUE",
    ] {
        for compat_tlc in [false, true] {
            let model = with_inv(inv, compat_tlc);
            for lossy in [false, true] {
                assert_eq!(
                    model.validate(&claim(&[0, 1, 2, 1], lossy)).validation,
                    Validation::Valid,
                    "{inv} compat_tlc={compat_tlc} lossy={lossy}"
                );
            }
        }
    }
}

const OFF_PATH: &str = r#"---- MODULE Lv ----
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 0
\* 1 is recorded at level 2 from 0, off the path 0, 2, 3, 1.
Next == \/ x = 0 /\ x' \in {1, 2}
        \/ x = 2 /\ x' = 3
        \/ x = 3 /\ x' = 1
Inv == x = 1 => 10 \div (LIMIT - TLCGet("level")) > 0
Prop == [][~(x = 3 /\ x' = 1)]_x
====
"#;

#[test]
fn an_invariant_that_errors_at_discovery_too_is_rejected() {
    let cfg = "INIT Init\nNEXT Next\nINVARIANT Inv\nPROPERTY Prop\n";
    for compat_tlc in [false, true] {
        // On the path: TLC stops with the error where it first records 1.
        let model = with_inv("x = 1 => 10 \\div (2 - TLCGet(\"level\")) > 0", compat_tlc);
        for lossy in [false, true] {
            let validation = model.validate(&claim(&[0, 1, 2, 1], lossy)).validation;
            let (state, check, _) = invalid_at(&validation).expect("invalid");
            assert_eq!((state, check), (1, Check::Invariant), "{validation:?}");
        }
        // Off the path: only the discovery-level check sees the error.
        let model = inline(&OFF_PATH.replace("LIMIT", "2"), cfg, compat_tlc);
        let control = inline(&OFF_PATH.replace("LIMIT", "4"), cfg, compat_tlc);
        for lossy in [false, true] {
            let word = claim(&[0, 2, 3, 1], lossy);
            assert_eq!(
                control.validate(&word).validation,
                Validation::Valid,
                "lossy={lossy}"
            );
            let validation = model.validate(&word).validation;
            let (state, check, detail) = invalid_at(&validation).expect("invalid");
            assert_eq!((state, check), (3, Check::Invariant), "{validation:?}");
            assert!(detail.contains("at level 2"), "{detail}");
        }
    }
}
