//! Named induction with `scripts/symbolic/check_named_induction.py`'s
//! command line, over the Rust engine.
//!
//! ```text
//! named_induction MODULE CONFIG --exporter PATH --layout NAME --candidate NAME
//!     --property NAME [--save PATH | --verify PATH] [--obligation-cache PATH] [--rebind]
//! ```
//!
//! Checks the candidate for induction against the bound `Next` and prints
//! the same JSON line and exit status as `check_named_induction.py`:
//! `{"result": "proved", ...}` and 0, or `{"result": "inconclusive",
//! "reason": ...}` and 2. `--save` publishes the certificate; `--verify`
//! requires the proof to reproduce a saved one for the same source and
//! configuration bytes. With `--obligation-cache` and a proof key
//! (`DIVE_SYMBOLIC_PROOF_KEY`) the discharged obligations are kept in an
//! authenticated cache.
//!
//! A test seam, not shipped. The engine exports the module itself, so
//! `--exporter` is required, as Python requires it, and not used. A
//! command line Python's `argparse` refuses is refused with exit status 2.

use std::path::PathBuf;
use std::process::ExitCode;

use dive_api::symbolic::{self, NamedInduction, ObligationRequest, Revision};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match parse(&args) {
        Ok(run) => {
            let (status, row) = symbolic::named_induction(&run);
            match row.dumps() {
                Ok(line) => {
                    println!("{line}");
                    ExitCode::from(status.exit_code())
                }
                Err(error) => {
                    eprintln!("named_induction: {error}");
                    ExitCode::from(3)
                }
            }
        }
        Err(message) => {
            eprintln!("named_induction: error: {message}");
            ExitCode::from(2)
        }
    }
}

/// The options `check_named_induction.py` takes a value for.
const VALUED: [&str; 7] = [
    "--exporter",
    "--layout",
    "--candidate",
    "--property",
    "--save",
    "--verify",
    "--obligation-cache",
];

/// The run `args` asks for.
///
/// # Errors
///
/// `argparse`'s complaint about a command line it refuses.
pub fn parse(args: &[String]) -> Result<NamedInduction, String> {
    let mut positional = Vec::new();
    let mut values: Vec<(&str, String)> = Vec::new();
    let mut rebind = false;
    let mut words = args.iter();
    while let Some(word) = words.next() {
        if word == "--rebind" {
            rebind = true;
            continue;
        }
        let (name, inline) = match word.split_once('=') {
            Some((name, value)) if name.starts_with("--") => (name, Some(value.to_owned())),
            _ => (word.as_str(), None),
        };
        if let Some(&option) = VALUED.iter().find(|&&option| option == name) {
            let value = match inline {
                Some(value) => value,
                None => words
                    .next()
                    .cloned()
                    .ok_or_else(|| format!("argument {option}: expected one argument"))?,
            };
            values.push((option, value));
        } else if word.starts_with('-') && word.len() > 1 {
            return Err(format!("unrecognized arguments: {word}"));
        } else {
            positional.push(word.clone());
        }
    }
    let value = |option: &str| {
        values
            .iter()
            .rev()
            .find(|(name, _)| *name == option)
            .map(|(_, value)| value.clone())
    };
    let (save, verify) = (value("--save"), value("--verify"));
    if save.is_some() && verify.is_some() {
        return Err("argument --verify: not allowed with argument --save".to_owned());
    }
    let required = ["--exporter", "--layout", "--candidate", "--property"];
    let mut missing: Vec<&str> = Vec::new();
    match positional.len() {
        0 => missing.extend(["module", "config"]),
        1 => missing.push("config"),
        2 => {}
        _ => {
            return Err(format!(
                "unrecognized arguments: {}",
                positional[2..].join(" ")
            ));
        }
    }
    missing.extend(required.iter().filter(|option| value(option).is_none()));
    if !missing.is_empty() {
        return Err(format!(
            "the following arguments are required: {}",
            missing.join(", ")
        ));
    }
    let mut request = ObligationRequest::new(Revision::new(&positional[0], &positional[1]));
    request.layout = value("--layout");
    request.candidate = value("--candidate");
    request.property = value("--property");
    request.obligation_cache = value("--obligation-cache").map(PathBuf::from);
    let mut run = NamedInduction::new(request);
    run.save = save.map(PathBuf::from);
    run.verify = verify.map(PathBuf::from);
    run.rebind = rebind;
    Ok(run)
}
