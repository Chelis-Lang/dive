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
