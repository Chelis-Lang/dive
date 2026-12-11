//! A simulated trace whose start-up draws pass 2^53 validates: the draws
//! are recorded as `{"int": "<digits>"}`, and the validator reads them back
//! as the hints they are.

use std::process::Command;

use serde_json::Value;

type Result = std::result::Result<(), Box<dyn std::error::Error>>;

struct Directory(std::path::PathBuf);

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_draw_past_2_53_validates() -> Result {
    let folder = Directory(std::env::temp_dir().join(format!(
        "dive-simulate-wide-{}",
        std::process::id()
    )));
    let _ = std::fs::remove_dir_all(&folder.0);
    std::fs::create_dir_all(&folder.0)?;
    std::fs::write(
        folder.0.join("B.tla"),
        "---- MODULE B ----\nEXTENDS Naturals, TLC\nVARIABLE x\n\
         C == RandomElement((2^60)..(2^60 + 2^40))\n\
         Init == x = 0\nNext == x' = C % 1000003\n====\n",
    )?;
    std::fs::write(folder.0.join("B.cfg"), "INIT Init\nNEXT Next\n")?;
    let output = Command::new(env!("CARGO_BIN_EXE_dive"))
        .args([
            "simulate", "B.tla", "--traces", "1", "--depth", "2", "--seed", "7", "--output",
            "json",
        ])
        .current_dir(&folder.0)
        .env("DIVE_COMPAT", "dive")
        .output()?;
    assert!(output.status.success(), "{output:?}");
    let report: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(
        report["traces"][0]["validation"]["result"], "valid",
        "{report}"
    );
    Ok(())
}
