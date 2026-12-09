//! An error on the first state of a temporal check reports the same result at
//! every worker count (#1456).
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "pinned worker-count controls"
)]
use dive_api::trace::{SpecModel, TraceOptions};
use dive_api::{CheckRequest, ExitConvention, check_file};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

const WIDTHS: [usize; 3] = [2, 4, 8];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The `Row*`/`MinChoose*` models whose first source row fails with TLC's
/// GENERAL 1000, pinned by the `fairness-primary` goldens.
const SOURCE_ROW_ERRORS: [&str; 5] = [
    "MinChooseFair",
    "MinChooseFairSafeNext",
    "RowActionBeforeState",
    "RowSelfThenError",
    "RowStateAfterQuietAction",
];

/// The type-error models whose row error has no certified TLC class.
const UNCERTIFIED_ROW_ERRORS: [(&str, &str); 2] = [
    ("native-sequence-operators", "SequenceAppendTypeError"),
    ("native-temporal-operators", "NativeLenTypeError"),
];

fn corpus(name: &str) -> PathBuf {
    root().join(format!(
        "conformance/corpus/fairness-primary/specifications/{name}/{name}.tla"
    ))
}

fn fairness_copies(name: &str) -> [PathBuf; 2] {
    [
        root().join(format!(
            "crates/dive-api/tests/fixtures/fairness-primary/{name}.tla"
        )),
        corpus(name),
    ]
}

fn type_error_copies(suite: &str, name: &str) -> [PathBuf; 2] {
    [
        root().join(format!(
            "crates/dive-api/tests/fixtures/{suite}/models/{name}/{name}.tla"
        )),
        root().join(format!(
            "crates/dive-liveness/tests/fixtures/probes/{suite}/models/{name}/{name}.tla"
        )),
    ]
}

fn request(file: &Path, tlc: bool, workers: usize) -> CheckRequest {
    CheckRequest {
        file: file.to_owned(),
        config: Some(file.with_extension("cfg")),
        compat_tlc: tlc,
        workers: Some(workers),
        seed: Some(0),
        fp: Some(0),
        ..CheckRequest::default()
    }
}

/// Every field of the result a user or the harness compares.
fn observed(file: &Path, tlc: bool, workers: usize) -> Value {
    let report = check_file(&request(file, tlc, workers)).expect("check");
    let json = report.to_json();
    json!({
        "verdict": json["verdict"],
        "exit_code": report.exit_code_for(ExitConvention::Tlc),
        "native_exit_code": report.exit_code_for(ExitConvention::Native),
        "tlc": json["tlc"],
        "error_site": json["error_site"],
        "property": json["property"],
        "statistics": json["statistics"],
        "diagnostic": json["diagnostics"][0]["code"],
        "message": json["message"],
        "trace": json["counterexample"]["trace"],
        "validation": json["counterexample"]["validation"],
    })
}

fn same_at(file: &Path, tlc: bool, widths: &[usize]) -> Value {
    let one = observed(file, tlc, 1);
    for &workers in widths {
        assert_eq!(
            observed(file, tlc, workers),
            one,
            "{} compat_tlc={tlc} workers={workers}",
            file.display()
        );
    }
    one
}

fn assert_general_1000(one: &Value, file: &Path) {
    assert_eq!(one["verdict"], "evaluation-error", "{}", file.display());
    assert_eq!(one["exit_code"], 255);
    assert_eq!(one["tlc"]["code"], 1000);
    assert_eq!(one["error_site"], "temporal-source-row");
    assert_eq!(one["validation"], "valid");
}

fn assert_refusal(one: &Value, file: &Path) {
    assert_eq!(one["verdict"], "unsupported", "{}", file.display());
    assert_eq!(one["exit_code"], 3);
    assert!(one["tlc"].is_null());
}

/// The `Next` error TLC reports whatever the fairness row does, with a word
/// the independent validator confirms under the temporal configuration.
fn assert_next_error(one: &Value, file: &Path, tlc: bool, verdict: &str, code: u32, exit: i32) {
    assert_eq!(one["verdict"], verdict, "{}", file.display());
    assert_eq!(one["exit_code"], exit);
    assert_eq!(one["tlc"]["code"], code);
    assert_eq!(one["error_site"], "next-state");
    assert_eq!(
        one["statistics"]["generated"], 1,
        "TLC's golden counts: 1 generated, 1 distinct, depth 1"
    );
    assert_eq!(one["statistics"]["distinct"], 1);
    assert_eq!(one["statistics"]["depth"], 1);
    assert_eq!(validation(file, tlc, &one["trace"]), "valid");
}

