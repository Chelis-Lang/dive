//! Public API replay distinguishes Init level 0 from generated-state level 1.
#![allow(clippy::expect_used, reason = "fixture construction and assertions")]
use dive_api::trace::{Check, Ending, SpecModel, TraceDoc, TraceOptions, Validation};
use serde_json::json;

const SPEC: &str = include_str!("../../dive-trace/tests/fixtures/startup-level/Audit.tla");
const CFG: &str = include_str!("../../dive-trace/tests/fixtures/startup-level/Audit.cfg");
const DEADLOCK_SPEC: &str = r#"---- MODULE Lvl ----
EXTENDS Naturals, TLC
CONSTANT Limit
VARIABLE x
Init == x = 1
Next == x < 3 /\ TLCGet("level") < Limit /\ x' = x + 1
====
"#;

fn doc(word: &[i64], lossy: bool, ending: Ending) -> TraceDoc {
    if lossy {
        TraceDoc::from_json(&json!({"vars":["x"],"counterexample":{"action":[],"state":word.iter().enumerate().map(|(k,x)| json!([k+1,{"x":x}])).collect::<Vec<_>>()}})).expect("lossy")
    } else {
        TraceDoc::behavior(word.iter().map(|x|json!({"x":x})).collect()).expect("plain")
    }.with_ending(ending)
}

#[test]
fn primary_init_word_and_forged_negatives_through_public_api() {
    let primary: serde_json::Value = serde_json::from_str(include_str!(
        "../../dive-trace/tests/fixtures/startup-level/primary.json"
    ))
    .expect("primary");
    let word: Vec<i64> = primary["states"]
        .as_array()
        .expect("states")
        .iter()
        .map(|v| v["x"].as_i64().expect("x"))
        .collect();
    for compat_tlc in [false, true] {
        let opts = TraceOptions {
            compat_tlc,
            ..TraceOptions::default()
        };
        let m = SpecModel::from_source("Audit.tla", SPEC, CFG, &opts).expect("model");
        for lossy in [false, true] {
            assert_eq!(
                m.validate(&doc(&word, lossy, Ending::Invariant("Inv".into())))
                    .validation,
                Validation::Valid
            );
            for (word, check) in [
                (&[1, 2, 3][..], Check::Init),
                (&[0, 2][..], Check::Next),
                (&[0, 1][..], Check::Ending),
            ] {
                assert!(
                    matches!(m.validate(&doc(word,lossy,Ending::Invariant("Inv".into()))).validation,Validation::Invalid(f) if f.check==check)
                );
            }
        }
    }
}

#[test]
fn primary_initial_invariant_and_implied_property_failures_are_level_one() {
    for compat_tlc in [false, true] {
        let opts = TraceOptions {
            compat_tlc,
            ..TraceOptions::default()
        };
        let invariant = SPEC.replace("Inv == TLCGet(\"level\")<3", "Inv == TLCGet(\"level\")#1");
        let implied = SPEC.replace("====", "InitialLevel == TLCGet(\"level\")#1 \\/ x#0\n====");
        for (src, cfg, ending) in [
            (&invariant, CFG.to_owned(), Ending::Invariant("Inv".into())),
            (
                &implied,
                CFG.to_owned() + "PROPERTY InitialLevel\n",
                Ending::Property("InitialLevel".into()),
            ),
        ] {
            let m = SpecModel::from_source("Audit.tla", src, &cfg, &opts).expect("model");
            for lossy in [false, true] {
                assert_eq!(
                    m.validate(&doc(&[0], lossy, ending.clone())).validation,
                    Validation::Valid
                );
                assert!(matches!(
                    m.validate(&doc(&[0, 1], lossy, ending.clone())).validation,
                    Validation::Invalid(_)
                ));
            }
        }
    }
}

#[test]
fn bfs_deadlock_proves_the_level_only_when_next_reads_it() {
    for compat_tlc in [false, true] {
        let opts = TraceOptions {
            compat_tlc,
            ..TraceOptions::default()
        };
        let first = SpecModel::from_source(
            "Lvl.tla",
            DEADLOCK_SPEC,
            "INIT Init\nNEXT Next\nCONSTANT Limit = 1\n",
            &opts,
        )
        .expect("model with an initial deadlock");
        let later = SpecModel::from_source(
            "Lvl.tla",
            DEADLOCK_SPEC,
            "INIT Init\nNEXT Next\nCONSTANT Limit = 2\n",
            &opts,
        )
        .expect("model with a later deadlock");
        let state_only = SpecModel::from_source(
            "Lvl.tla",
            &DEADLOCK_SPEC.replace("TLCGet(\"level\") < Limit", "x < Limit"),
            "INIT Init\nNEXT Next\nCONSTANT Limit = 2\n",
            &opts,
        )
        .expect("model with a state-dependent deadlock");
        let drawn = SpecModel::from_source(
            "Lvl.tla",
            &DEADLOCK_SPEC.replace("x' = x + 1", "x' = RandomElement({x + 1})"),
            "INIT Init\nNEXT Next\nCONSTANT Limit = 2\n",
            &opts,
        )
        .expect("model that draws on the step into a deadlock");
        let word = TraceDoc::from_json(&json!({
            "format": "dive-trace", "version": 1, "variables": ["x"],
            "states": [{"values": {"x": 1}}, {"values": {"x": 2}, "draws": [2]}],
            "ending": {"kind": "deadlock"}
        }))
        .expect("word that records the draw");
        assert!(matches!(
            drawn.validate(&word).validation,
            Validation::Unsupported(reason) if reason.contains("proven BFS discovery level")
        ));
        for lossy in [false, true] {
            let initial = doc(&[1], lossy, Ending::Deadlock);
            assert_eq!(first.validate(&initial).validation, Validation::Valid);
            let second = doc(&[1, 2], lossy, Ending::Deadlock);
            assert_eq!(later.validate(&second).validation, Validation::Valid);
            assert_eq!(state_only.validate(&second).validation, Validation::Valid);
            assert!(matches!(
                later.validate(&initial).validation,
                Validation::Invalid(failure) if failure.state == 0 && failure.check == Check::Ending
            ));
        }
    }
}

