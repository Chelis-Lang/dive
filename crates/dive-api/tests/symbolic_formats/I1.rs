//! Slice I1: the finite-induction certificate the Python preview wrote.
//!
//! Its seal binds the Python implementation, so under the very key it was
//! sealed with it authorizes nothing: the certificate is checked in full
//! and passes. The certificate this engine writes for the same model is the
//! preview's without the seal and the `binding` digest, which covers the
//! module's path.

use std::path::PathBuf;

use dive_api::symbolic::{self, CheckRequest, Outcome, ProofKey, Status, Strategy};
use serde_json::Value;

use super::{fixtures, manifest};

/// A fresh folder holding the preview's `Bounded` model and certificate.
fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "dive-symbolic-formats-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a folder");
    let preview = fixtures().join("python-preview");
    for (from, to) in [
        ("models/Bounded.tla", "Bounded.tla"),
        ("models/Bounded.cfg", "Bounded.cfg"),
        ("certificate.json", "certificate.json"),
    ] {
        std::fs::copy(preview.join(from), folder.join(to)).expect("a copy");
    }
    folder
}

fn key() -> [u8; 32] {
    let hex = manifest()["key"].as_str().expect("a key").to_owned();
    let mut key = [0; 32];
    for (at, byte) in key.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[2 * at..2 * at + 2], 16).expect("hex");
    }
    key
}

/// The single row of `request` and its status.
fn one(request: &CheckRequest) -> (Status, Value) {
    let mut rows = Vec::new();
    let outcome = symbolic::check(request, &mut |row| {
        rows.push(row.dumps().expect("a row"));
    })
    .expect("a valid request");
    assert_eq!(rows.len(), 1, "{rows:?}");
    let Outcome::Done(status) = outcome else {
        panic!("{outcome:?}");
    };
    (status, serde_json::from_str(&rows[0]).expect("JSON"))
}

fn request(folder: &std::path::Path) -> CheckRequest {
    CheckRequest::new(
        folder.join("Bounded.tla"),
        folder.join("Bounded.cfg"),
        Strategy::FiniteInduction,
    )
}

#[test]
fn a_preview_certificate_is_checked_in_full_and_passes() {
    let folder = folder("certificate-verify");
    let mut request = request(&folder);
    request.verify_predicate = Some(folder.join("certificate.json"));
    request.proof_key = ProofKey::Bytes(key());
    let (status, row) = one(&request);
    assert_eq!(status, Status::Success, "{row}");
    let expected = &manifest()["artifacts"]["certificate"]["row"];
    for (field, value) in expected.as_object().expect("a row") {
        assert_eq!(&row[field], value, "{field}");
    }
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_certificate_written_is_the_previews_without_its_seal() {
    let folder = folder("certificate-write");
    let mut request = request(&folder);
    let written = folder.join("written.json");
    request.write_predicate = Some(written.clone());
    request.proof_key = ProofKey::None;
    let (status, row) = one(&request);
    assert_eq!(status, Status::Success, "{row}");
    let text = std::fs::read_to_string(&written).expect("a certificate");
    let mut ours: Value = serde_json::from_str(&text).expect("JSON");
    assert_eq!(
        text.trim_end(),
        serde_json::to_string(&ours).expect("text"),
        "packed with sorted keys and compact separators"
    );
    let mut preview: Value = serde_json::from_slice(
        &std::fs::read(folder.join("certificate.json")).expect("the preview"),
    )
    .expect("JSON");
    let preview = preview.as_object_mut().expect("an object");
    preview.remove("seal").expect("a seal");
    // The bound question holds the module's path, so each folder has its
    // own binding digest.
    let binding = ours
        .as_object_mut()
        .expect("an object")
        .remove("binding")
        .expect("a binding");
    assert_eq!(binding.as_str().map(str::len), Some(64));
    preview.remove("binding").expect("a binding");
    assert_eq!(&ours, &Value::Object(preview.clone()));
    let _ = std::fs::remove_dir_all(&folder);
}
