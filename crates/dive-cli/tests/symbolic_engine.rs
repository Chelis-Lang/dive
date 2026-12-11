//! In-process finite checking and ordinary Core routing.

use std::path::{Path, PathBuf};
use std::process::Command;

type Checked = Result<(), Box<dyn std::error::Error>>;

struct Directory(PathBuf);

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The KVS model of the dive-api symbolic tests, with `mutant` applied.
fn kvs(name: &str, mutant: Option<(&str, &str)>) -> std::io::Result<Directory> {
    let folder =
        std::env::temp_dir().join(format!("dive-cli-symbolic-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder)?;
    let fixtures =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../dive-api/tests/fixtures/symbolic-kvs");
    let mut store = std::fs::read_to_string(fixtures.join("KeyValueStore.tla"))?;
    if let Some((from, to)) = mutant {
        store = store.replacen(from, to, 1);
    }
    std::fs::write(folder.join("KeyValueStore.tla"), store)?;
    std::fs::copy(fixtures.join("MCKVS.tla"), folder.join("MCKVS.tla"))?;
    std::fs::copy(fixtures.join("MCKVSTiny.cfg"), folder.join("MCKVS.cfg"))?;
    Ok(Directory(folder))
}

/// Runs the installed command with an empty executable search path.
fn dive(folder: &Path, args: &[&str]) -> std::io::Result<(i32, String, String)> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dive"));
    command
        .current_dir(folder)
        .env_clear()
        .env("PATH", "/nonexistent")
        .arg("check")
        .args(args);
    let output = command.output()?;
    Ok((
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    ))
}

/// The report without what differs between two runs of one check: the
/// seed Core draws, and its timings and memory samples.
fn without_seed(text: &str) -> String {
    if let Ok(mut report) = serde_json::from_str::<serde_json::Value>(text) {
        report["options"]["seed"] = serde_json::Value::Null;
        if let Some(object) = report.as_object_mut() {
            for volatile in ["core", "resources", "elapsed_ms"] {
                object.remove(volatile);
            }
        }
        return report.to_string();
    }
    text.split(", ")
        .map(|part| {
            if part.starts_with("seed ") {
                "seed _"
            } else {
                part
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

const KEEPS_WRITES: (&str, &str) = (
    "/\\ written' = [written EXCEPT ![t] = {}]\n    /\\ missed'",
    "/\\ UNCHANGED written\n    /\\ missed'",
);

/// Core-specific options preserve the user's requested store, format and exit status.
#[test]
fn auto_with_core_options_runs_the_users_core_check() -> Checked {
    for (name, mutant) in [("auto-safe", None), ("auto-bad", Some(KEEPS_WRITES))] {
        let folder = kvs(name, mutant)?;
        for extra in [
            &["--output", "human"][..],
            &["--output", "json", "--store", "fp"][..],
        ] {
            let args = [&["MCKVS.tla", "--workers", "1"][..], extra].concat();
            let plain = dive(&folder.0, &args)?;
            let auto = dive(&folder.0, &[&["--strategy", "auto"][..], &args].concat())?;
            assert_eq!(auto.0, plain.0, "{extra:?}: {}", auto.2);
            assert_eq!(without_seed(&auto.1), without_seed(&plain.1), "{extra:?}");
            assert!(
                auto.2.starts_with("dive: auto selected Core\n"),
                "{}",
                auto.2
            );
            assert!(!auto.1.contains("store exact") && !auto.1.contains("\"store\":\"exact\""));
        }
    }
    Ok(())
}

#[test]
fn symbolic_answers_in_process() -> Checked {
    let folder = kvs("rust", None)?;

    let (status, stdout, stderr) = dive(&folder.0, &["--strategy", "symbolic", "MCKVS.tla"])?;
    assert_eq!(status, 0, "{stderr}");
    assert!(
        stdout.starts_with(
            "{\"verdict\": \"success\", \"distinct\": 96, \"generated\": 481, \"depth\": 12, "
        ),
        "{stdout}"
    );

    // Report the first broken usage rule.
    let (status, stdout, stderr) = dive(
        &folder.0,
        &[
            "--strategy",
            "compiled",
            "--max-orbits",
            "5",
            "--recheck",
            "MCKVS.tla",
            "MCKVS.cfg",
            "MCKVS.tla",
        ],
    )?;
    assert_eq!((status, stdout.as_str()), (2, ""));
    assert_eq!(
        stderr,
        "error: --max-orbits requires occupancy and a positive integer\n"
    );

    // Outputs and checked inputs are separate paths.
    let (status, _, stderr) = dive(
        &folder.0,
        &[
            "--strategy",
            "symbolic",
            "--trace",
            "MCKVS.cfg",
            "MCKVS.tla",
        ],
    )?;
    assert_eq!(status, 2);
    assert_eq!(
        stderr,
        "error: trace, predicate output and checked inputs need separate paths\n"
    );

    // A seed is an ordinary Core option.
    let (status, stdout, stderr) = dive(
        &folder.0,
        &["--strategy", "auto", "--seed", "0", "MCKVS.tla"],
    )?;
    assert_eq!(status, 0, "{stderr}");
    assert!(stderr.starts_with("dive: auto selected Core\n"), "{stderr}");
    assert!(stdout.contains("No error has been found"), "{stdout}");

    Ok(())
}

/// A module SANY rejects gets Core's report from every strategy: its
/// diagnostics and exit 150, never a refusal without them (#1608).
#[test]
fn every_strategy_reports_a_rejected_module_as_core_does() -> Checked {
    let folder = kvs("rejected", Some(("Add(t, k, v) ==", "Add(t, k, v) == ==")))?;
    let (code, plain, _) = dive(&folder.0, &["MCKVS.tla", "--output", "json"])?;
    assert_eq!(code, 150, "{plain}");
    let report: serde_json::Value = serde_json::from_str(&plain)?;
    assert!(
        report["diagnostics"]
            .as_array()
            .is_some_and(|d| !d.is_empty()),
        "{plain}"
    );
    for strategy in [
        &["--strategy", "symbolic"][..],
        &["--strategy", "compiled"],
        &["--strategy", "occupancy"],
        &["--strategy", "finite-induction"],
        &["--strategy", "symbolic-path", "--path-bound", "2"],
        &["--strategy", "auto"],
    ] {
        let json = [&["MCKVS.tla"][..], strategy, &["--output", "json"]].concat();
        let (code, rows, _) = dive(&folder.0, &json)?;
        assert_eq!(code, 150, "{strategy:?}: {rows}");
        assert_eq!(without_seed(&rows), without_seed(&plain), "{strategy:?}");
        let (code, human, stderr) = dive(&folder.0, &[&["MCKVS.tla"][..], strategy].concat())?;
        let human = human + &stderr;
        assert_eq!(code, 150, "{strategy:?}: {human}");
        assert!(human.contains("error[DIVE-"), "{strategy:?}: {human}");
    }
    Ok(())
}