fn corpus_spec(name: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/corpus/bfs-level-deadlock/specifications")
        .join(name)
        .join(format!("{name}.tla"))
}

#[test]
fn a_longer_path_cannot_claim_a_later_level_deadlock() {
    let tla = corpus_spec("ShortcutDeadlock");
    for compat_tlc in [false, true] {
        let opts = TraceOptions {
            compat_tlc,
            ..TraceOptions::default()
        };
        let m = SpecModel::load(&tla, &tla.with_extension("cfg"), &opts).expect("model");
        for lossy in [false, true] {
            assert_eq!(
                m.validate(&doc(&[1, 3, 4], lossy, Ending::Deadlock))
                    .validation,
                Validation::Valid
            );
            // Every step holds at its position's level and Next is disabled
            // at level 3, but the search discovers 3 at level 2.
            assert!(matches!(
                m.validate(&doc(&[1, 2, 3], lossy, Ending::Deadlock)).validation,
                Validation::Invalid(failure)
                    if failure.state == 2
                        && failure.check == Check::Ending
                        && failure.detail.contains("at level 2")
            ));
        }
    }
}

#[test]
fn checked_level_deadlocks_validate_in_both_profiles() {
    use dive_api::{CheckRequest, check_file};
    for (name, word) in [
        ("LevelDeadlock", [1, 2].as_slice()),
        ("ShortcutDeadlock", &[1, 3, 4]),
    ] {
        let tla = corpus_spec(name);
        for compat_tlc in [false, true] {
            let opts = TraceOptions {
                compat_tlc,
                ..TraceOptions::default()
            };
            let m = SpecModel::load(&tla, &tla.with_extension("cfg"), &opts).expect("model");
            for workers in [1, 4] {
                let report = check_file(&CheckRequest {
                    file: tla.clone(),
                    config: Some(tla.with_extension("cfg")),
                    compat_tlc,
                    seed: Some(0),
                    fp: Some(0),
                    workers: Some(workers),
                    ..CheckRequest::default()
                })
                .expect("check")
                .to_json();
                assert_eq!(report["verdict"], "deadlock", "{name}: {report}");
                let cx = TraceDoc::from_json(&report["counterexample"]["trace"]).expect("trace");
                let states: Vec<i64> = cx.to_json()["states"]
                    .as_array()
                    .expect("states")
                    .iter()
                    .map(|s| s["values"]["x"].as_i64().expect("x"))
                    .collect();
                assert_eq!(states, word, "{name}");
                assert_eq!(
                    m.try_validate(&cx).expect("validation").validation,
                    Validation::Valid,
                    "{name}"
                );
            }
        }
    }
}

#[test]
fn a_level_dependent_invariant_violation_needs_the_search_level() {
    const STUTTER: &str = r#"---- MODULE Stutter ----
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 0
Next == x' = x \/ (TLCGet("level") >= 2 /\ x' = 100) \/ (x < 2 /\ x' = x + 1)
Inv == x # 100
====
"#;
    for compat_tlc in [false, true] {
        let opts = TraceOptions {
            compat_tlc,
            ..TraceOptions::default()
        };
        let cfg = "INIT Init\nNEXT Next\nINVARIANT Inv\n";
        let m = SpecModel::from_source("Stutter.tla", STUTTER, cfg, &opts).expect("model");
        for lossy in [false, true] {
            let inv = || Ending::Invariant("Inv".into());
            assert_eq!(
                m.validate(&doc(&[0, 1, 100], lossy, inv())).validation,
                Validation::Valid
            );
            // TLC never expands 0 at level 2: it is seen at level 1.
            assert!(matches!(
                m.validate(&doc(&[0, 0, 100], lossy, inv())).validation,
                Validation::Invalid(failure)
                    if failure.state == 1 && failure.detail.contains("at level 1")
            ));
        }
    }
}
