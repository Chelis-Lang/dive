//! Auto wraps the selected strategy's row in the common symbolic report.

use dive_api::symbolic::{self, CheckRequest, Outcome, Status, Strategy};
use serde_json::json;

#[test]
fn auto_symbolic_report() -> Result<(), Box<dyn std::error::Error>> {
    let folder = std::env::temp_dir().join(format!("dive-symbolic-formats-auto-{}", std::process::id()));
    std::fs::create_dir_all(&folder)?;
    let module = folder.join("Flag.tla");
    let config = folder.join("Flag.cfg");
    std::fs::write(
        &module,
        "---- MODULE Flag ----\nVARIABLE flag\nBounds == flag \\in BOOLEAN\nInit == flag = FALSE\nNext == flag' = ~flag\n====",
    )?;
    std::fs::write(&config, "INIT Init NEXT Next INVARIANT Bounds")?;
    let request = CheckRequest::new(module.clone(), config.clone(), Strategy::auto(1));
    let mut rows = Vec::new();
    let outcome = symbolic::check(&request, &mut |row| rows.push(row.dumps()))?;
    std::fs::remove_dir_all(&folder)?;
    assert_eq!(outcome, Outcome::Done(Status::Success));
    assert_eq!(rows.len(), 1);
    let mut row: serde_json::Value = serde_json::from_str(&rows.remove(0)?)?;
    let fields = row.as_object_mut().expect("report object");
    assert!(fields.remove("seconds").is_some_and(|seconds| seconds.is_number()));
    assert_eq!(
        row,
        json!({
            "verdict": "success",
            "distinct": 2,
            "generated": 3,
            "depth": 2,
            "reused": false,
            "reachable_bdd_nodes": 1,
            "invariants": ["Bounds"],
            "left_on_queue": 0,
            "format": "dive-symbolic-report-v1",
            "strategy": "symbolic",
            "module": module,
            "config": config,
        })
    );
    Ok(())
}
