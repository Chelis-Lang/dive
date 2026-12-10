//! Dispatch the explicitly requested finite safety strategy: to the Python
//! worker of the release companion, or in process to the Rust engine when
//! `DIVE_SYMBOLIC_ENGINE=rust` (ADR 0168).
//!
//! On the Rust engine a command that breaks several rules may get a
//! different one of its usage errors than the Python launcher gives, and an
//! option value may start with `-`; such commands are refused either way.

mod auto;
mod signals;

use std::path::PathBuf;
use std::process::{Command, ExitCode};

use dive_api::BudgetSetting;
use dive_api::symbolic::{
    self, CheckRequest, Flags, Json, Mode, Outcome, PathReceipt, Revision, Row, Strategy,
    StrategyKind,
};

pub(super) fn requested(args: &[String]) -> bool {
    args.iter()
        .any(|a| a == "--strategy" || a.starts_with("--strategy="))
}

fn options(args: &[String], command: &mut Command) -> Result<(), String> {
    let mut module = None;
    let mut config = None;
    let mut strategy = None;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let (key, inline) = arg
            .split_once('=')
            .map_or((arg.as_str(), None), |(k, v)| (k, Some(v)));
        let mut value = || {
            inline
                .or_else(|| args.next().map(String::as_str))
                .ok_or_else(|| format!("{key} needs a value"))
        };
        match key {
            "--strategy" => {
                if strategy.replace(value()?).is_some() {
                    return Err("--strategy given twice".to_owned());
                }
            }
            "--config" => {
                if config.replace(PathBuf::from(value()?)).is_some() {
                    return Err("--config given twice".to_owned());
                }
            }
            "--property-proof"
            | "--type-invariant"
            | "--write-predicate"
            | "--verify-predicate"
            | "--trace"
            | "--max-orbits"
            | "--workers"
            | "--path-bound"
            | "--k-induction"
            | "--write-path-receipt"
            | "--verify-path-receipt" => {
                command.arg(key).arg(value()?);
            }
            "--recheck" if inline.is_none() => {
                let revision = value()?;
                let config = args
                    .next()
                    .ok_or_else(|| "--recheck needs MODULE CONFIG".to_owned())?;
                command.arg(key).arg(revision).arg(config);
            }
            "--prove-inductive" | "--refine-domains" if inline.is_none() => {
                command.arg(key);
            }
            "--output" if value()? == "json" => {}
            "--time-limit" => match super::time_limit(value()?) {
                Some(BudgetSetting::Explicit(time)) => {
                    command.arg(key).arg(time.as_secs_f64().to_string());
                }
                Some(BudgetSetting::Unlimited) => {}
                _ => return Err("expected a positive duration or none".to_owned()),
            },
            "--max-memory" => match super::max_memory(value()?) {
                Some(BudgetSetting::Explicit(bytes)) if bytes >= 1 << 20 => {
                    command.arg(key).arg((bytes >> 20).to_string());
                }
                Some(BudgetSetting::Unlimited) => {}
                _ => {
                    return Err("symbolic memory budget must be at least 1 MiB, or none".to_owned());
                }
            },
            _ if !arg.starts_with('-') && module.is_none() => module = Some(PathBuf::from(arg)),
            _ => return Err(format!("unsupported symbolic argument: {arg}")),
        }
    }
    match strategy {
        Some("symbolic" | "auto") => {}
        Some("occupancy") => {
            command.arg("--occupancy");
        }
        Some("compiled") => {
            command.arg("--compiled");
        }
        Some("symbolic-path") => {
            command.arg("--symbolic-path");
        }
        Some("finite-induction") => {
            command.arg("--finite-induction");
        }
        _ => {
            return Err(
                "--strategy expects auto, symbolic, occupancy, compiled, finite-induction or symbolic-path"
                    .to_owned(),
            );
        }
    }
    let module = module.ok_or_else(|| "missing TLA+ module".to_owned())?;
    let config = config.unwrap_or_else(|| module.with_extension("cfg"));
    command.arg("--").arg(module).arg(config);
    Ok(())
}

/// The engine `DIVE_SYMBOLIC_ENGINE` selects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Engine {
    /// The Python worker of the release companion (the default).
    Python,
    /// The Rust engine, in process.
    Rust,
}

fn engine() -> Result<Engine, String> {
    match std::env::var("DIVE_SYMBOLIC_ENGINE").ok().as_deref() {
        None | Some("" | "python") => Ok(Engine::Python),
        Some("rust") => Ok(Engine::Rust),
        Some(_) => Err("DIVE_SYMBOLIC_ENGINE expects rust or python".to_owned()),
    }
}

