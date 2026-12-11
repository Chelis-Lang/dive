//! `x \in [S -> T]` in `Init` (#1625).
//!
//! TLC and Core start from every function of the set. The symbolic route
//! enumerates them, one witness each, and its counts agree with Core's; a
//! codomain that is not a set of scalars is refused by name. The Python
//! engine (`scripts/symbolic/engine.py`) enumerates them the same way.

use std::path::{Path, PathBuf};

use dive_api::symbolic::{self, CheckRequest, Outcome, ProofKey, Row, Status, Strategy};
use dive_symbolic::Json;

type Checked = Result<(), Box<dyn std::error::Error>>;

struct Directory(PathBuf);

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A function `c` over three nodes and a counter `n`, with `init` as the
/// initial predicate.
fn module(init: &str) -> String {
    format!(
        "---- MODULE Ring ----
EXTENDS Naturals
VARIABLES c, n
Node == 0..2
TypeOK == c \\in [Node -> 0..1] /\\ n \\in 0..3
Init == {init}
Next == /\\ n < 3
        /\\ \\E i \\in Node : c' = [c EXCEPT ![i] = 1 - c[i]]
        /\\ n' = (n + 1) % 4
Small == n < 2
====
"
    )
}

const CONFIG: &str = "INIT Init\nNEXT Next\nINVARIANT TypeOK\nCHECK_DEADLOCK FALSE\n";

/// The function set before and after another assignment, with a smaller
/// codomain, under a later guard, and inside `\E`.
const INITS: &[&str] = &[
    "c \\in [Node -> 0..1] /\\ n = 0",
    "n = 0 /\\ c \\in [Node -> {1}]",
    "/\\ n = 0
        /\\ c \\in [Node -> {0, 1}]
        /\\ c[0] = 0",
    "\\E m \\in 0..1 : n = m /\\ c \\in [Node -> 0..1]",
];

fn folder(name: &str) -> std::io::Result<Directory> {
    let path = std::env::temp_dir().join(format!(
        "dive-symbolic-init-functions-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path)?;
    Ok(Directory(path))
}

fn write(dir: &Path, source: &str, config: &str) -> std::io::Result<()> {
    std::fs::write(dir.join("Ring.tla"), source)?;
    std::fs::write(dir.join("Ring.cfg"), config)
}

fn symbolic(dir: &Path) -> Result<(Status, Row), Box<dyn std::error::Error>> {
    let mut request = CheckRequest::new(
        dir.join("Ring.tla"),
        dir.join("Ring.cfg"),
        Strategy::Symbolic,
    );
    request.proof_key = ProofKey::None;
    request.type_invariant = Some("TypeOK".to_owned());
    let mut rows = Vec::new();
    let outcome = symbolic::check(&request, &mut |row| rows.push(row.clone()))?;
    let Outcome::Done(status) = outcome else {
        return Err(format!("no rows: {outcome:?}").into());
    };
    Ok((status, rows.pop().ok_or("no row")?))
}

/// Core's report on the same files, at one worker.
fn core(dir: &Path) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let request = dive_api::CheckRequest {
        file: dir.join("Ring.tla"),
        config: Some(dir.join("Ring.cfg")),
        workers: Some(1),
        ..dive_api::CheckRequest::default()
    };
    Ok(dive_api::check_file(&request)?.to_json())
}

fn field<'a>(row: &'a Row, key: &str) -> Result<&'a Json, String> {
    row.get(key).ok_or_else(|| format!("no {key} in {row:?}"))
}

fn number(report: &serde_json::Value, key: &str) -> Result<Json, String> {
    report["statistics"][key]
        .as_u64()
        .map(Json::from)
        .ok_or_else(|| format!("no {key} in {report}"))
}

#[test]
fn initial_function_sets_agree_with_core() -> Checked {
    let dir = folder("success")?;
    for init in INITS {
        write(&dir.0, &module(init), CONFIG)?;
        let core = core(&dir.0)?;
        assert_eq!(core["verdict"], "success", "{init}: {core}");
        let (status, row) = symbolic(&dir.0)?;
        assert_eq!(status, Status::Success, "{init}: {row:?}");
        for key in ["distinct", "generated", "depth"] {
            assert_eq!(field(&row, key)?, &number(&core, key)?, "{init}: {key}");
        }
    }
    Ok(())
}

#[test]
fn initial_function_set_violations_replay_at_cores_depth() -> Checked {
    let dir = folder("violation")?;
    let config = CONFIG.replace("INVARIANT TypeOK", "INVARIANT TypeOK\nINVARIANT Small");
    write(&dir.0, &module(INITS[0]), &config)?;
    let core = core(&dir.0)?;
    assert_eq!(core["verdict"], "invariant-violation", "{core}");
    let (status, row) = symbolic(&dir.0)?;
    assert_eq!(status, Status::Violation, "{row:?}");
    assert_eq!(field(&row, "trace_validated")?, &Json::from(true));
    assert_eq!(field(&row, "depth")?, &number(&core, "depth")?);
    Ok(())
}

/// A codomain of sets: Core checks it, and the symbolic route refuses by
/// name.
#[test]
fn a_function_set_of_sets_in_init_is_refused() -> Checked {
    let dir = folder("refused")?;
    let source = module("c \\in [Node -> 0..1] /\\ n = 0")
        .replace("VARIABLES c, n", "VARIABLES c, n, s")
        .replace(
            "TypeOK == c",
            "TypeOK == s \\in [Node -> SUBSET {1, 2}] /\\ c",
        )
        .replace(
            "Init == c \\in [Node -> 0..1] /\\ n = 0",
            "Init == c \\in [Node -> 0..1] /\\ n = 0 /\\ s \\in [Node -> SUBSET {1, 2}]",
        )
        .replace(
            "/\\ n' = (n + 1) % 4",
            "/\\ n' = (n + 1) % 4 /\\ UNCHANGED s",
        );
    write(&dir.0, &source, CONFIG)?;
    let core = core(&dir.0)?;
    assert_eq!(core["verdict"], "success", "{core}");
    let (status, row) = symbolic(&dir.0)?;
    assert_eq!(status, Status::Unsupported, "{row:?}");
    assert_eq!(
        field(&row, "reason")?,
        &Json::from("Init choice over a function set with a non-atomic codomain")
    );
    Ok(())
}
