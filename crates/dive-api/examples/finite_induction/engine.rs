//! Command line of `dive_api::symbolic::finite`: print one report as JSON.

use std::ffi::OsString;
use std::io::Read;
use std::path::Path;

use dive_api::symbolic::finite::FiniteQuestion;
use serde_json::Value;

fn read_json(path: &Path, limit: u64) -> Result<Value, String> {
    let file = std::fs::File::open(path).map_err(|error| error.to_string())?;
    let mut bytes = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > limit {
        return Err("finite predicate file limit".into());
    }
    serde_json::from_slice(&bytes).map_err(|error| error.to_string())
}

fn load(module: &OsString, cfg: &OsString) -> Result<FiniteQuestion, String> {
    FiniteQuestion::load(Path::new(module), Path::new(cfg)).map_err(|error| error.to_string())
}

fn print<T: serde::Serialize, E: ToString>(report: Result<T, E>) -> Result<(), String> {
    let report = report.map_err(|error| error.to_string())?;
    println!(
        "{}",
        serde_json::to_string(&report).map_err(|error| error.to_string())?
    );
    Ok(())
}

fn run(args: &[OsString]) -> Result<(), String> {
    match args {
        [flag, module, cfg] if flag == "--finite-produce" => print(load(module, cfg)?.produce()),
        [flag, module, cfg, candidate]
            if flag == "--finite-check"
                || flag == "--finite-targets"
                || flag == "--finite-freeze" =>
        {
            let question = load(module, cfg)?;
            let table = read_json(Path::new(candidate), 16 << 20)?;
            if flag == "--finite-targets" {
                print(question.targets(&table))
            } else if flag == "--finite-freeze" {
                print(question.freeze(&table))
            } else {
                print(question.check(&table))
            }
        }
        [module, cfg] => print(load(module, cfg)?.cover()),
        [module, cfg, rows] => {
            let question = load(module, cfg)?;
            let rows = read_json(Path::new(rows), 64 << 20)?;
            print(question.cover_rows(&rows))
        }
        _ => Err("expected MODULE.tla MODEL.cfg [PREDICATE_ROWS.json]".into()),
    }
}

pub(super) fn entry(args: &[OsString]) -> Result<(), String> {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(dive_eval::RECOMMENDED_STACK)
            .spawn_scoped(scope, move || run(args))
            .map_err(|error| error.to_string())?
            .join()
            .map_err(|_| "finite induction worker panicked".to_owned())?
    })
}
