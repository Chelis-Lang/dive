//! CLI controls for the in-process automatic strategy.

use std::fs;
use std::io;
use std::path::PathBuf;
use std::process::{Command, Output};

struct Model(PathBuf);

impl Model {
    fn new(test: &str, module: &str, cfg: &str) -> io::Result<Self> {
        let folder = std::env::temp_dir().join(format!(
            "dive-auto-{test}-{}",
            std::process::id()
        ));
        fs::create_dir_all(&folder)?;
        let model = Self(folder);
        fs::write(model.0.join("Auto.tla"), module)?;
        fs::write(model.0.join("Auto.cfg"), cfg)?;
        Ok(model)
    }

    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_dive"));
        command
            .current_dir(&self.0)
            .env_clear()
            .env("DIVE_SYMBOLIC_ENGINE", "rust")
            .arg("check")
            .arg("Auto.tla");
        command
    }

    fn check(&self, args: &[&str]) -> io::Result<Output> {
        self.command().args(args).output()
    }
}

impl Drop for Model {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const FLAG: &str = r"---- MODULE Auto ----
VARIABLE flag
Bounds == flag \in BOOLEAN
Init == flag = FALSE
Next == flag' = ~flag \/ UNCHANGED flag
RecurringOff == []<>(flag = FALSE)
====";

#[test]
fn core_keeps_human_output_and_the_fingerprint_store() -> io::Result<()> {
    let model = Model::new("ordinary", FLAG, "INIT Init NEXT Next INVARIANT Bounds")?;
    for options in [&["--output", "human"][..], &["--store", "fp"][..]] {
        let args = [&["--seed", "0", "--workers", "1"][..], options].concat();
        let plain = model.check(&args)?;
        let auto = model.check(&[args.as_slice(), &["--strategy", "auto"]].concat())?;
        assert!(plain.status.success(), "{plain:?}");
        assert_eq!(auto.status, plain.status);
        assert_eq!(auto.stdout, plain.stdout);
        assert!(auto.stderr.starts_with(b"dive: auto selected Core\n"));
    }
    Ok(())
}

#[test]
fn auto_stamps_the_temporal_core_counterexample() -> Result<(), Box<dyn std::error::Error>> {
    let model = Model::new(
        "temporal",
        FLAG,
        "INIT Init NEXT Next INVARIANT Bounds PROPERTY RecurringOff",
    )?;
    let result = model.check(&["--strategy", "auto", "--output", "json"])?;
    assert_eq!(result.status.code(), Some(13), "{result:?}");
    let row: serde_json::Value = serde_json::from_slice(&result.stdout)?;
    assert_eq!(row["verdict"], "liveness-violation");
    assert_eq!(row["counterexample"]["validation"], "valid");
    assert!(row["counterexample"]["trace"].is_object());
    Ok(())
}

#[cfg(unix)]
#[test]
fn auto_core_fallback_keeps_the_normal_signal_exit() -> io::Result<()> {
    use std::io::{BufRead as _, BufReader};
    use std::os::unix::process::ExitStatusExt as _;
    use std::process::Stdio;

    let model = Model::new(
        "interrupt",
        "---- MODULE Auto ----\nEXTENDS Naturals\nVARIABLE x\nInit == x = 0\nNext == x' = x + 1\n====",
        "INIT Init NEXT Next",
    )?;
    let mut child = model
        .command()
        .args([
            "--strategy",
            "auto",
            "--output",
            "json",
            "--workers",
            "1",
            "--max-memory",
            "none",
            "--time-limit",
            "10s",
        ])
        .stderr(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()?;
    let Some(stderr) = child.stderr.take() else {
        let _ = child.kill();
        return Err(io::Error::other("missing stderr pipe"));
    };
    let mut line = String::new();
    let read = BufReader::new(stderr).read_line(&mut line);
    let signalled = Command::new("kill")
        .args(["-TERM", &child.id().to_string()])
        .status();
    let status = child.wait()?;
    read?;
    assert!(line.starts_with("dive: auto selected Core ("), "{line}");
    assert!(signalled?.success(), "{status}");
    assert_eq!(status.signal(), Some(signal_hook::consts::SIGTERM), "{status}");
    Ok(())
}
