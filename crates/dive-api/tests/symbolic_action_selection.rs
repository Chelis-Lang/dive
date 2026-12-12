//! `IF` and `CASE` whose arms are actions (#1592).
//!
//! TLC and Core evaluate the conditions in each state and walk only the
//! first arm whose condition holds. The symbolic route walks each arm under
//! its condition and the negation of the earlier ones, and its counts agree
//! with Core's. A `CASE` without `OTHER` that can fall through is refused by
//! name. The Python engine (`scripts/symbolic/engine.py`) walks them the
//! same way.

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

/// A counter and a set of the values it has passed, with `next` as the
/// action.
fn module(next: &str) -> String {
    format!(
        "---- MODULE Select ----
EXTENDS Naturals
VARIABLES count, seen
TypeOK == count \\in 0..2 /\\ seen \\subseteq 0..2
Init == count = 0 /\\ seen = {{}}
Next == {next}
Small == count < 2
====
"
    )
}

const CONFIG: &str = "INIT Init\nNEXT Next\nINVARIANT TypeOK\n";

/// `IF`, `IF` with several witnesses in an arm, nested `IF`, `CASE` with
/// overlapping conditions and `OTHER`, an exhaustive `CASE` without
/// `OTHER`, and a condition read after an assignment.
const SELECTIONS: &[&str] = &[
    "IF count < 2 THEN count' = (count + 1) % 3 /\\ seen' = seen \\cup {1}
        ELSE count' = 0 /\\ seen' = {}",
    "IF count = 0 THEN (count' = 1 \\/ count' = 2) /\\ seen' = seen
        ELSE count' = 0 /\\ seen' = seen \\cup {1}",
    "IF count = 0 THEN count' = 1 /\\ seen' = seen
        ELSE IF count = 1 THEN count' = 2 /\\ seen' = {1}
        ELSE count' = 0 /\\ seen' = seen \\cup {2}",
    "CASE count = 0 -> count' = 1 /\\ seen' = seen
        [] count < 2 -> count' = 2 /\\ seen' = seen \\cup {1}
        [] OTHER -> \\E c \\in 0..1 : count' = c /\\ seen' = {}",
    "CASE count = 0 -> count' = 2 /\\ seen' = {0}
        [] count = 1 -> count' = 0 /\\ seen' = seen
        [] count = 2 -> count' = 1 /\\ seen' = seen \\cup {2}",
    "count' = (count + 1) % 3 /\\ IF count' = 0 THEN seen' = {} ELSE seen' = seen \\cup {1}",
];

fn folder(name: &str) -> std::io::Result<Directory> {
    let path = std::env::temp_dir().join(format!(
        "dive-symbolic-action-selection-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path)?;
    Ok(Directory(path))
}

fn write(dir: &Path, next: &str, config: &str) -> std::io::Result<()> {
    std::fs::write(dir.join("Select.tla"), module(next))?;
    std::fs::write(dir.join("Select.cfg"), config)
}

fn symbolic(dir: &Path) -> Result<(Status, Row), Box<dyn std::error::Error>> {
    let mut request = CheckRequest::new(
        dir.join("Select.tla"),
        dir.join("Select.cfg"),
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
        file: dir.join("Select.tla"),
        config: Some(dir.join("Select.cfg")),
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
fn action_selections_agree_with_core() -> Checked {
    let dir = folder("success")?;
    for next in SELECTIONS {
        write(&dir.0, next, CONFIG)?;
        let core = core(&dir.0)?;
        assert_eq!(core["verdict"], "success", "{next}: {core}");
        let (status, row) = symbolic(&dir.0)?;
        assert_eq!(status, Status::Success, "{next}: {row:?}");
        for key in ["distinct", "generated", "depth"] {
            assert_eq!(field(&row, key)?, &number(&core, key)?, "{next}: {key}");
        }
    }
    Ok(())
}

/// A literal `FALSE` arm takes no step, also when the `IF` or `CASE` is
/// the whole of `Next`.
#[test]
fn false_arms_take_no_step() -> Checked {
    let dir = folder("false-arm")?;
    let config = format!("{CONFIG}CHECK_DEADLOCK FALSE\n");
    for next in [
        "IF count < 2 THEN count' = (count + 1) % 3 /\\ seen' = seen ELSE FALSE",
        "IF count = 2 THEN FALSE ELSE count' = (count + 1) % 3 /\\ seen' = {1}",
        "CASE count = 0 -> count' = 1 /\\ seen' = seen
            [] count = 1 -> count' = 2 /\\ seen' = {2}
            [] OTHER -> FALSE",
    ] {
        write(&dir.0, next, &config)?;
        let core = core(&dir.0)?;
        assert_eq!(core["verdict"], "success", "{next}: {core}");
        let (status, row) = symbolic(&dir.0)?;
        assert_eq!(status, Status::Success, "{next}: {row:?}");
        for key in ["distinct", "generated", "depth"] {
            assert_eq!(field(&row, key)?, &number(&core, key)?, "{next}: {key}");
        }
    }
    Ok(())
}

#[test]
fn action_selection_violations_replay_at_cores_depth() -> Checked {
    let dir = folder("violation")?;
    let config = CONFIG.replace("INVARIANT TypeOK", "INVARIANT TypeOK\nINVARIANT Small");
    for next in [SELECTIONS[0], SELECTIONS[3]] {
        write(&dir.0, next, &config)?;
        let core = core(&dir.0)?;
        assert_eq!(core["verdict"], "invariant-violation", "{next}: {core}");
        let (status, row) = symbolic(&dir.0)?;
        assert_eq!(status, Status::Violation, "{next}: {row:?}");
        assert_eq!(field(&row, "trace_validated")?, &Json::from(true), "{next}");
        assert_eq!(field(&row, "depth")?, &number(&core, "depth")?, "{next}");
    }
    Ok(())
}

/// At `count = 2` no condition holds: Core reports the evaluation error,
/// and the symbolic route refuses by name.
#[test]
fn a_case_that_can_fall_through_is_refused() -> Checked {
    let dir = folder("refused")?;
    write(
        &dir.0,
        "CASE count = 0 -> count' = 1 /\\ seen' = seen
            [] count = 1 -> count' = 2 /\\ seen' = seen",
        CONFIG,
    )?;
    let core = core(&dir.0)?;
    assert_ne!(core["verdict"], "success", "{core}");
    let (status, row) = symbolic(&dir.0)?;
    assert_eq!(status, Status::Unsupported, "{row:?}");
    assert_eq!(
        field(&row, "reason")?,
        &Json::from("CASE with no conditions true")
    );
    Ok(())
}
