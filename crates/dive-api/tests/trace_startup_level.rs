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
fn bfs_deadlock_requires_a_known_level_only_when_next_reads_it() {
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
            assert!(matches!(
                later.validate(&second).validation,
                Validation::Unsupported(reason) if reason.contains("proven BFS discovery level")
            ));
            assert_eq!(state_only.validate(&second).validation, Validation::Valid);
            assert!(matches!(
                later.validate(&initial).validation,
                Validation::Invalid(failure) if failure.state == 0 && failure.check == Check::Ending
            ));
        }
    }
}
