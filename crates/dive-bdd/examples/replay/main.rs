//! Replay a `dive-symbolic-replay-v1` reachability fixture (not run in CI's
//! slow path; `tests/replay.rs` replays the small committed fixture).
//!
//! Runs the schedule of `docs/developer/symbolic-preview.md` on one back end,
//! checks every expected number and prints one JSON line in the layout of
//! This also records expectations for a freshly exported Rust problem.
//!
//! ```sh
//! cargo run --release -p dive-bdd --example replay -- \
//!     scripts/symbolic/fixtures/replay-tiny.json --backend native --follow
//! ```
//!
//! Options:
//! - `--backend native`: the only back end.
//! - `--follow`: take each layer's source from the fixture.
//! - `--record OUTPUT`: record the exact schedule and its results in a new file.
//! - `--layers faithful|retain|export|drop`: keep the frontiers as the
//!   exporting engine did, as handles, as node lists outside the manager, or
//!   not at all. `--drop-layers` is `--layers drop`.
//! - `--threads N`: threads offered to the image of each layer.
//! - `--cluster NODES`: conjoin each action's guard and independent parts at
//!   load into relations of at most this many nodes (`BddManager::cluster`).
//! - `--memory-estimate BYTES`: memory the manager plans for; the default is
//!   the estimate the exporting engine gave CUDD, and 0 plans nothing.
//! - `--cache-log2 N`, `--gc-threshold NODES`, `--node-budget NODES`.

mod replay;

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use dive_bdd::{BddManager, Config, NativeManager};
use replay::{Fixture, Layers, Options, Outcome, ReplayError};

struct Args {
    fixture: PathBuf,
    backend: String,
    options: Options,
    config: Config,
    memory_estimate: Option<usize>,
    record: Option<PathBuf>,
}

fn usage() -> String {
    "usage: replay FIXTURE [--backend native] [--follow | --record OUTPUT] \
     [--layers faithful|retain|export|drop] [--drop-layers] [--threads N] [--cluster NODES] \
     [--memory-estimate BYTES] [--cache-log2 N] [--gc-threshold NODES] [--node-budget NODES]"
        .to_owned()
}

fn parse_args() -> Result<Args, String> {
    let mut fixture = None;
    let mut backend = "native".to_owned();
    let mut options = Options::default();
    let mut config = Config::default();
    let mut memory_estimate = None;
    let mut record = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(usage);
        let number = |text: String| text.parse::<usize>().map_err(|_| usage());
        match arg.as_str() {
            "--backend" => backend = value()?,
            "--follow" => options.follow = true,
            "--record" => record = Some(PathBuf::from(value()?)),
            "--drop-layers" => options.layers = Layers::Drop,
            "--layers" => {
                options.layers = match value()?.as_str() {
                    "faithful" => Layers::Faithful,
                    "retain" => Layers::Retain,
                    "export" => Layers::Export,
                    "drop" => Layers::Drop,
                    _ => return Err(usage()),
                };
            }
            "--threads" => options.threads = number(value()?)?.max(1),
            "--cluster" => options.cluster = number(value()?)?,
            "--cache-log2" => {
                config =
                    config.with_cache_log2(u8::try_from(number(value()?)?).map_err(|_| usage())?);
            }
            "--memory-estimate" => memory_estimate = Some(number(value()?)?),
            "--gc-threshold" => config = config.with_gc_threshold(number(value()?)?),
            "--node-budget" => config = config.with_node_budget(number(value()?)?),
            _ if fixture.is_none() && !arg.starts_with('-') => fixture = Some(PathBuf::from(arg)),
            _ => return Err(usage()),
        }
    }
    if record.is_some()
        && (options.follow || options.layers != Layers::Faithful || options.cluster != 0)
    {
        return Err("--record requires the fixture's unmodified replay schedule".to_owned());
    }
    Ok(Args {
        fixture: fixture.ok_or_else(usage)?,
        backend,
        options,
        config,
        memory_estimate,
        record,
    })
}

/// Peak resident set of this process, in KiB.
fn peak_rss_kib() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|status| {
            status.lines().find_map(|line| {
                line.strip_prefix("VmHWM:")?
                    .trim()
                    .trim_end_matches("kB")
                    .trim()
                    .parse()
                    .ok()
            })
        })
        .unwrap_or(0)
}

