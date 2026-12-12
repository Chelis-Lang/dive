//! Fresh serialized proof of primitive Next errors before temporal row completion.
use dive_api::trace::{SpecModel, TraceDoc, TraceOptions, Validation};
use dive_api::{CheckRequest, check_file};
use serde_json::json;
use std::path::PathBuf;
type TestResult = Result<(), Box<dyn std::error::Error>>;
fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/core-liveness/GenError/GenError.tla")
}

#[test]
fn a_later_next_error_behind_an_unproved_tableau_predicate_is_refused() -> TestResult {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../conformance/corpus/next-error-temporal/specifications/LaterTableauNextError/LaterTableauNextError.tla",
    );
    for compat_tlc in [false, true] {
        for workers in [1, 4] {
            let report = check_file(&CheckRequest {
                file: file.clone(),
                config: Some(file.with_extension("cfg")),
                compat_tlc,
                seed: Some(0),
                fp: Some(0),
                workers: Some(workers),
                ..CheckRequest::default()
            })?;
            assert_eq!(report.exit_code(), 3);
            let json = report.to_json();
            assert_eq!(json["verdict"], "unsupported", "{json}");
            assert!(
                json["message"].as_str().is_some_and(|message| {
                    message.contains("a later Next error") && message.contains("not proved total")
                }),
                "{json}"
            );
            assert_eq!(json["statistics"]["distinct"], 2);
            assert_eq!(json["statistics"]["generated"], 2);
            assert_eq!(json["statistics"]["depth"], 2);
            assert_eq!(json["statistics"]["reported_by_tlc"], false);
            assert!(json["tlc"].is_null(), "{json}");
            assert!(json["counterexample"].is_null(), "{json}");
        }
    }
    Ok(())
}

#[test]
fn primitive_temporal_next_words_require_fresh_execution_of_both_sources() -> TestResult {
    let file = fixture();
    for case in ["General", "Nested", "Record", "Tuple"] {
        let config = file.with_file_name(format!("{case}.cfg"));
        for compat_tlc in [false, true] {
            let model = SpecModel::load(
                &file,
                &config,
                &TraceOptions {
                    compat_tlc,
                    run: Some((0, 0)),
                    ..TraceOptions::default()
                },
            )?;
            {
                let report = check_file(&CheckRequest {
                    file: file.clone(),
                    config: Some(config.clone()),
                    compat_tlc,
                    seed: Some(0),
                    fp: Some(0),
                    workers: Some(1),
                    ..CheckRequest::default()
                })?
                .to_json();
                assert_eq!(report["tlc"]["code"], 2179);
                assert_eq!(report["tlc"]["exit_status"], 255);
                assert_eq!(report["statistics"]["distinct"], 2);
                assert_eq!(report["statistics"]["generated"], 2);
                let wire = &report["counterexample"]["trace"];
                assert_eq!(wire["version"], 1);
                let doc = TraceDoc::from_json(wire)?;
                let proof = model.try_validate(&doc)?;
                assert_eq!(
                    proof.validation,
                    Validation::Valid,
                    "{case}/{compat_tlc}: {proof:?}"
                );
                for (pointer, value) in [
                    ("/states/0/values/n", json!(3)),
                    ("/states/1/values/n", json!(3)),
                    ("/ending/ec", json!("GENERAL")),
                    ("/ending/endpoint/reported", json!(1000)),
                    ("/ending/endpoint/deciding", json!(2103)),
                    ("/ending/endpoint/source/module", json!("Wrong")),
                ] {
                    let mut bad = wire.clone();
                    *bad.pointer_mut(pointer).ok_or("word field")? = value;
                    assert_ne!(
                        model.try_validate(&TraceDoc::from_json(&bad)?)?.validation,
                        Validation::Valid,
                        "{bad}"
                    );
                }
                if case == "Record" && compat_tlc {
                    controlled_reads(&model, &config, &doc)?;
                }
                let mut bad = wire.clone();
                bad["properties"] = json!(["P"]);
                assert_ne!(
                    model.try_validate(&TraceDoc::from_json(&bad)?)?.validation,
                    Validation::Valid
                );
            }
        }
    }
    Ok(())
}
#[test]
fn temporal_row_shape_and_exception_lifetime_are_not_assumed() -> TestResult {
    let file = fixture();
    let config = file.with_file_name("Record.cfg");
    let original = std::fs::read_to_string(&file)?;
    let config_text = std::fs::read_to_string(&config)?;
    for compat_tlc in [false, true] {
        let report = check_file(&CheckRequest {
            file: file.clone(),
            config: Some(config.clone()),
            compat_tlc,
            seed: Some(0),
            fp: Some(0),
            workers: Some(1),
            ..CheckRequest::default()
        })?
        .to_json();
        let doc = TraceDoc::from_json(&report["counterexample"]["trace"])?;
        for source in [
            original.replace("P == []<>(n = 0)", "P == []<>(n = 5)"),
            original.replace("P == []<>(n = 0)", "P == []<>(1 \\div n = 0)"),
            original.replace("Init == n = 0", "Init == n \\in 0..1"),
            original.replace("n' = n + 1", "(n' = n + 1 \\/ n' = n + 2)"),
            original.replace("ELSE 1 \\div 0", "ELSE CHOOSE v \\in {} : TRUE"),
        ] {
            assert_ne!(source, original);
            let model = SpecModel::from_source(
                "GenError.tla",
                &source,
                &config_text,
                &TraceOptions {
                    compat_tlc,
                    run: Some((0, 0)),
                    ..TraceOptions::default()
                },
            )?;
            let validation = model.try_validate(&doc)?.validation;
            assert!(
                matches!(validation, Validation::Unsupported(_)),
                "{validation:?}\n{source}"
            );
        }
    }
    Ok(())
}