fn validation(file: &Path, tlc: bool, word: &Value) -> String {
    let model = SpecModel::load(
        file,
        &file.with_extension("cfg"),
        &TraceOptions {
            compat_tlc: tlc,
            run: Some((0, 0)),
            ..TraceOptions::default()
        },
    )
    .expect("fresh source model");
    let word = dive_trace::TraceDoc::from_json(word).expect("trace document");
    match model.try_validate(&word).expect("fresh replay").validation {
        dive_trace::Validation::Valid => "valid".into(),
        dive_trace::Validation::Unsupported(reason) => format!("unsupported: {reason}"),
        other => format!("{other:?}"),
    }
}

#[test]
fn a_first_state_error_has_one_class_and_exit_code_at_one_and_four_workers() {
    // A failing Next, a completed Next before a failing fairness row, a row
    // error with no certified class, and a Next error TLC reports itself.
    for name in ["MinChooseFair", "MinChooseFairSafeNext"] {
        let [file, _] = fairness_copies(name);
        assert_general_1000(&same_at(&file, false, &[4]), &file);
    }
    let [file, _] = type_error_copies("native-temporal-operators", "NativeLenTypeError");
    assert_refusal(&same_at(&file, false, &[4]), &file);
    let file = corpus("RowDifferentPrimary");
    let one = same_at(&file, false, &[4]);
    assert_next_error(&one, &file, false, "evaluation-error", 2179, 255);
}

#[test]
fn every_first_state_error_fixture_agrees_across_worker_counts_in_both_profiles() {
    for tlc in [false, true] {
        for name in SOURCE_ROW_ERRORS {
            for file in fairness_copies(name) {
                assert_general_1000(&same_at(&file, tlc, &WIDTHS), &file);
            }
        }
        for (suite, name) in UNCERTIFIED_ROW_ERRORS {
            for file in type_error_copies(suite, name) {
                assert_refusal(&same_at(&file, tlc, &WIDTHS), &file);
            }
        }
        // Next fails with a division by zero; the fairness row fails with a
        // CHOOSE (RowDifferentPrimary) or with the same division (DivRow).
        for file in fairness_copies("RowDifferentPrimary")
            .into_iter()
            .chain([corpus("DivRow")])
        {
            let one = same_at(&file, tlc, &WIDTHS);
            assert_next_error(&one, &file, tlc, "evaluation-error", 2179, 255);
        }
        let file = corpus("AssertNext");
        let one = same_at(&file, tlc, &WIDTHS);
        assert_next_error(&one, &file, tlc, "assertion-failure", 2132, 14);
    }
}