pub(super) fn run(
    args: &[String],
    out: &mut impl std::io::Write,
    err: &mut impl std::io::Write,
) -> ExitCode {
    match engine() {
        Ok(Engine::Python) => python(args, out, err),
        Ok(Engine::Rust) => in_process(args, out, err),
        Err(reason) => super::simulation_usage_error(err, &reason),
    }
}

fn python(
    args: &[String],
    out: &mut impl std::io::Write,
    err: &mut impl std::io::Write,
) -> ExitCode {
    let Ok(dive) = std::env::current_exe() else {
        return super::simulation_usage_error(err, "could not locate the running Dive executable");
    };
    let Some(bin) = dive.parent() else {
        return super::simulation_usage_error(err, "could not locate the Dive installation");
    };
    let worker = bin.join("libexec/dive-symbolic");
    let python = worker.join("python/bin/python3.11");
    let mut command = Command::new(&python);
    let auto = auto::without_auto(args);
    if let Some(core) = &auto {
        // Without a worker, the user gets exactly the Core check they would
        // have got without `--strategy auto` (#1412).
        if !auto::finite_request(core)
            || !cfg!(target_os = "linux")
            || !python.is_file()
            || !worker.join("symbolic_input").is_file()
            || !worker.join("auto.py").is_file()
        {
            return auto::ordinary(core, out, err);
        }
        // Both the finite worker and its Core alternative use exact identity.
        let mut exact = core.clone();
        if !exact
            .iter()
            .any(|a| a == "--output" || a.starts_with("--output="))
        {
            exact.extend(["--output".to_owned(), "json".to_owned()]);
        }
        exact.extend(["--store".to_owned(), "exact".to_owned()]);
        command
            .arg("-Es")
            .arg(worker.join("check.py"))
            .arg("--auto-core-args")
            .arg(serde_json::Value::from(exact).to_string());
    } else {
        command.arg("-Es").arg(worker.join("check.py"));
    }
    command
        .arg("--exporter")
        .arg(worker.join("symbolic_input"))
        .arg("--dive")
        .arg(dive);
    if let Err(reason) = options(args, &mut command) {
        return super::simulation_usage_error(err, &reason);
    }
    if let Err(reason) = super::engine_from_env() {
        return super::simulation_usage_error(err, &reason);
    }
    // A supervisor sending TERM to the public CLI reaches the worker supervisor
    // even while a native decision-diagram operation is in progress.
    #[cfg(unix)]
    let result: std::io::Result<std::process::ExitStatus> = {
        use std::os::unix::process::CommandExt as _;
        Err(command.exec())
    };
    #[cfg(not(unix))]
    let result = command.status();
    match result {
        Ok(status) => ExitCode::from(
            status
                .code()
                .and_then(|n| u8::try_from(n).ok())
                .unwrap_or(4),
        ),
        Err(error) => {
            if let Some(core) = auto {
                return auto::ordinary(&core, out, err);
            }
            let _ = writeln!(
                err,
                "symbolic worker unavailable in this installation: {error}"
            );
            ExitCode::from(super::EXIT_UNSUPPORTED)
        }
    }
}

/// `int(value)` as the worker's argument parser reads it.
fn int(option: &str, value: &str) -> Result<i64, String> {
    symbolic::parse_int(option, value).map_err(|error| error.message().to_owned())
}

