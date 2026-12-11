//! A budget that expires at any point of a safety search, including while
//! the deciding state is recorded and its word rebuilt, stops the search or
//! leaves its exact result: never a verdict without its counterexample
//! (#1609).
#![allow(clippy::expect_used, clippy::panic, reason = "test fixtures")]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use dive_runtime::CheckOptions;

/// A violation at depth 4 of a model with 64 state variables, the core's
/// most: as many as the heap's work polls between two consultations of its
/// control, so that recording the deciding state consults it once.
fn spec() -> String {
    let vars: Vec<String> = (1..64).map(|i| format!("v{i}")).collect();
    let init = vars
        .iter()
        .fold(String::new(), |init, v| init + " /\\ " + v + " = 0");
    format!(
        "---- MODULE B ----\nEXTENDS Naturals\nVARIABLES x, {}\nInit == x = 0{init}\nNext == x' = x + 1 /\\ UNCHANGED <<{}>>\nInv == x < 3\n====\n",
        vars.join(", "),
        vars.join(", ")
    )
}

/// Lets evaluation proceed for `left` more consultations, then stops it
/// for good, as an expired budget does.
#[derive(Debug)]
struct Expires {
    left: AtomicUsize,
    consulted: AtomicUsize,
    expired: Arc<AtomicBool>,
}

impl dive_core::eval::WorkControl for Expires {
    fn proceed(&self) -> bool {
        self.consulted.fetch_add(1, Ordering::Relaxed);
        if self
            .left
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_sub(1))
            .is_err()
        {
            self.expired.store(true, Ordering::Relaxed);
        }
        !self.expired.load(Ordering::Relaxed)
    }
}

fn explore(workers: usize, left: usize) -> (dive_explore::Outcome, usize) {
    let source = spec();
    let analysis = dive_sema::analyze_source("B.tla", &source, &dive_sema::Options::default());
    assert!(analysis.accepted(), "{analysis:?}");
    let ir = Arc::new(dive_ir::lower(&analysis).expect("IR"));
    let cfg = dive_config::parse("INIT Init\nNEXT Next\nINVARIANT Inv\n")
        .into_config()
        .expect("config");
    let options = CheckOptions {
        workers,
        ..CheckOptions::dive(0)
    };
    let opts = dive_core::Opts::default();
    let prepared = super::prepare(&ir, &cfg, &options, false, opts, false)
        .unwrap_or_else(|r| panic!("core refused: {:?}", r.verdict));
    let expired = Arc::new(AtomicBool::new(false));
    let control = Arc::new(Expires {
        left: AtomicUsize::new(left),
        consulted: AtomicUsize::new(0),
        expired: Arc::clone(&expired),
    });
    let work: Arc<dyn dive_core::eval::WorkControl> = control.clone();
    // The run's own polls see the same expiry, as both read one budget.
    let poll = || {
        let _ = dive_core::eval::WorkControl::proceed(&*control);
        expired.load(Ordering::Relaxed)
    };
    let out = dive_explore::explore_with_control(
        &prepared.plan,
        &prepared.store,
        dive_explore::Config {
            opts,
            max_states: None,
            max_depth: None,
            workers,
            warn: options.eval.warnings,
            sample: None,
        },
        &poll,
        None,
        Some(&work),
    );
    let consulted = control.consulted.load(Ordering::Relaxed);
    (out, consulted)
}

#[test]
fn an_expiring_budget_never_leaves_a_violation_without_its_word() {
    for workers in [1, 4] {
        let (reference, consulted) = explore(workers, usize::MAX);
        assert!(
            matches!(
                reference.verdict,
                dive_explore::Verdict::InvariantViolated { .. }
            ),
            "{:?}",
            reference.verdict
        );
        let length = |out: &dive_explore::Outcome| match &out.trace {
            Some(Ok(states)) => states.len(),
            other => panic!("no word: {other:?}"),
        };
        assert_eq!(length(&reference), 4);
        let mut stopped = 0;
        for left in 0..=consulted {
            let (out, _) = explore(workers, left);
            match out.verdict {
                dive_explore::Verdict::Budget | dive_explore::Verdict::TraceBudget => {
                    assert!(out.trace.is_none(), "{workers} workers, {left}");
                    stopped += 1;
                }
                ref verdict => {
                    assert_eq!(verdict, &reference.verdict, "{workers} workers, {left}");
                    assert_eq!(length(&out), 4, "{workers} workers, {left}");
                }
            }
        }
        assert!(stopped > 0, "{workers} workers");
    }
}
