//! `dive_api::symbolic` writes the documents the pre-API exporter printed.
//!
//! `fixtures/symbolic-input/expected/` holds the output of the
//! `symbolic_input` and `finite_induction` examples as they were before
//! their logic moved into the library, run from this crate's directory on
//! the fixture models. Each document's `ir` object is stored once per module
//! (`<Module>.ir.json`) and replaced in the document by the string `"<ir>"`;
//! `Swap` and `scripts/symbolic/fixtures/ReplayTiny` extend `TLC`, so their
//! IR is not kept.

use dive_api::symbolic::finite::{FiniteCover, FiniteQuestion, Table, TargetChecks};
use dive_api::symbolic::{Constant, DefId, InputFormat, SymbolicInput, export, export_file};
use std::path::{Path, PathBuf};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

const FIXTURES: &str = "tests/fixtures/symbolic-input";

fn fixture(name: &str) -> PathBuf {
    Path::new(FIXTURES).join(name)
}

fn read(name: &str) -> Result<String> {
    Ok(std::fs::read_to_string(fixture("expected").join(name))?)
}

/// The expected document: the stored one with its IR put back.
fn expected(name: &str, ir: &str) -> Result<String> {
    let document = read(&format!("{name}.json"))?;
    Ok(document.trim_end().replacen("\"<ir>\"", ir.trim_end(), 1))
}

fn input(module: &str, config: &str, format: InputFormat) -> Result<SymbolicInput> {
    Ok(export_file(&fixture(module), &fixture(config), format)?)
}

/// Serialises `value`, checks that it reads back to the same value and
/// writes the same bytes again, and returns the JSON.
fn round_trip<T>(value: &T) -> Result<String>
where
    T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
{
    let json = serde_json::to_string(value)?;
    let back: T = serde_json::from_str(&json)?;
    assert_eq!(&back, value);
    assert_eq!(serde_json::to_string(&back)?, json);
    Ok(json)
}

#[test]
fn safety_documents_match_the_exporter() -> Result {
    for (name, module, config, format, ir) in [
        (
            "Toggle",
            "Toggle.tla",
            "Toggle.cfg",
            InputFormat::Safety,
            "Toggle.ir.json",
        ),
        (
            "Toggle.orbit",
            "Toggle.tla",
            "Toggle.cfg",
            InputFormat::OrbitProof,
            "Toggle.ir.json",
        ),
        (
            "ToggleOrbit.orbit",
            "Toggle.tla",
            "ToggleOrbit.cfg",
            InputFormat::OrbitProof,
            "Toggle.ir.json",
        ),
        (
            "Lanes",
            "Lanes.tla",
            "Lanes.cfg",
            InputFormat::Safety,
            "Lanes.ir.json",
        ),
    ] {
        let json = round_trip(&input(module, config, format)?)?;
        assert_eq!(json, expected(name, &read(ir)?)?, "{name}");
    }
    Ok(())
}

#[test]
fn symmetry_and_overrides_match_the_exporter() -> Result {
    for (name, format) in [
        ("Swap", InputFormat::Safety),
        ("Swap.orbit", InputFormat::OrbitProof),
    ] {
        let input = input("Swap.tla", "Swap.cfg", format)?;
        let ir = serde_json::to_string(&serde_json::to_value(&*input.ir)?)?;
        assert_eq!(round_trip(&input)?, expected(name, &ir)?, "{name}");
        let symmetry = input.symmetry.ok_or("no symmetry")?;
        assert_eq!(symmetry.atoms, ["p1", "p2", "p3"]);
        assert_eq!(symmetry.maps.len(), 5);
        assert_eq!(input.overrides.len(), 1);
        assert_eq!(input.specification.as_deref(), Some("Spec"));
        assert!(input.explicit_deadlock);
    }
    Ok(())
}

/// The fixture of the symbolic differential suite's replay test.
#[test]
fn replay_fixture_matches_the_exporter() -> Result {
    let fixtures = Path::new("../../scripts/symbolic/fixtures");
    for (name, format) in [
        ("ReplayTiny", InputFormat::Safety),
        ("ReplayTiny.orbit", InputFormat::OrbitProof),
    ] {
        let input = export_file(
            &fixtures.join("ReplayTiny.tla"),
            &fixtures.join("ReplayTiny.cfg"),
            format,
        )?;
        let ir = serde_json::to_string(&serde_json::to_value(&*input.ir)?)?;
        assert_eq!(round_trip(&input)?, expected(name, &ir)?, "{name}");
        assert_eq!(input.constraints.len(), 1);
        assert!(input.symmetry.is_some());
    }
    Ok(())
}

