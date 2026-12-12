//! Temporal properties under a `VIEW` on Core (issue #1695): checked on the
//! quotient when every class is certified, refused by name otherwise.
#![allow(clippy::expect_used, reason = "test fixtures")]

use std::path::PathBuf;

use dive_api::{CheckRequest, check_file};
use serde_json::Value;

struct Spec {
    dir: PathBuf,
    file: PathBuf,
}

impl Drop for Spec {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn spec(tag: &str, module: &str, cfg: &str) -> Spec {
    let dir = std::env::temp_dir().join(format!("dive-view-liveness-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let file = dir.join("ViewLive.tla");
    std::fs::write(&file, module).expect("module");
    std::fs::write(dir.join("ViewLive.cfg"), cfg).expect("cfg");
    Spec { dir, file }
}

fn run(s: &Spec, compat_tlc: bool, workers: usize) -> Value {
    let req = CheckRequest {
        config: Some(s.file.with_extension("cfg")),
        file: s.file.clone(),
        compat_tlc,
        workers: Some(workers),
        seed: Some(0),
        ..CheckRequest::default()
    };
    check_file(&req).expect("check runs").to_json()
}

const MODULE: &str = "---- MODULE ViewLive ----
EXTENDS Integers
VARIABLES x, h
vars == <<x, h>>
Init == x = 0 /\\ h = 0
Next == x' = 1 - x /\\ h' = h + 1
Copy == x' = h /\\ h' = 1 - h
Spec == Init /\\ [][Next]_vars /\\ WF_vars(Next)
CopySpec == x = 0 /\\ h = 1 /\\ [][Copy]_vars
View == x
Toggles == []<>(x = 1)
Never == []<>(x = 2)
Grows == <>(h > 3)
====
";

#[test]
fn a_property_of_the_kept_data_holds_on_the_certified_quotient() {
    // The concrete graph is infinite (h grows); the quotient has two classes.
    let s = spec(
        "holds",
        MODULE,
        "SPECIFICATION Spec\nVIEW View\nPROPERTY Toggles\n",
    );
    for compat_tlc in [false, true] {
        for workers in [1, 4] {
            let d = run(&s, compat_tlc, workers);
            assert_eq!(d["verdict"], "success", "{d}");
            assert_eq!(d["statistics"]["distinct"], 2, "{d}");
        }
    }
}

#[test]
fn a_property_of_dropped_data_is_refused_by_name() {
    let s = spec("dropped", MODULE, "SPECIFICATION Spec\nVIEW View\nPROPERTY Grows\n");
    let d = run(&s, false, 1);
    let text = d.to_string();
    assert_ne!(d["verdict"], "success", "{d}");
    assert!(text.contains("reads data the VIEW drops"), "{d}");
}

#[test]
fn copying_dropped_data_into_kept_data_is_refused_by_name() {
    let s = spec(
        "copied",
        MODULE,
        "SPECIFICATION CopySpec\nVIEW View\nPROPERTY Toggles\n",
    );
    let d = run(&s, false, 1);
    let text = d.to_string();
    assert_ne!(d["verdict"], "success", "{d}");
    assert!(text.contains("copies data the VIEW drops"), "{d}");
}

#[test]
fn a_violation_on_the_certified_quotient_is_refused_until_its_trace_is_reported() {
    let s = spec("violated", MODULE, "SPECIFICATION Spec\nVIEW View\nPROPERTY Never\n");
    let d = run(&s, false, 1);
    let text = d.to_string();
    assert_ne!(d["verdict"], "success", "{d}");
    assert!(text.contains("a temporal violation under a VIEW"), "{d}");
}

/// The controls of `conformance/corpus/view-liveness-certificate`: each
/// `Unsound.cfg` keeps a VIEW under which TLC's quotient answer is wrong, and
/// its `Sound.cfg` twin drops only data nothing reads.
fn control(name: &str, cfg: &str, compat_tlc: bool, workers: usize) -> Value {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/corpus/view-liveness-certificate/specifications")
        .join(name);
    let req = CheckRequest {
        config: Some(dir.join(format!("{cfg}.cfg"))),
        file: dir.join(format!("{name}.tla")),
        compat_tlc,
        workers: Some(workers),
        seed: Some(0),
        ..CheckRequest::default()
    };
    check_file(&req).expect("check runs").to_json()
}

const CONTROLS: [(&str, &str, u64); 5] = [
    ("AtomReadsDropped", "reads data the VIEW drops", 4),
    ("EnabledReadsDropped", "reads data the VIEW drops", 4),
    ("GuardReadsDropped", "reads data the VIEW drops", 4),
    ("SuccessorDepends", "depends on data the VIEW drops", 6),
    ("CounterSomeMembers", "depends on data the VIEW drops", 2),
];

#[test]
fn an_unsound_view_is_refused_by_name() {
    for (name, reason, _) in CONTROLS {
        for compat_tlc in [false, true] {
            let d = control(name, "Unsound", compat_tlc, 1);
            let message = d["message"].as_str().unwrap_or_default();
            assert_eq!(d["verdict"], "unsupported", "{name}: {message}");
            assert!(
                message.starts_with("temporal properties with a VIEW whose classes may differ")
                    && message.contains(reason),
                "{name}: {message}"
            );
        }
    }
}

#[test]
fn the_sound_twin_of_each_control_is_checked_on_its_quotient() {
    for (name, _, distinct) in CONTROLS {
        for compat_tlc in [false, true] {
            for workers in [1, 4] {
                let d = control(name, "Sound", compat_tlc, workers);
                assert_eq!(d["verdict"], "success", "{name}: {}", d["message"]);
                assert_eq!(d["statistics"]["distinct"], distinct, "{name}");
            }
        }
    }
}