#[derive(Debug)]
struct StopAfter {
    polls: std::sync::atomic::AtomicUsize,
    limit: usize,
}
impl dive_eval::HostControl for StopAfter {
    fn check(&self) -> Result<(), dive_eval::Interrupted> {
        if self.polls.fetch_add(1, std::sync::atomic::Ordering::SeqCst) >= self.limit {
            Err(dive_eval::Interrupted::new(737))
        } else {
            Ok(())
        }
    }
}
fn controlled_reads(model: &SpecModel, config: &std::path::Path, doc: &TraceDoc) -> TestResult {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    let config = dive_config::parse(&std::fs::read_to_string(config)?)
        .into_config()
        .ok_or("config")?;
    let session = dive_trace::Session::new(
        dive_model::Recipe::new(
            model.model().ir.clone(),
            config,
            dive_eval::Options::tlc(),
            false,
        ),
        None,
    );
    let complete = Arc::new(StopAfter {
        polls: AtomicUsize::new(0),
        limit: usize::MAX,
    });
    assert_eq!(
        session.read_controlled(doc, complete.clone())?.0.validation,
        Validation::Valid
    );
    let polls = complete.polls.load(Ordering::SeqCst);
    assert!(polls > 2);
    for limit in [0, polls / 2, polls - 1] {
        assert!(matches!(
            session.read_controlled(
                doc,
                Arc::new(StopAfter {
                    polls: AtomicUsize::new(0),
                    limit,
                })
            ),
            Err(dive_trace::ValidationRunError::Interrupted { .. })
        ));
    }
    Ok(())
}

/// #1700: an incomplete successor of the initial state is reported (2109)
/// only where TLC's temporal work on the initial states cannot fail
/// first; where `Live` divides by zero on `x = 0`, TLC reports that error
/// first, and both profiles refuse by name. An incomplete successor of a
/// later state is refused in both profiles until `dive-trace` confirms it.
#[test]
fn an_incomplete_successor_behind_an_initial_tableau_error_is_refused() -> TestResult {
    let corpus = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/corpus/next-error-temporal/specifications");
    for compat_tlc in [false, true] {
        for workers in [1, 4] {
            for (name, refused) in [
                ("PartialErringLive", true),
                ("PartialFirstLive", false),
                ("PartialLaterLive", true),
            ] {
                let file = corpus.join(name).join(format!("{name}.tla"));
                let report = check_file(&CheckRequest {
                    file: file.clone(),
                    config: Some(file.with_extension("cfg")),
                    compat_tlc,
                    seed: Some(0),
                    fp: Some(0),
                    workers: Some(workers),
                    ..CheckRequest::default()
                })?;
                let json = report.to_json();
                if refused {
                    assert_eq!(report.exit_code(), 3, "{name}: {json}");
                    assert_eq!(json["verdict"], "unsupported", "{json}");
                    assert!(json["counterexample"].is_null(), "{json}");
                    assert!(
                        json["notes"]
                            .to_string()
                            .contains("Observed incomplete successor"),
                        "{json}"
                    );
                } else {
                    assert_eq!(json["verdict"], "incomplete-state", "{json}");
                    assert_eq!(json["tlc"]["code"], 2109, "{json}");
                }
            }
        }
    }
    Ok(())
}

/// A spec over `x` and `y` for #1700: name, Init, Next, Spec, Live, the
/// CONSTRAINT (empty for none) and Core's verdict in both profiles.
type Case = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);

const INIT: &str = "Init == x = 0 /\\ y = 0";
const TWO: &str = "Init == x \\in {0, 1} /\\ y = 0";
const NEXT: &str = "Next == x' = x + 1";
const SPEC: &str = "Spec == Init /\\ [][Next]_v";
const FAIR: &str = "Spec == Init /\\ [][Next]_v /\\ WF_v(x' = 1 \\div x)";