#[test]
fn source_text_exports_like_the_file() -> Result {
    let module = fixture("Toggle.tla");
    let analysis = dive_api::dive_sema::analyze_source(
        &module.display().to_string(),
        &std::fs::read_to_string(&module)?,
        &dive_api::dive_sema::Options::default(),
    );
    let config = std::fs::read_to_string(fixture("Toggle.cfg"))?;
    let from_text = export(&analysis, &config, InputFormat::Safety)?;
    assert_eq!(
        serde_json::to_string(&from_text)?,
        expected("Toggle", &read("Toggle.ir.json")?)?
    );
    Ok(())
}

#[test]
fn override_keys_are_written_in_string_order() -> Result {
    let mut input = input("Toggle.tla", "Toggle.cfg", InputFormat::Safety)?;
    for id in [2, 10, 9] {
        input.overrides.insert(DefId(id), serde_json::json!(id));
    }
    input.constants.push(Constant::Unbound {
        unbound: "N".into(),
    });
    let json = round_trip(&input)?;
    assert!(json.contains(r#""overrides":{"10":10,"2":2,"9":9}"#));
    assert!(json.contains(r#"{"unbound":"N"}]"#));
    Ok(())
}

#[test]
fn refusals_keep_the_exporter_messages() {
    let refused = |module: &str, config: &str, format| {
        export_file(&fixture(module), &fixture(config), format)
            .map(|_| ())
            .map_err(|error| error.to_string())
    };
    assert_eq!(
        refused("Toggle.tla", "ToggleOrbit.cfg", InputFormat::Safety),
        Err("symbolic checking admits safety invariants and deadlock only".into())
    );
    assert!(refused("Missing.tla", "Toggle.cfg", InputFormat::Safety).is_err());
    assert!(refused("Toggle.tla", "Missing.cfg", InputFormat::Safety).is_err());
    assert_eq!(
        FiniteQuestion::load(&fixture("Toggle.tla"), &fixture("Toggle.cfg"))
            .map(|_| ())
            .map_err(|error| error.to_string()),
        Err("ASSUME is unsupported in finite induction".into())
    );
    assert_eq!(
        FiniteQuestion::load(&fixture("Swap.tla"), &fixture("Swap.cfg"))
            .map(|_| ())
            .map_err(|error| error.to_string()),
        Err("SPECIFICATION is unsupported in finite induction".into())
    );
}

#[test]
fn finite_reports_match_the_exporter() -> Result {
    let question = FiniteQuestion::load(&fixture("Lanes.tla"), &fixture("Lanes.cfg"))?;
    let ir = read("Lanes.ir.json")?;
    let table = serde_json::from_str(&read("Lanes.table.json")?)?;
    let rows = serde_json::from_str(&read("Lanes.rows.json")?)?;

    let cover: FiniteCover = question.cover()?;
    assert_eq!(round_trip(&cover)?, expected("Lanes.cover", &ir)?);
    assert_eq!(serde_json::to_value(&cover.states)?, rows);
    assert_eq!(
        round_trip(&question.cover_rows(&rows)?)?,
        expected("Lanes.cover-rows", &ir)?
    );

    let produced = question.produce()?;
    assert_eq!(round_trip(&produced)?, expected("Lanes.produce", &ir)?);
    let produced_table: Table = produced.table.ok_or("no table")?;
    assert_eq!(serde_json::to_value(&produced_table)?, table);

    assert_eq!(
        round_trip(&question.check(&table)?)?,
        expected("Lanes.check", &ir)?
    );
    assert_eq!(
        round_trip(&question.freeze(&table)?)?,
        expected("Lanes.freeze", &ir)?
    );
    let targets: TargetChecks = question.targets(&table)?;
    assert_eq!(round_trip(&targets)?, expected("Lanes.targets", &ir)?);
    Ok(())
}

#[test]
fn finite_checks_refuse_a_wrong_predicate() -> Result {
    let question = FiniteQuestion::load(&fixture("Lanes.tla"), &fixture("Lanes.cfg"))?;
    let message = |result: std::result::Result<FiniteCover, _>| {
        result
            .map(|_| ())
            .map_err(|error: dive_api::symbolic::ExportError| error.to_string())
    };
    // One state of four: its successors leave the predicate.
    let open = serde_json::json!([[0, {"model": "a"}]]);
    assert_eq!(
        message(question.cover_rows(&open)),
        Err("Init inclusion".into())
    );
    assert_eq!(
        message(question.cover_rows(&serde_json::json!({}))),
        Err("expected finite predicate rows".into())
    );
    assert_eq!(
        message(question.check(&serde_json::json!({"columns": []}))),
        Err("wrong number of finite predicate columns".into())
    );
    Ok(())
}
