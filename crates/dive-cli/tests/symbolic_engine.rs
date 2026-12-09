//! `dive check --strategy ...`: the fallback to Core without a worker
//! (#1412) and the in-process Rust engine (`DIVE_SYMBOLIC_ENGINE=rust`).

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

/// Runs `dive check ARGS` in `folder` with `environment`: its exit status,
/// standard output and standard error.
fn dive(
    folder: &Path,
    args: &[&str],
    environment: &[(&str, &str)],
) -> std::io::Result<(i32, String, String)> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dive"));
    command.current_dir(folder).arg("check").args(args);
    for key in [
        "DIVE_SYMBOLIC_ENGINE",
        "DIVE_COMPAT",
        "DIVE_ENGINE",
        "DIVE_CORE_OPT",
    ] {
        command.env_remove(key);
    }
    command.envs(environment.iter().copied());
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

/// With no worker installed (a test build has none), `--strategy auto`
/// runs exactly the Core check the user asked for: same store, same output,
/// same exit status.
#[test]
fn auto_without_a_worker_runs_the_users_core_check() -> Checked {
    for (name, mutant) in [("auto-safe", None), ("auto-bad", Some(KEEPS_WRITES))] {
        let folder = kvs(name, mutant)?;
        for extra in [&[][..], &["--output", "json"][..], &["--workers", "1"][..]] {
            let plain = dive(&folder.0, &[&["MCKVS.tla"][..], extra].concat(), &[])?;
            let auto = dive(
                &folder.0,
                &[&["--strategy", "auto", "MCKVS.tla"][..], extra].concat(),
                &[],
            )?;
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
fn the_rust_engine_answers_in_process() -> Checked {
    let folder = kvs("rust", None)?;
    let rust = [("DIVE_SYMBOLIC_ENGINE", "rust")];

    let (status, stdout, stderr) =
        dive(&folder.0, &["--strategy", "symbolic", "MCKVS.tla"], &rust)?;
    assert_eq!(status, 0, "{stderr}");
    assert!(
        stdout.starts_with(
            "{\"verdict\": \"success\", \"distinct\": 96, \"generated\": 481, \"depth\": 12, "
        ),
        "{stdout}"
    );

    // The worker's rule table, first broken rule first.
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
        &rust,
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
        &rust,
    )?;
    assert_eq!(status, 2);
    assert_eq!(
        stderr,
        "error: trace, predicate output and checked inputs need separate paths\n"
    );

    // A request auto does not take goes to Core, as with the worker.
    let (status, stdout, stderr) = dive(
        &folder.0,
        &["--strategy", "auto", "--seed", "0", "MCKVS.tla"],
        &rust,
    )?;
    assert_eq!(status, 0, "{stderr}");
    assert!(stderr.starts_with("dive: auto selected Core\n"), "{stderr}");
    assert!(stdout.contains("No error has been found"), "{stdout}");

    let (status, _, stderr) = dive(
        &folder.0,
        &["--strategy", "symbolic", "MCKVS.tla"],
        &[("DIVE_SYMBOLIC_ENGINE", "java")],
    )?;
    assert_eq!(
        (status, stderr.as_str()),
        (2, "error: DIVE_SYMBOLIC_ENGINE expects rust or python\n")
    );
    Ok(())
}
