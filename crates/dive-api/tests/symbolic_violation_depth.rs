//! The `depth` of a symbolic violation row is the length of its
//! counterexample. TLC and Core count only states inside `CONSTRAINT` in
//! their depth, so when the violating state lies outside it they report one
//! less (D-030, #1617).

use std::path::PathBuf;

use dive_api::symbolic::{self, CheckRequest, Json, Outcome, ProofKey, Status, Strategy};

type Checked = Result<(), Box<dyn std::error::Error>>;

const MODULE: &str = r"---- MODULE Out ----
EXTENDS Naturals
VARIABLE x
TypeInvariant == x \in 0..5
Init == x = 0
Next == x' = (x + 1) % 6
C == x < 3
Inv == x # 3
====
";

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_violation_outside_the_constraint_has_the_counterexample_length() -> Checked {
    let folder =
        Folder(std::env::temp_dir().join(format!("dive-violation-depth-{}", std::process::id())));
    std::fs::create_dir_all(&folder.0)?;
    let module = folder.0.join("Out.tla");
    std::fs::write(&module, MODULE)?;
    for (cfg, core_depth) in [("CONSTRAINT C\n", 3), ("", 4)] {
        let config = folder.0.join("Out.cfg");
        std::fs::write(
            &config,
            format!("INIT Init\nNEXT Next\n{cfg}INVARIANT TypeInvariant\nINVARIANT Inv\n"),
        )?;
        for compat_tlc in [false, true] {
            let core = dive_api::check_file(&dive_api::CheckRequest {
                file: module.clone(),
                compat_tlc,
                seed: Some(0),
                fp: Some(0),
                workers: Some(1),
                ..dive_api::CheckRequest::default()
            })?
            .to_json();
            assert_eq!(core["verdict"], "invariant-violation", "{core}");
            assert_eq!(core["statistics"]["depth"], core_depth, "{cfg:?}: {core}");
            assert_eq!(core["counterexample"]["length"], 4, "{core}");
        }
        let mut request = CheckRequest::new(module.clone(), config, Strategy::Symbolic);
        request.proof_key = ProofKey::None;
        let mut rows = Vec::new();
        let outcome = symbolic::check(&request, &mut |row| rows.push(row.clone()))?;
        assert_eq!(outcome, Outcome::Done(Status::Violation));
        let row = rows.pop().ok_or("no row")?;
        assert_eq!(row.get("depth"), Some(&Json::from(4_u64)), "{cfg:?}");
        let states = match row.get("trace").and_then(|trace| trace.get("states")) {
            Some(Json::Array(states)) => states.len(),
            _ => 0,
        };
        assert_eq!(states, 4, "{cfg:?}");
    }
    Ok(())
}
