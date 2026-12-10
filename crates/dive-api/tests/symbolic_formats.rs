//! Symbolic formats (#1416) read through the public API: the previous
//! version of each stored format, as the Python preview wrote it, and the
//! capabilities a caller probes for.
//!
//! `fixtures/symbolic-formats/make_python_preview.py` documents the
//! artifacts. The node lists, receipts, caches and seals are read in
//! `crates/dive-symbolic/tests/formats.rs`; this file covers the ones that
//! need the exporter. A driver slice adds the read test of its own format
//! here when it lands.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a failed expectation is a test failure"
)]

use std::path::{Path, PathBuf};

use dive_api::symbolic::{self, InputFormat};
use dive_symbolic::occupancy::{predicate, source};

#[path = "symbolic_formats/T1.rs"]
mod t1;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/symbolic-formats")
}

fn manifest() -> serde_json::Value {
    let text = std::fs::read_to_string(fixtures().join("python-preview.json")).expect("manifest");
    serde_json::from_str(&text).expect("JSON")
}

#[test]
fn a_preview_occupancy_support_reads_and_verifies_as_python_did() {
    let models = fixtures().join("python-preview/models");
    let input = symbolic::export_file(
        &models.join("Arm.tla"),
        &models.join("Arm.cfg"),
        InputFormat::Safety,
    )
    .expect("an exported model");
    let model = source::admit(&input, "Bounds").expect("an occupancy model");
    let bytes = std::fs::read(fixtures().join("python-preview/support.json")).expect("support");
    let masks = predicate::load(&model, &bytes).expect("a readable support predicate");
    assert_eq!(
        predicate::store(&model, &masks).expect("a support file"),
        bytes
    );
    let verified = &manifest()["artifacts"]["support"]["verified"];
    assert_eq!(
        predicate::verify(&model, &masks)
            .expect("a verdict")
            .as_deref(),
        verified["failed_obligation"].as_str()
    );
}

#[test]
fn capabilities_list_what_the_python_installation_listed() {
    // package-worker.sh marks each capability with an empty file under
    // capabilities/; capabilities() replaces that directory.
    let script = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/symbolic/package-worker.sh"),
    )
    .expect("the packaging script");
    let marked: Vec<&str> = script
        .lines()
        .filter_map(|line| line.trim().strip_prefix("touch worker/capabilities/"))
        .collect();
    assert_eq!(symbolic::capabilities(), marked.as_slice());
}

/// A scratch copy of the preview's `Families` model and its closure file.
fn families(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "dive-symbolic-formats-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a scratch folder");
    let models = fixtures().join("python-preview/models");
    for file in ["Families.tla", "Families.cfg"] {
        std::fs::copy(models.join(file), folder.join(file)).expect("a model");
    }
    std::fs::copy(
        fixtures().join("python-preview/closure.json"),
        folder.join("closure.json"),
    )
    .expect("the closure file");
    folder
}

fn property_proof(folder: &Path) -> symbolic::CheckRequest {
    let mut request = symbolic::CheckRequest::new(
        folder.join("Families.tla"),
        folder.join("Families.cfg"),
        symbolic::Strategy::Symbolic,
    );
    request.mode = symbolic::Mode::PropertyProof {
        property: "Diagonal".to_owned(),
    };
    request.type_invariant = Some("TypeOK".to_owned());
    request.proof_key = symbolic::ProofKey::None;
    request
}

fn rows(request: &symbolic::CheckRequest) -> (symbolic::Outcome, Vec<serde_json::Value>) {
    let mut printed = Vec::new();
    let outcome = symbolic::check(request, &mut |row| {
        printed.push(serde_json::from_str(&row.dumps().expect("a row")).expect("JSON"));
    })
    .expect("a valid request");
    (outcome, printed)
}

/// The stable fields of a row, as `make_python_preview.py` keeps them.
fn stable(row: &serde_json::Value) -> serde_json::Value {
    let mut fields = row.as_object().expect("an object").clone();
    fields.retain(|key, _| key != "module" && key != "config" && !key.ends_with("seconds"));
    serde_json::Value::Object(fields)
}

#[test]
fn a_preview_closure_predicate_verifies_and_is_written_as_python_wrote_it() {
    let folder = families("closure");
    let entry = &manifest()["artifacts"]["closure"];

    // The preview's file, receipt and all, proves the property again; its
    // receipt binds Python's implementation, so nothing is reused.
    let mut verifying = property_proof(&folder);
    verifying.verify_predicate = Some(folder.join("closure.json"));
    let (outcome, printed) = rows(&verifying);
    assert_eq!(outcome, symbolic::Outcome::Done(symbolic::Status::Success));
    let [row] = printed.as_slice() else {
        panic!("one row: {printed:?}")
    };
    assert_eq!(row["format"], entry["row"]["format"]);
    assert_eq!(row["proof"], "inductive-safety");
    assert_eq!(row["closure_sweeps"], 0);
    assert_eq!(row["reused_obligations"], 0);
    assert_eq!(
        row["transition_obligations"],
        entry["row"]["transition_obligations"]
    );

    // A fresh proof prints the preview's row and writes its node list; with
    // no key the file has no receipt.
    let mut writing = property_proof(&folder);
    writing.write_predicate = Some(folder.join("written.json"));
    let (outcome, printed) = rows(&writing);
    assert_eq!(outcome, symbolic::Outcome::Done(symbolic::Status::Success));
    let [row] = printed.as_slice() else {
        panic!("one row: {printed:?}")
    };
    assert_eq!(stable(row), entry["row"]);
    let read = |name: &str| -> serde_json::Value {
        serde_json::from_slice(&std::fs::read(folder.join(name)).expect("a file")).expect("JSON")
    };
    let (written, preview) = (read("written.json"), read("closure.json"));
    assert_eq!(written["nodes"], preview["nodes"]);
    assert_eq!(written["root"], preview["root"]);
    assert!(written.get("closure_receipt").is_none());
    let _ = std::fs::remove_dir_all(&folder);
}
