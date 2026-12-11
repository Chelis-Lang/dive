//! Export bound finite safety roles for the optional symbolic checker.
//!
//! Build this helper and the validator from the same checkout as
//! `scripts/symbolic/check.py`. Its output is the JSON form of
//! `dive_api::symbolic::SymbolicInput`, a private interchange format.

use std::{env, path::Path};

#[path = "finite_induction/engine.rs"]
mod finite_induction;

use dive_api::symbolic::{InputFormat, Profile, export_file};

fn main() -> Result<(), String> {
    let args = env::args_os().skip(1).collect::<Vec<_>>();
    if matches!(
        args.first().and_then(|arg| arg.to_str()),
        Some("--finite-produce" | "--finite-check" | "--finite-targets" | "--finite-freeze")
    ) {
        return finite_induction::entry(&args);
    }
    let (module, cfg, format) = match args.as_slice() {
        [module, cfg] => (module, cfg, InputFormat::Safety),
        [flag, module, cfg] if flag == "--orbit-proof" => (module, cfg, InputFormat::OrbitProof),
        _ => return Err("expected [--orbit-proof] MODULE.tla MODEL.cfg".into()),
    };
    let input = export_file(Path::new(module), Path::new(cfg), format, profile())
        .map_err(|error| error.to_string())?;
    println!(
        "{}",
        serde_json::to_string(&input).map_err(|error| error.to_string())?
    );
    Ok(())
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
