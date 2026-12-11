//! Functions on `1..n` and operator arguments in the symbolic core
//! evaluator.
//!
//! A filter over `[1..n -> S]` is the set of tuples it names, a function on
//! `1..n` built in a set map is its tuple, and `LET` operators and operator
//! arguments close over the frame they are created in. A three-house riddle
//! in the shape of `EinsteinRiddle` (its `Permutation` and `FunAsSeq`) has
//! Core's counts when its clues have no solution and is replayed at Core's
//! depth when they have one. Its layout bound is a filter, whose rejected
//! candidates are not members. The Python engine
//! (`scripts/symbolic/engine.py`) reads them the same way.

use std::path::{Path, PathBuf};

use dive_api::symbolic::{
    self, CheckRequest, Outcome, PathReceipt, ProofKey, Row, Status, Strategy,
};
use dive_symbolic::Json;

type Checked = Result<(), Box<dyn std::error::Error>>;

struct Directory(PathBuf);

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The riddle whose last clue is that the first house does not keep `clue`.
fn module(clue: &str) -> String {
    format!(
        "---- MODULE Riddle ----
EXTENDS Naturals
House == 1..3
MkSeq(N, F(_)) == [i \\in 1..N |-> F(i)]
AsSeq(fn, n) == LET elem(i) == fn[i] IN MkSeq(n, elem)
Permutation(S) == {{
  AsSeq(p, 3) : p \\in {{
    p \\in [House -> S] :
      /\\ p[2] \\in S \\ {{p[1]}}
      /\\ p[3] \\in S \\ {{p[1], p[2]}}
    }}
  }}
COLORS == Permutation({{\"red\", \"green\", \"blue\"}})
PETS == Permutation({{\"cat\", \"dog\", \"fish\"}})
VARIABLES color, pet
GREEN == {{c \\in COLORS : c[1] = \"green\"}}
TypeOK == color \\in GREEN /\\ pet \\in PETS
Init == color \\in GREEN /\\ pet \\in PETS
Next == UNCHANGED <<color, pet>>
Solution ==
  /\\ \\E i \\in House : color[i] = \"red\" /\\ pet[i] = \"fish\"
  /\\ \\E i \\in 1..2 : pet[i] = \"cat\" /\\ color[i + 1] = \"blue\"
  /\\ pet[1] /= \"{clue}\"
FindSolution == ~Solution
====
"
    )
}

const CONFIG: &str = "INIT Init\nNEXT Next\nINVARIANT TypeOK\nINVARIANT FindSolution\n\
                      CHECK_DEADLOCK FALSE\n";

fn folder(name: &str) -> std::io::Result<Directory> {
    let path = std::env::temp_dir().join(format!(
        "dive-symbolic-functions-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path)?;
    Ok(Directory(path))
}

fn write(dir: &Path, clue: &str) -> std::io::Result<()> {
    std::fs::write(dir.join("Riddle.tla"), module(clue))?;
    std::fs::write(dir.join("Riddle.cfg"), CONFIG)
}

fn symbolic(dir: &Path, strategy: Strategy) -> Result<(Status, Row), Box<dyn std::error::Error>> {
    let mut request = CheckRequest::new(dir.join("Riddle.tla"), dir.join("Riddle.cfg"), strategy);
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
        file: dir.join("Riddle.tla"),
        config: Some(dir.join("Riddle.cfg")),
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

/// The only solution keeps the cat in the first house: no assignment meets
/// every clue.
#[test]
fn an_unsolvable_riddle_has_cores_counts() -> Checked {
    let dir = folder("unsolvable")?;
    write(&dir.0, "cat")?;
    let core = core(&dir.0)?;
    assert_eq!(core["verdict"], "success", "{core}");
    let (status, row) = symbolic(&dir.0, Strategy::Symbolic)?;
    assert_eq!(status, Status::Success, "{row:?}");
    for key in ["distinct", "generated", "depth"] {
        assert_eq!(field(&row, key)?, &number(&core, key)?, "{key}");
    }
    Ok(())
}

/// The solution violates `FindSolution` in an initial state.
#[test]
fn a_solvable_riddle_is_replayed_at_cores_depth() -> Checked {
    let dir = folder("solvable")?;
    write(&dir.0, "dog")?;
    let core = core(&dir.0)?;
    assert_eq!(core["verdict"], "invariant-violation", "{core}");
    let length = core["counterexample"]["trace"]["states"]
        .as_array()
        .ok_or_else(|| format!("no trace in {core}"))?
        .len();
    assert_eq!(length, 1, "{core}");
    let path = Strategy::symbolic_path(vec![2], None, PathReceipt::default());
    for (strategy, key, expected) in [
        (Strategy::Symbolic, "depth", length),
        (path, "path_depth", length - 1),
    ] {
        let (status, row) = symbolic(&dir.0, strategy)?;
        assert_eq!(status, Status::Violation, "{row:?}");
        assert_eq!(field(&row, "trace_validated")?, &Json::from(true));
        assert_eq!(field(&row, key)?, &Json::from(expected), "{key}");
    }
    Ok(())
}