/// The arguments of `dive check --strategy ...` as the rule table reads
/// them, checked against the table, and the request they make.
#[allow(
    clippy::too_many_lines,
    reason = "one option table, option for option with the worker's launcher"
)]
fn parse(args: &[String]) -> Result<CheckRequest, String> {
    let mut flags = Flags::default();
    let mut module = None;
    let mut config = None;
    let mut strategy = None;
    let mut type_invariant = None;
    let mut write_predicate = None;
    let mut verify_predicate = None;
    let mut trace = None;
    let mut write_receipt = None;
    let mut verify_receipt = None;
    let mut recheck = Vec::new();
    let mut time_limit = None;
    let mut max_memory = None;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let (key, inline) = arg
            .split_once('=')
            .map_or((arg.as_str(), None), |(k, v)| (k, Some(v)));
        let mut value = || {
            inline
                .or_else(|| args.next().map(String::as_str))
                .ok_or_else(|| format!("{key} needs a value"))
        };
        match key {
            "--strategy" => {
                if strategy.replace(value()?).is_some() {
                    return Err("--strategy given twice".to_owned());
                }
            }
            "--config" => {
                if config.replace(PathBuf::from(value()?)).is_some() {
                    return Err("--config given twice".to_owned());
                }
            }
            "--property-proof" => flags.property_proof = Some(value()?.to_owned()),
            "--type-invariant" => {
                let name = value()?;
                flags.type_invariant = !name.is_empty();
                type_invariant = Some(name.to_owned());
            }
            "--write-predicate" => {
                write_predicate = Some(PathBuf::from(value()?));
                flags.write_predicate = true;
            }
            "--verify-predicate" => {
                verify_predicate = Some(PathBuf::from(value()?));
                flags.verify_predicate = true;
            }
            "--trace" => {
                trace = Some(PathBuf::from(value()?));
                flags.trace = true;
            }
            "--max-orbits" => flags.max_orbits = Some(int(key, value()?)?),
            "--workers" => {
                let workers = int(key, value()?)?;
                if !(1..=8).contains(&workers) {
                    return Err(format!(
                        "argument --workers: invalid choice: {workers} (choose from 1, 2, 3, 4, 5, 6, 7, 8)"
                    ));
                }
                flags.workers = Some(workers);
            }
            "--path-bound" => flags.path_bounds.push(int(key, value()?)?),
            "--k-induction" => flags.k_induction = Some(int(key, value()?)?),
            "--write-path-receipt" => {
                write_receipt = Some(PathBuf::from(value()?));
                flags.write_path_receipt = true;
            }
            "--verify-path-receipt" => {
                verify_receipt = Some(PathBuf::from(value()?));
                flags.verify_path_receipt = true;
            }
            "--recheck" if inline.is_none() => {
                let revision = value()?;
                let config = args
                    .next()
                    .ok_or_else(|| "--recheck needs MODULE CONFIG".to_owned())?;
                recheck.push(Revision::new(revision, config));
                flags.recheck = true;
            }
            "--prove-inductive" if inline.is_none() => flags.prove_inductive = true,
            "--refine-domains" if inline.is_none() => flags.refine_domains = true,
            "--output" if value()? == "json" => {}
            "--time-limit" => match super::time_limit(value()?) {
                Some(BudgetSetting::Explicit(time)) => time_limit = Some(time),
                Some(BudgetSetting::Unlimited) => time_limit = None,
                _ => return Err("expected a positive duration or none".to_owned()),
            },
            "--max-memory" => match super::max_memory(value()?) {
                Some(BudgetSetting::Explicit(bytes)) if bytes >= 1 << 20 => {
                    max_memory = Some(bytes >> 20 << 20);
                }
                // An explicit `none` keeps auto from taking its default.
                Some(BudgetSetting::Unlimited) => max_memory = Some(u64::MAX),
                _ => {
                    return Err("symbolic memory budget must be at least 1 MiB, or none".to_owned());
                }
            },
            _ if !arg.starts_with('-') && module.is_none() => module = Some(PathBuf::from(arg)),
            _ => return Err(format!("unsupported symbolic argument: {arg}")),
        }
    }
    flags.strategy = match strategy {
        Some("auto") => StrategyKind::Auto,
        Some("symbolic") => StrategyKind::Symbolic,
        Some("occupancy") => StrategyKind::Occupancy,
        Some("compiled") => StrategyKind::Compiled,
        Some("symbolic-path") => StrategyKind::SymbolicPath,
        Some("finite-induction") => StrategyKind::FiniteInduction,
        _ => {
            return Err(
                "--strategy expects auto, symbolic, occupancy, compiled, finite-induction or symbolic-path"
                    .to_owned(),
            );
        }
    };
    let module = module.ok_or_else(|| "missing TLA+ module".to_owned())?;
    let config = config.unwrap_or_else(|| module.with_extension("cfg"));
    // Only the in-process engine supports parallel BDD images. The preview
    // worker's option table still treats --workers as a packed-search flag.
    let image_threads = if flags.strategy == StrategyKind::Symbolic {
        flags
            .workers
            .take()
            .and_then(|workers| usize::try_from(workers).ok())
            .unwrap_or(1)
    } else {
        1
    };
    symbolic::usage(&flags).map_err(|error| error.message().to_owned())?;

    let workers = flags
        .workers
        .and_then(|workers| u8::try_from(workers).ok())
        .unwrap_or(1);
    let strategy = match flags.strategy {
        StrategyKind::Auto => Strategy::auto(workers),
        StrategyKind::Occupancy => Strategy::occupancy(
            flags
                .max_orbits
                .and_then(|orbits| u64::try_from(orbits).ok()),
        ),
        StrategyKind::Compiled => Strategy::compiled(workers),
        StrategyKind::FiniteInduction => Strategy::FiniteInduction,
        StrategyKind::SymbolicPath => Strategy::symbolic_path(
            flags
                .path_bounds
                .iter()
                .map(|bound| u32::try_from(*bound))
                .collect::<Result<_, _>>()
                .map_err(|_| "--path-bound exceeds the largest path bound".to_owned())?,
            flags
                .k_induction
                .map(u32::try_from)
                .transpose()
                .map_err(|_| "--k-induction exceeds the largest induction length".to_owned())?,
            PathReceipt::new(write_receipt, verify_receipt),
        ),
        _ => Strategy::Symbolic,
    };
    let mut request = CheckRequest::new(module, config, strategy);
    request.revisions.extend(recheck);
    request.mode = match flags.property_proof {
        Some(property) => Mode::PropertyProof { property },
        None if flags.prove_inductive => Mode::ProveInductive,
        None => Mode::Search,
    };
    request.compat_tlc = compat_tlc(
        &request.strategy,
        std::env::var("DIVE_COMPAT").ok().as_deref(),
    );
    request.type_invariant = type_invariant;
    request.refine_domains = flags.refine_domains;
    request.write_predicate = write_predicate;
    request.verify_predicate = verify_predicate;
    request.trace = trace;
    request.budget.time_limit = time_limit;
    request.budget.max_memory = max_memory;
    request.budget.image_threads = image_threads;
    Ok(request)
}

