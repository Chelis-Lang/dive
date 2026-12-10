//! The replay harness of `examples/replay` on the small committed fixture,
//! for every schedule variant.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a failed expectation is a test failure"
)]

#[path = "../examples/replay/replay.rs"]
#[allow(
    dead_code,
    reason = "the example's report reads fields this test does not"
)]
mod replay;

use dive_bdd::{BddManager, Config, NativeManager};
use replay::{Fixture, Layers, Options};

const TINY: &str = include_str!("../../../scripts/symbolic/fixtures/replay-tiny.json");

#[test]
fn only_recording_admits_a_capture_without_expectations() {
    let mut capture: serde_json::Value = serde_json::from_str(TINY).expect("fixture JSON");
    assert!(Fixture::parse_capture(TINY).is_err());
    capture
        .as_object_mut()
        .expect("fixture object")
        .remove("expected");
    let capture = capture.to_string();
    assert!(Fixture::parse(&capture).is_err());
    let bound = Fixture::parse_capture(&capture).expect("an unrecorded capture");
    let options = Options::default();
    let (mut manager, problem) = bound
        .load::<NativeManager>(Config::default(), &options)
        .expect("the capture diagrams");
    let result = replay::replay(&mut manager, &problem, &options, None).expect("a captured result");
    let expected = Fixture::parse(TINY).expect("the recorded fixture");
    assert_eq!(
        expected
            .expected()
            .expect("the expected result")
            .mismatches(&result),
        Vec::<&str>::new()
    );
}

fn variants() -> Vec<Options> {
    let mut variants = Vec::new();
    for layers in [
        Layers::Faithful,
        Layers::Retain,
        Layers::Export,
        Layers::Drop,
    ] {
        for (follow, threads, cluster) in [
            (false, 1, 0),
            (true, 1, 0),
            (true, 1, 1 << 10),
            (true, 4, 0),
            (false, 3, 1 << 10),
        ] {
            variants.push(Options {
                follow,
                layers,
                threads,
                cluster,
            });
        }
    }
    variants
}

fn tiny_fixture_replays<M: BddManager>() {
    let fixture = Fixture::parse(TINY).expect("fixture");
    for options in variants() {
        let (mut m, problem) = fixture
            .load::<M>(
                Config::default()
                    .with_node_budget(1 << 16)
                    .with_image_thread_steps(0),
                &options,
            )
            .expect("load");
        let sources = options.follow.then(|| fixture.recorded_sources());
        let outcome =
            replay::replay(&mut m, &problem, &options, sources.as_deref()).expect("replay");
        assert_eq!(
            fixture
                .expected()
                .expect("a fixture result")
                .mismatches(&outcome),
            Vec::<&str>::new(),
            "{options:?}"
        );
        assert_eq!(outcome.distinct, Some(7u8.into()));
        assert_eq!(outcome.generated, Some(19u8.into()));
        assert_eq!(outcome.depth, 5);
        assert_eq!(outcome.iterations.len(), 6);
        assert_eq!(
            outcome.exported.is_empty(),
            options.layers != Layers::Export
        );
        // A frontier kept outside the manager comes back node for node.
        for (layer, iteration) in outcome.exported.iter().zip(&outcome.iterations) {
            let rebuilt = m
                .import_nodes(&problem.all, &layer.predicate())
                .expect("import");
            assert_eq!(
                m.dag_size(&rebuilt[0]).expect("size"),
                iteration.frontier_nodes
            );
            assert_eq!(layer.len() + 1, iteration.frontier_nodes);
        }
    }
}

/// A changed expectation is reported by name.
fn tampered_expectation_is_named<M: BddManager>() {
    let tampered = TINY
        .replace(r#""distinct":"7""#, r#""distinct":"8""#)
        .replacen(r#""frontier_nodes":25"#, r#""frontier_nodes":26"#, 1);
    let fixture = Fixture::parse(&tampered).expect("fixture");
    let options = Options::default();
    let (mut m, problem) = fixture
        .load::<M>(Config::default(), &options)
        .expect("load");
    let outcome = replay::replay(&mut m, &problem, &options, None).expect("replay");
    assert_eq!(
        fixture
            .expected()
            .expect("a fixture result")
            .mismatches(&outcome),
        vec!["iterations", "distinct"]
    );
}

/// A layer check that fails on the initial state stops at depth 1.
fn violation_is_found<M: BddManager>() {
    // Reference -1 is FALSE: nothing satisfies the invariant.
    let broken = TINY.replace(
        r#""when":"layer","holds":-42"#,
        r#""when":"layer","holds":-1"#,
    );
    assert_ne!(broken, TINY);
    let fixture = Fixture::parse(&broken).expect("fixture");
    let options = Options::default();
    let (mut m, problem) = fixture
        .load::<M>(Config::default(), &options)
        .expect("load");
    let outcome = replay::replay(&mut m, &problem, &options, None).expect("replay");
    assert_eq!(outcome.verdict, "violation");
    assert_eq!(outcome.check.as_deref(), Some("TypeInvariant"));
    assert_eq!(outcome.depth, 1);
    assert!(
        fixture
            .expected()
            .expect("a fixture result")
            .mismatches(&outcome)
            .contains(&"verdict")
    );
}

/// No initial state: no layer, no violation, and depth 1 as the reference
/// replayer reports it.
fn empty_initial_set_has_depth_one<M: BddManager>() {
    let empty = TINY.replace(r#""initial":-10"#, r#""initial":-1"#);
    assert_ne!(empty, TINY);
    let fixture = Fixture::parse(&empty).expect("fixture");
    let options = Options::default();
    let (mut m, problem) = fixture
        .load::<M>(Config::default(), &options)
        .expect("load");
    let outcome = replay::replay(&mut m, &problem, &options, None).expect("replay");
    assert_eq!(outcome.iterations.len(), 0);
    assert_ne!(outcome.verdict, "violation");
    assert_eq!(outcome.depth, 1);
}

#[test]
fn native_replays_the_tiny_fixture() {
    empty_initial_set_has_depth_one::<NativeManager>();
    tiny_fixture_replays::<NativeManager>();
    tampered_expectation_is_named::<NativeManager>();
    violation_is_found::<NativeManager>();
}
