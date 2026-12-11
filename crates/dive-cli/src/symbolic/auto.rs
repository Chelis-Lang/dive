//! `--strategy auto`: which requests may try a finite representation, and
//! the fallback to Core.

use std::process::ExitCode;

use dive_api::symbolic::{Replay, Revision, Row};

// Only a single explicit selector may be removed. Leave duplicates for the
// regular strategy parser to reject, even when the first selector is auto.
pub(super) fn without_auto(args: &[String]) -> Option<Vec<String>> {
    let mut selectors = args
        .iter()
        .enumerate()
        .filter(|(_, arg)| arg.as_str() == "--strategy" || arg.starts_with("--strategy="));
    let (start, flag) = selectors.next()?;
    if selectors.next().is_some() {
        return None;
    }
    let count = match flag.as_str() {
        "--strategy=auto" => 1,
        "--strategy" if args.get(start + 1).is_some_and(|s| s == "auto") => 2,
        _ => return None,
    };
    let mut ordinary = args.to_vec();
    ordinary.drain(start..start + count);
    Some(ordinary)
}

// Core owns every other option, including non-JSON reporting, compatibility,
// limits on state counts and changes to the model's search path.
pub(super) fn finite_request(args: &[String]) -> bool {
    if std::env::vars_os().any(|(key, _)| {
        matches!(
            key.to_str(),
            Some("DIVE_COMPAT" | "DIVE_CORE_OPT" | "DIVE_CHAOS" | "DIVE_NATIVE_ATOM_AUDIT")
        )
    }) {
        return false;
    }
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        if !arg.starts_with('-') {
            continue;
        }
        let (key, inline) = arg
            .split_once('=')
            .map_or((arg.as_str(), None), |(k, v)| (k, Some(v)));
        let value = inline.or_else(|| it.next().map(String::as_str));
        match (key, value) {
            ("--config" | "--time-limit", Some(_)) | ("--output", Some("json")) => {}
            ("--max-memory", Some(v)) if v != "auto" => {}
            ("--workers", Some(v)) if v.parse::<u8>().is_ok_and(|w| (1..=8).contains(&w)) => {}
            _ => return false,
        }
    }
    true
}

pub(super) fn ordinary(
    args: &[String],
    out: &mut impl std::io::Write,
    err: &mut impl std::io::Write,
) -> ExitCode {
    let _ = writeln!(err, "dive: auto selected Core");
    super::super::check_command(args, out, err)
}

/// Whether `args` ask Core for a JSON report.
pub(super) fn json_output(args: &[String]) -> bool {
    let mut json = false;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.split_once('=') {
            Some(("--output", value)) => json = value == "json",
            _ if arg == "--output" => json = it.next().is_some_and(|value| value == "json"),
            _ => {}
        }
    }
    json
}

/// The Core check of `args`, the user's arguments without the selector,
/// after the engine found no finite representation of `revision`: the same
/// store and output format the user asked for (#1412). A JSON report's
/// counterexample is replayed independently with Core's seed and stamped
/// `counterexample.validation`.
pub(super) fn use_core(
    args: &[String],
    revision: &Revision,
    reason: &str,
    out: &mut impl std::io::Write,
    err: &mut impl std::io::Write,
) -> ExitCode {
    let _ = writeln!(err, "dive: auto selected Core ({reason})");
    if !json_output(args) {
        return super::super::check_command(args, out, err);
    }
    let mut printed = Vec::new();
    let status = super::super::check_command(args, &mut printed, err);
    let Ok(mut report) = serde_json::from_slice::<serde_json::Value>(&printed) else {
        let _ = out.write_all(&printed);
        return status;
    };
    let seed = report["options"]["seed"]
        .as_i64()
        .map(|seed| u64::from_ne_bytes(seed.to_ne_bytes()));
    let counterexample = &mut report["counterexample"];
    if let Some(trace) = counterexample.get("trace").filter(|trace| !trace.is_null()) {
        let trace = super::to_json(trace);
        let replayed = dive_api::symbolic::validate_trace(
            revision,
            &trace,
            Replay::default_seeded(seed.unwrap_or(0)),
        );
        if let Err(reason) = replayed {
            let mut row = Row::new();
            row.insert("verdict", "error").insert(
                "reason",
                format!("RuntimeError: independent Core trace validation failed: {reason}"),
            );
            super::print(out, &row);
            return ExitCode::from(3);
        }
        counterexample["validation"] = serde_json::Value::from("valid");
    }
    let _ = writeln!(out, "{report}");
    status
}
