//! Integers in traces: a number up to 2^53 in magnitude, `{"int": "..."}`
//! beyond. dive 0.2 wrote every `i64` as a number, and its traces still
//! validate.
//!
//! `fixtures/trace-0.2/trace.json` is the `counterexample.trace` that
//! dive 0.2.0 wrote for `BigCounter` (`dive check BigCounter.tla --workers 1
//! --seed 0 --fp 0 --output json`): bare numbers up to `i64::MIN`, and
//! `{"int": ...}` beyond it.

use std::path::PathBuf;
use std::process::Command;

use serde_json::{Value, json};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/trace-0.2")
}

fn dive(args: &[&std::ffi::OsStr]) -> std::io::Result<std::process::Output> {
    Command::new(env!("CARGO_BIN_EXE_dive"))
        .args(args)
        .env_remove("DIVE_COMPAT")
        .env_remove("DIVE_CHAOS")
        .output()
}

fn validate(trace: &std::path::Path) -> Result<Value, Box<dyn std::error::Error>> {
    let module = fixtures().join("BigCounter.tla");
    let output = dive(&[
        "validate-trace".as_ref(),
        module.as_os_str(),
        "--trace".as_ref(),
        trace.as_os_str(),
        "--output".as_ref(),
        "json".as_ref(),
    ])?;
    let validation: Value = serde_json::from_slice(&output.stdout)?;
    assert!(output.status.success(), "{validation}");
    Ok(validation)
}

#[test]
fn a_dive_0_2_trace_with_bare_64_bit_integers_validates() -> TestResult {
    let validation = validate(&fixtures().join("trace.json"))?;
    assert_eq!(validation["result"], "valid", "{validation}");
    Ok(())
}

#[test]
fn core_writes_integers_beyond_2_53_in_the_tagged_form() -> TestResult {
    let module = fixtures().join("BigCounter.tla");
    let output = dive(&[
        "check".as_ref(),
        module.as_os_str(),
        "--workers=1".as_ref(),
        "--seed=0".as_ref(),
        "--fp=0".as_ref(),
        "--output".as_ref(),
        "json".as_ref(),
    ])?;
    let report: Value = serde_json::from_slice(&output.stdout)?;
    let trace = &report["counterexample"]["trace"];
    let values: Vec<&Value> = trace["states"]
        .as_array()
        .ok_or("states")?
        .iter()
        .map(|state| &state["values"])
        .collect();
    assert_eq!(
        values,
        [
            &json!({"x": 9_007_199_254_740_991_u64, "y": {"int": "-9223372036854775807"}}),
            &json!({"x": 9_007_199_254_740_992_u64, "y": {"int": "-9223372036854775808"}}),
            &json!({"x": {"int": "9007199254740993"}, "y": {"int": "-9223372036854775809"}}),
        ],
        "{report}"
    );
    let scratch =
        std::env::temp_dir().join(format!("dive-exact-trace-{}.json", std::process::id()));
    std::fs::write(&scratch, serde_json::to_vec(trace)?)?;
    let validation = validate(&scratch);
    let _ = std::fs::remove_file(&scratch);
    assert_eq!(validation?["result"], "valid");
    Ok(())
}