fn run<M: BddManager>(args: &Args, started: Instant) -> Result<bool, ReplayError> {
    let text = std::fs::read_to_string(&args.fixture)
        .map_err(|error| ReplayError::Fixture(error.to_string()))?;
    let (fixture, capture) = if args.record.is_some() {
        (Fixture::parse_capture(&text)?, Some(text))
    } else {
        (Fixture::parse(&text)?, None)
    };
    let estimate = args.memory_estimate.unwrap_or(fixture.memory_estimate());
    let mut config = args.config.clone();
    if estimate > 0 {
        config = config.with_memory_estimate(estimate);
    }
    let (mut manager, problem) = fixture.load::<M>(config, &args.options)?;
    let sources = args.options.follow.then(|| fixture.recorded_sources());
    let loaded = Instant::now();
    let loaded_rss = peak_rss_kib();
    let outcome = replay::replay(&mut manager, &problem, &args.options, sources.as_deref())?;
    let finished = Instant::now();
    if let (Some(output), Some(capture)) = (&args.record, capture) {
        drop(problem);
        drop(manager);
        record(&fixture, &outcome, &capture, output, started)?;
        return Ok(true);
    }
    let wrong = fixture.expected()?.mismatches(&outcome);
    let stats = manager.stats();
    let text = |count: &Option<num_bigint::BigUint>| count.as_ref().map(ToString::to_string);
    let report = serde_json::json!({
        "format": "dive-symbolic-replay-report-v1",
        "fixture": args.fixture.file_name().map(|name| name.to_string_lossy()),
        "engine": args.backend,
        "follow": args.options.follow,
        "layers": format!("{:?}", args.options.layers).to_lowercase(),
        "threads": args.options.threads,
        "memory_estimate": estimate,
        "cluster": args.options.cluster,
        "matches_expected": wrong.is_empty(),
        "mismatched": wrong,
        "verdict": outcome.verdict,
        "check": outcome.check,
        "distinct": text(&outcome.distinct),
        "generated": text(&outcome.generated),
        "depth": outcome.depth,
        "reachable_bdd_nodes": outcome.reachable_bdd_nodes,
        "layers_run": outcome.iterations.len(),
        "fixture_nodes": problem.fixture_nodes,
        "load_seconds": (loaded - started).as_secs_f64(),
        "fixpoint_seconds": (finished - loaded).as_secs_f64() - outcome.count_seconds,
        "count_seconds": outcome.count_seconds,
        "image_seconds": outcome.image_seconds,
        "check_seconds": outcome.check_seconds,
        "size_seconds": outcome.size_seconds,
        "loaded_rss_kib": loaded_rss,
        "peak_rss_kib": peak_rss_kib(),
        "peak_nodes": stats.peak_nodes,
        "nodes": stats.nodes,
        "gc_runs": stats.gc_runs,
        "exported_layer_nodes": outcome.exported.iter().map(replay::ExportedLayer::len).sum::<usize>(),
    });
    println!("{report}");
    Ok(wrong.is_empty())
}

/// Append the measured result to the parsed capture's original bytes. The
/// node list does not have to be serialized again.
fn record(
    fixture: &Fixture,
    outcome: &Outcome,
    capture: &str,
    output: &Path,
    started: Instant,
) -> Result<(), ReplayError> {
    let mut expected = serde_json::Map::from_iter([
        ("verdict".to_owned(), serde_json::json!(outcome.verdict)),
        ("depth".to_owned(), serde_json::json!(outcome.depth)),
        (
            "iterations".to_owned(),
            serde_json::json!(outcome.iterations),
        ),
    ]);
    for (name, value) in [
        (
            "check",
            outcome.check.as_ref().map(|value| serde_json::json!(value)),
        ),
        (
            "distinct",
            outcome
                .distinct
                .as_ref()
                .map(|value| serde_json::json!(value.to_string())),
        ),
        (
            "generated",
            outcome
                .generated
                .as_ref()
                .map(|value| serde_json::json!(value.to_string())),
        ),
        (
            "reachable_bdd_nodes",
            outcome
                .reachable_bdd_nodes
                .map(|value| serde_json::json!(value)),
        ),
    ] {
        if let Some(value) = value {
            expected.insert(name.to_owned(), value);
        }
    }
    let expected = serde_json::Value::Object(expected);
    let prefix = capture
        .trim_end()
        .strip_suffix('}')
        .ok_or_else(|| ReplayError::Fixture("capture is not a JSON object".to_owned()))?;
    let suffix = format!(",\"expected\":{expected}}}\n");
    let summary = fixture.recording_summary(
        &expected,
        output,
        prefix.len() + suffix.len(),
        started.elapsed().as_secs_f64(),
    )?;
    let io = |error: std::io::Error| ReplayError::Fixture(error.to_string());
    let mut file = std::fs::File::create_new(output).map_err(io)?;
    file.write_all(prefix.as_bytes()).map_err(io)?;
    file.write_all(suffix.as_bytes()).map_err(io)?;
    println!("{summary}");
    Ok(())
}

fn main() -> ExitCode {
    let started = Instant::now();
    let args = match parse_args() {
        Ok(args) => args,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    let outcome = match args.backend.as_str() {
        "native" => run::<NativeManager>(&args, started),
        other => {
            eprintln!("unknown back end {other}");
            return ExitCode::from(2);
        }
    };
    match outcome {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(3)
        }
    }
}