/// Where pinned TLC reports a temporal error on the initial states before
/// an incomplete successor (exit 255), Core refuses by name; where TLC
/// reports the incomplete successor (2109, exit 75) or the temporal error
/// itself, Core reports the same.
const CASES: &[Case] = &[
    (
        "ErrSecond",
        TWO,
        NEXT,
        SPEC,
        "<>(1 \\div (1 - x) = 1)",
        "",
        "unsupported",
    ),
    (
        "ErrSecondSet",
        "Init == x \\in {{}, {1}} /\\ y = 0",
        "Next == x' = x",
        SPEC,
        "<>(1 \\div (1 - Cardinality(x)) = 1)",
        "",
        "unsupported",
    ),
    (
        "NonBooleanSecond",
        TWO,
        NEXT,
        SPEC,
        "<>(IF x = 0 THEN FALSE ELSE 7)",
        "",
        "unsupported",
    ),
    (
        "EnabledErr",
        INIT,
        NEXT,
        SPEC,
        "<>(ENABLED (x' = 1 \\div x))",
        "",
        "unsupported",
    ),
    (
        "LeadsErr",
        INIT,
        NEXT,
        SPEC,
        "(1 \\div x = 1) ~> (x = 5)",
        "",
        "unsupported",
    ),
    (
        "BoxOrErr",
        INIT,
        NEXT,
        SPEC,
        "[]<>(x = 5) \\/ [](1 \\div x = 1)",
        "",
        "unsupported",
    ),
    (
        "StringSecond",
        "Init == x \\in {\"b\", \"a\"} /\\ y = 0",
        "Next == IF x = \"b\" THEN x' = x ELSE x' = x /\\ y' = y",
        SPEC,
        "<>(x = \"c\")",
        "",
        "unsupported",
    ),
    (
        "TwoInit",
        TWO,
        NEXT,
        SPEC,
        "<>(x = 5)",
        "",
        "incomplete-state",
    ),
    (
        "FairEnabledErr",
        INIT,
        NEXT,
        FAIR,
        "<>(x = 5)",
        "",
        "incomplete-state",
    ),
    (
        "DiamondBoxErr",
        INIT,
        NEXT,
        SPEC,
        "<>[](1 \\div x = 1)",
        "",
        "incomplete-state",
    ),
    (
        "BoxDiamondErr",
        INIT,
        NEXT,
        SPEC,
        "[]<>(1 \\div x = 1) /\\ <>(x = 5)",
        "",
        "incomplete-state",
    ),
    (
        "ConstrainedOut",
        TWO,
        NEXT,
        SPEC,
        "<>(1 \\div (1 - x) = 1)",
        "x = 0",
        "incomplete-state",
    ),
    (
        "StringFirst",
        "Init == x \\in {\"b\", \"a\"} /\\ y = 0",
        "Next == IF x = \"a\" THEN x' = x ELSE x' = x /\\ y' = y",
        SPEC,
        "<>(x = \"c\")",
        "",
        "incomplete-state",
    ),
    // Live divides by zero on the initial state, and TLC reports that
    // error (2179, exit 75) before any successor; Core does too.
    (
        "BoxFairErr",
        INIT,
        NEXT,
        "Spec == Init /\\ [][Next]_v /\\ WF_v(Next)",
        "[](1 \\div x = 1)",
        "",
        "evaluation-error",
    ),
];

fn check_case(dir: &std::path::Path, case: &Case) -> TestResult {
    let &(name, init, next, spec, live, constraint, verdict) = case;
    let file = dir.join(format!("{name}.tla"));
    let constraint_def = if constraint.is_empty() {
        String::new()
    } else {
        format!("C == {constraint}\n")
    };
    std::fs::write(
        &file,
        format!(
            "---- MODULE {name} ----\nEXTENDS Naturals, FiniteSets\nVARIABLES x, y\n\
             v == <<x, y>>\n{init}\n{next}\n{spec}\nLive == {live}\n{constraint_def}====\n"
        ),
    )?;
    let constraint_cfg = if constraint.is_empty() {
        ""
    } else {
        "CONSTRAINT C\n"
    };
    std::fs::write(
        file.with_extension("cfg"),
        format!("SPECIFICATION Spec\nPROPERTY Live\n{constraint_cfg}"),
    )?;
    for compat_tlc in [false, true] {
        let report = check_file(&CheckRequest {
            file: file.clone(),
            config: Some(file.with_extension("cfg")),
            compat_tlc,
            seed: Some(0),
            fp: Some(0),
            workers: Some(1),
            ..CheckRequest::default()
        })?;
        let json = report.to_json();
        assert_eq!(json["verdict"], verdict, "{name} ({compat_tlc}): {json}");
        if verdict == "incomplete-state" {
            assert_eq!(json["tlc"]["code"], 2109, "{name}: {json}");
        }
    }
    Ok(())
}

#[test]
fn incomplete_successors_follow_tlcs_initial_temporal_order() -> TestResult {
    let dir = std::env::temp_dir().join(format!("dive-incomplete-temporal-{}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    for case in CASES {
        check_case(&dir, case)?;
    }
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