#[test]
fn a_next_error_is_neither_reported_nor_valid_when_a_property_predicate_fails_on_the_initial_state()
{
    // TLC evaluates the tableau's state predicates on the initial state before
    // Next, so the Next error is not what TLC reports. `[]<>p` and `<>[]p` are
    // split off the tableau: TLC evaluates their `p` only after Next (pinned
    // TLC reports 2179 for both recurrence shapes and 1000 for `<>p`).
    let scratch = std::env::temp_dir().join(format!("dive-first-source-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).expect("temporary source directory");
    let file = scratch.join("InitAtom.tla");
    std::fs::write(
        file.with_extension("cfg"),
        "SPECIFICATION Spec\nPROPERTY Live\n",
    )
    .expect("configuration");
    let write = |live: &str| {
        std::fs::write(
            &file,
            format!(
                "---- MODULE InitAtom ----\nEXTENDS Naturals\nVARIABLE x\nInit == x = 0\nNext == x' = 1 \\div x\nSpec == Init /\\ [][Next]_x\nLive == {live}\n====\n"
            ),
        )
        .expect("source");
    };
    for tlc in [false, true] {
        let mut word = Value::Null;
        for live in [
            "<>(x = 1)",
            "[]<>((1 \\div x) = 1)",
            "<>[]((1 \\div x) = 1)",
            "[]<>((1 \\div x) = 1) => <>(x = 1)",
        ] {
            write(live);
            let one = same_at(&file, tlc, &WIDTHS);
            assert_eq!(one["tlc"]["code"], 2179, "{live}: {one}");
            assert_eq!(validation(&file, tlc, &one["trace"]), "valid", "{live}");
            // The claimed class is checked, not trusted.
            let mut forged = one["trace"].clone();
            forged["ending"]["ec"] = json!("TLC_MODULE_EVALUATING");
            assert_ne!(validation(&file, tlc, &forged), "valid");
            word = one["trace"].clone();
        }
        for live in [
            "<>((1 \\div x) = 1)",
            "((1 \\div x) = 1) ~> (x = 1)",
            "[]([]<>((1 \\div x) = 1))",
        ] {
            write(live);
            let one = same_at(&file, tlc, &WIDTHS);
            assert_refusal(&one, &file);
            // The same word is not valid for this property either.
            let result = validation(&file, tlc, &word);
            assert!(result.starts_with("unsupported"), "{live}: {result}");
        }
    }
    std::fs::remove_dir_all(scratch).expect("remove temporary source inputs");
}

fn golden(name: &str) -> Value {
    serde_json::from_str(
        &std::fs::read_to_string(root().join(format!(
            "conformance/golden/tlc-2026.10.06.014338/fairness-primary/specifications/{name}/{name}.cfg.json"
        )))
        .expect("golden"),
    )
    .expect("golden JSON")
}

/// TLC evaluates a property's state predicates on every initial state before
/// Next on any of them, so their error (GENERAL 1000, or 2102 for a value that
/// is not a Boolean) is its primary and the Next error is never reached. dive
/// refuses by name at every worker count and never reports the Next error
/// (#1467).
#[test]
fn a_next_error_behind_a_failing_initial_tableau_predicate_is_refused_at_every_worker_count() {
    for (name, code) in [
        ("RowBehindTableauError", 1000),
        ("TableauInitNextError", 1000),
        ("TwoInitTableauError", 1000),
        ("TableauNonBooleanNext", 2102),
    ] {
        let file = corpus(name);
        assert_eq!(golden(name)["result"]["error_codes"][0], code, "{name}");
        for tlc in [false, true] {
            let one = same_at(&file, tlc, &WIDTHS);
            assert_refusal(&one, &file);
            assert!(
                one["message"]
                    .as_str()
                    .is_some_and(|message| message.contains("state predicates of the temporal")),
                "{name}: {one}"
            );
        }
    }
}

/// Parts TLC does not evaluate before Next keep the Next error: quantified
/// fairness, a fairness subscript, and predicates that evaluate on each of
/// several initial states. Class, exit code and counts are the goldens', and
/// the validator confirms the word, at every worker count.
#[test]
fn a_next_error_on_an_initial_state_keeps_tlcs_result_when_no_tableau_predicate_fails() {
    for name in [
        "QuantifiedFairNext",
        "FairSubscriptNext",
        "TwoInitNext",
        "RepeatedInitNext",
    ] {
        let file = corpus(name);
        let golden = golden(name);
        let expected = &golden["result"];
        assert_eq!(expected["verdict_code"], 2179, "{name}");
        for tlc in [false, true] {
            let one = same_at(&file, tlc, &WIDTHS);
            assert_eq!(one["verdict"], "evaluation-error", "{name}: {one}");
            assert_eq!(one["tlc"]["code"], 2179, "{name}");
            assert_eq!(one["exit_code"], expected["exit_code"], "{name}");
            assert_eq!(one["error_site"], "next-state", "{name}");
            let counts = &expected["counts"];
            let statistics = &one["statistics"];
            assert_eq!(
                statistics["generated"], counts["states_generated"],
                "{name}"
            );
            assert_eq!(statistics["distinct"], counts["distinct_states"], "{name}");
            assert_eq!(
                statistics["left_on_queue"], counts["states_left_on_queue"],
                "{name}"
            );
            assert_eq!(statistics["depth"], counts["depth"], "{name}");
            assert_eq!(validation(&file, tlc, &one["trace"]), "valid", "{name}");
        }
    }
}