/// Whether the request runs in the TLC profile, from `DIVE_COMPAT`. Finite
/// induction, as `finite_certificate.py`, takes every value but `dive` for
/// another profile and refuses it; the other strategies take only `tlc`.
fn compat_tlc(strategy: &Strategy, profile: Option<&str>) -> bool {
    match strategy {
        Strategy::FiniteInduction => profile.is_some_and(|profile| profile != "dive"),
        _ => profile == Some("tlc"),
    }
}

/// Prints `row` as one line, as the Python worker prints it.
fn print(out: &mut impl std::io::Write, row: &Row) {
    let line = row
        .dumps()
        .or_else(|error| Row::terminal(&error).dumps())
        .unwrap_or_else(|_| r#"{"verdict": "error"}"#.to_owned());
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}

/// `value` as the engine's JSON.
fn to_json(value: &serde_json::Value) -> Json {
    match value {
        serde_json::Value::Null => Json::Null,
        serde_json::Value::Bool(flag) => Json::Bool(*flag),
        serde_json::Value::Number(number) => number
            .as_i64()
            .map(Json::from)
            .or_else(|| number.as_u64().map(Json::from))
            .unwrap_or_else(|| Json::Float(number.as_f64().unwrap_or(f64::NAN))),
        serde_json::Value::String(text) => Json::Str(text.clone()),
        serde_json::Value::Array(items) => Json::Array(items.iter().map(to_json).collect()),
        serde_json::Value::Object(members) => Json::object(
            members
                .iter()
                .map(|(key, value)| (key.clone(), to_json(value))),
        ),
    }
}

/// `dive check --strategy ...` on the Rust engine, in process.
fn in_process(
    args: &[String],
    out: &mut impl std::io::Write,
    err: &mut impl std::io::Write,
) -> ExitCode {
    let core = auto::without_auto(args);
    if let Some(core) = &core
        && !auto::finite_request(core)
    {
        return auto::ordinary(core, out, err);
    }
    let request = match parse(args) {
        Ok(request) => request,
        Err(reason) => return super::simulation_usage_error(err, &reason),
    };
    if let Err(reason) = super::engine_from_env() {
        return super::simulation_usage_error(err, &reason);
    }
    let mut request = request;
    let signals = signals::Watch::install();
    request.budget.cancel = Some(signals.flag());
    let checked = symbolic::check(&request, &mut |row| print(out, row));
    drop(signals);
    match checked {
        Err(error) => super::simulation_usage_error(err, error.message()),
        Ok(Outcome::Done(status)) => ExitCode::from(status.exit_code()),
        Ok(Outcome::UseCore { reason, .. }) => match (&core, request.revisions.first()) {
            (Some(core), Some(revision)) => auto::use_core(core, revision, &reason, out, err),
            _ => super::simulation_usage_error(err, "auto selected Core without a Core request"),
        },
        Ok(_) => ExitCode::from(3),
    }
}

#[cfg(test)]
mod tests {
    use dive_api::symbolic::Strategy;

    use super::compat_tlc;

    #[test]
    fn finite_induction_takes_every_profile_but_dive_for_another() {
        let finite = Strategy::FiniteInduction;
        assert!(!compat_tlc(&finite, None));
        assert!(!compat_tlc(&finite, Some("dive")));
        for profile in ["tlc", "TLC", "foo", ""] {
            assert!(compat_tlc(&finite, Some(profile)), "{profile}");
        }
        let symbolic = Strategy::Symbolic;
        assert!(compat_tlc(&symbolic, Some("tlc")));
        for profile in [None, Some("dive"), Some("TLC"), Some("foo")] {
            assert!(!compat_tlc(&symbolic, profile), "{profile:?}");
        }
    }
}
