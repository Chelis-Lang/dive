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
//! Paths need not be UTF-8; a layout, candidate or property name that is
//! not UTF-8 names no definition and gets an inconclusive line, exit 2.

use std::ffi::{OsStr, OsString};
use std::path::PathBuf;
use std::process::ExitCode;

use dive_api::symbolic::{self, NamedInduction, ObligationRequest, Profile, Revision, Row};

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let (status, row) = match parse(&args) {
        Ok(run) => {
            let (status, row) = symbolic::named_induction(&run);
            (status.exit_code(), row)
        }
        Err(Refusal::Name(reason)) => {
            let mut row = Row::new();
            row.insert("result", "inconclusive")
                .insert("reason", reason);
            (2, row)
        }
        Err(Refusal::Usage(message)) => {
            eprintln!("named_induction: error: {message}");
            return ExitCode::from(2);
        }
    };
    match row.dumps() {
        Ok(line) => {
            println!("{line}");
            ExitCode::from(status)
        }
        Err(error) => {
            eprintln!("named_induction: {error}");
            ExitCode::from(3)
        }
    }
}

/// Why [`parse`] runs no proof.
#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    /// `argparse`'s complaint about a command line it refuses.
    Usage(String),
    /// The reason of the inconclusive line for a name that is not UTF-8.
    Name(String),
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

/// `--option=value` split at the first `=`, when the option part is UTF-8
/// and starts with `--`.
#[cfg(unix)]
fn split_inline(word: &OsStr) -> Option<(&str, OsString)> {
    use std::os::unix::ffi::OsStrExt as _;
    let bytes = word.as_bytes();
    let at = bytes.iter().position(|&byte| byte == b'=')?;
    let name = std::str::from_utf8(&bytes[..at]).ok()?;
    name.starts_with("--")
        .then(|| (name, OsStr::from_bytes(&bytes[at + 1..]).to_owned()))
}

/// `--option=value` split at the first `=`, when the word is Unicode and
/// the option part starts with `--`.
#[cfg(not(unix))]
fn split_inline(word: &OsStr) -> Option<(&str, OsString)> {
    let (name, value) = word.to_str()?.split_once('=')?;
    name.starts_with("--")
        .then(|| (name, OsString::from(value)))
}

/// The run `args` asks for.
///
/// # Errors
///
/// [`Refusal::Usage`] for a command line `argparse` refuses, and
/// [`Refusal::Name`] for a layout, candidate or property name that is not
/// UTF-8.
pub fn parse(args: &[OsString]) -> Result<NamedInduction, Refusal> {
    let usage = |message: String| Err(Refusal::Usage(message));
    let mut positional: Vec<&OsString> = Vec::new();
    let mut values: Vec<(&str, OsString)> = Vec::new();
    let mut rebind = false;
    let mut words = args.iter();
    while let Some(word) = words.next() {
        if word == "--rebind" {
            rebind = true;
            continue;
        }
        let (name, inline) = match split_inline(word) {
            Some((name, value)) => (Some(name), Some(value)),
            None => (word.to_str(), None),
        };
        if let Some(&option) = VALUED.iter().find(|&&option| Some(option) == name) {
            let value = match inline {
                Some(value) => value,
                None => match words.next() {
                    Some(value) => value.clone(),
                    None => return usage(format!("argument {option}: expected one argument")),
                },
            };
            values.push((option, value));
        } else if word.as_encoded_bytes().first() == Some(&b'-') && word.len() > 1 {
            return usage(format!(
                "unrecognized arguments: {}",
                word.to_string_lossy()
            ));
        } else {
            positional.push(word);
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
        return usage("argument --verify: not allowed with argument --save".to_owned());
    }
    let required = ["--exporter", "--layout", "--candidate", "--property"];
    let mut missing: Vec<&str> = Vec::new();
    match positional.len() {
        0 => missing.extend(["module", "config"]),
        1 => missing.push("config"),
        2 => {}
        _ => {
            let extra: Vec<_> = positional[2..]
                .iter()
                .map(|word| word.to_string_lossy())
                .collect();
            return usage(format!("unrecognized arguments: {}", extra.join(" ")));
        }
    }
    missing.extend(required.iter().filter(|option| value(option).is_none()));
    if !missing.is_empty() {
        return usage(format!(
            "the following arguments are required: {}",
            missing.join(", ")
        ));
    }
    let name = |option: &str| match value(option).map(OsString::into_string) {
        Some(Ok(name)) => Ok(Some(name)),
        Some(Err(_)) => Err(Refusal::Name(format!("{option} is not UTF-8"))),
        None => Ok(None),
    };
    let mut request = ObligationRequest::new(Revision::new(positional[0], positional[1]));
    request.layout = name("--layout")?;
    request.candidate = name("--candidate")?;
    request.property = name("--property")?;
    request.obligation_cache = value("--obligation-cache").map(PathBuf::from);
    request.profile = profile();
    let mut run = NamedInduction::new(request);
    run.save = save.map(PathBuf::from);
    run.verify = verify.map(PathBuf::from);
    run.rebind = rebind;
    Ok(run)
}

/// The profile `DIVE_COMPAT` names, as the symbolic worker reads it: the
/// default one when it is unset or `dive`, TLC's otherwise.
fn profile() -> Profile {
    if std::env::var("DIVE_COMPAT").is_ok_and(|profile| profile != "dive") {
        Profile::Tlc
    } else {
        Profile::Default
    }
}
