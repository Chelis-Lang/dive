//! Back-end race on synthetic symbolic reachability (not run in CI).
//!
//! Builds a transition system the way the symbolic checker does (current and
//! next bits interleaved, one partitioned relation per action, image by
//! `and_exists` then rename) and runs breadth-first reachability to a
//! fixpoint. Prints one JSON line with wall time, node counts and peak RSS.
//! `bdd_race.py` next to this file runs the same workload on CUDD through
//! `dd`; state counts and the node count of the reached set must be identical.
//!
//! ```sh
//! cargo run --release -p dive-bdd --features oxidd --example bdd_race -- \
//!     --backend native --model permutation --size 10
//! ```
//!
//! Models:
//! - `permutation N`: N slots holding a permutation of N values; an action
//!   swaps two adjacent slots. All N! permutations are reachable and the
//!   reached set has no small diagram, so this one is node-bound.
//! - `philosophers N`: N dining philosophers with three actions each. The
//!   diagrams stay small; this one is bound by the number of operations.

use std::process::ExitCode;
use std::time::Instant;

use dive_bdd::{BddError, BddManager, Config, NativeManager, Var};

struct Update<B> {
    relation: B,
    old: Vec<Var>,
    rename: Vec<(Var, Var)>,
}

struct Action<B> {
    guard: B,
    updates: Vec<Update<B>>,
}

struct Model<B> {
    current: Vec<Var>,
    initial: B,
    actions: Vec<Action<B>>,
}

fn current(bit: usize) -> Var {
    Var::new(u32::try_from(2 * bit).unwrap_or(u32::MAX))
}

fn next(bit: usize) -> Var {
    Var::new(u32::try_from(2 * bit + 1).unwrap_or(u32::MAX))
}

fn manager<M: BddManager>(bits: usize, config: Config) -> Result<M, BddError> {
    M::from_order(
        (0..bits).flat_map(|i| [format!("b{i}"), format!("b{i}_next")]),
        config,
    )
}

/// The relation `bit' = value` for each pair, as one update.
fn assignment<M: BddManager>(
    m: &mut M,
    updates: &[(usize, M::Bdd)],
) -> Result<Update<M::Bdd>, BddError> {
    let mut relation = m.constant(true);
    for (bit, value) in updates {
        let target = m.var(next(*bit))?;
        let equal = m.equiv(&target, value)?;
        relation = m.and(&relation, &equal)?;
    }
    Ok(Update {
        relation,
        old: updates.iter().map(|(bit, _)| current(*bit)).collect(),
        rename: updates
            .iter()
            .map(|(bit, _)| (next(*bit), current(*bit)))
            .collect(),
    })
}

fn permutation<M: BddManager>(
    slots: usize,
    config: Config,
) -> Result<(M, Model<M::Bdd>), BddError> {
    let width = slots.saturating_sub(1).bit_width().max(1) as usize;
    let mut m: M = manager(slots * width, config)?;
    let literals: Vec<_> = (0..slots * width)
        .map(|bit| (current(bit), (bit / width) >> (bit % width) & 1 == 1))
        .collect();
    let initial = m.cube(&literals)?;
    let mut actions = Vec::new();
    for slot in 0..slots.saturating_sub(1) {
        let mut updates = Vec::new();
        for b in 0..width {
            let (left, right) = (slot * width + b, (slot + 1) * width + b);
            updates.push((left, m.var(current(right))?));
            updates.push((right, m.var(current(left))?));
        }
        actions.push(Action {
            guard: m.constant(true),
            updates: vec![assignment(&mut m, &updates)?],
        });
    }
    let model = Model {
        current: (0..slots * width).map(current).collect(),
        initial,
        actions,
    };
    Ok((m, model))
}

fn philosophers<M: BddManager>(
    count: usize,
    config: Config,
) -> Result<(M, Model<M::Bdd>), BddError> {
    let mut m: M = manager(2 * count, config)?;
    // 0 thinks, 1 holds the left fork, 2 eats.
    let state = |m: &mut M, who: usize, value: usize| {
        m.cube(&[
            (current(2 * who), value & 1 == 1),
            (current(2 * who + 1), value & 2 == 2),
        ])
    };
    let set = |m: &mut M, who: usize, value: usize| {
        let (low, high) = (m.constant(value & 1 == 1), m.constant(value & 2 == 2));
        assignment(m, &[(2 * who, low), (2 * who + 1, high)])
    };
    let mut actions = Vec::new();
    for who in 0..count {
        let (left, right) = ((who + count - 1) % count, (who + 1) % count);
        let thinking = state(&mut m, who, 0)?;
        let left_eats = state(&mut m, left, 2)?;
        let left_free = m.not(&left_eats)?;
        actions.push(Action {
            guard: m.and(&thinking, &left_free)?,
            updates: vec![set(&mut m, who, 1)?],
        });
        let holding = state(&mut m, who, 1)?;
        let right_thinks = state(&mut m, right, 0)?;
        actions.push(Action {
            guard: m.and(&holding, &right_thinks)?,
            updates: vec![set(&mut m, who, 2)?],
        });
        actions.push(Action {
            guard: state(&mut m, who, 2)?,
            updates: vec![set(&mut m, who, 0)?],
        });
    }
    let literals: Vec<_> = (0..2 * count).map(|bit| (current(bit), false)).collect();
    let model = Model {
        current: (0..2 * count).map(current).collect(),
        initial: m.cube(&literals)?,
        actions,
    };
    Ok((m, model))
}

fn image<M: BddManager>(
    m: &mut M,
    states: &M::Bdd,
    action: &Action<M::Bdd>,
) -> Result<M::Bdd, BddError> {
    let mut result = m.and(states, &action.guard)?;
    for update in &action.updates {
        let stepped = m.and_exists(&result, &update.relation, &update.old)?;
        result = m.rename(&stepped, &update.rename)?;
    }
    Ok(result)
}

struct Outcome {
    levels: usize,
    images: usize,
    count: String,
    reached_nodes: usize,
    peak_nodes: usize,
    gc_runs: u64,
}

fn reach<M: BddManager>(m: &mut M, model: &Model<M::Bdd>) -> Result<Outcome, BddError> {
    let mut reached = model.initial.clone();
    let mut frontier = model.initial.clone();
    let (mut levels, mut images) = (0, 0);
    while !m.is_false(&frontier) {
        let mut successors = m.constant(false);
        for action in &model.actions {
            let step = image(m, &frontier, action)?;
            successors = m.or(&successors, &step)?;
            images += 1;
        }
        let known = m.not(&reached)?;
        frontier = m.and(&successors, &known)?;
        reached = m.or(&reached, &frontier)?;
        levels += 1;
    }
    let stats = m.stats();
    Ok(Outcome {
        levels,
        images,
        count: m.sat_count(&reached, &model.current)?.to_string(),
        reached_nodes: m.dag_size(&reached)?,
        peak_nodes: stats.peak_nodes,
        gc_runs: stats.gc_runs,
    })
}

fn run<M: BddManager>(model: &str, size: usize, config: Config) -> Result<Outcome, String> {
    let fail = |error: BddError| error.to_string();
    match model {
        "permutation" => {
            let (mut m, model) = permutation::<M>(size, config).map_err(fail)?;
            reach(&mut m, &model).map_err(fail)
        }
        "philosophers" => {
            let (mut m, model) = philosophers::<M>(size, config).map_err(fail)?;
            reach(&mut m, &model).map_err(fail)
        }
        other => Err(format!("unknown model {other}")),
    }
}

/// Peak resident set of this process in KiB (Linux), or 0.
fn peak_rss_kib() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|status| {
            let line = status.lines().find(|line| line.starts_with("VmHWM:"))?;
            line.split_whitespace().nth(1)?.parse().ok()
        })
        .unwrap_or(0)
}

fn main() -> ExitCode {
    let mut backend = "native".to_owned();
    let mut model = "permutation".to_owned();
    let mut size = 8usize;
    let mut config = Config::default();
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let value = args.next().unwrap_or_default();
        let number = value.parse::<usize>();
        match (flag.as_str(), number) {
            ("--backend", _) => backend = value,
            ("--model", _) => model = value,
            ("--size", Ok(n)) => size = n,
            ("--budget", Ok(n)) => config = config.with_node_budget(n),
            ("--gc-threshold", Ok(n)) => config = config.with_gc_threshold(n),
            ("--cache-log2", Ok(n)) => {
                config = config.with_cache_log2(u8::try_from(n).unwrap_or(u8::MAX));
            }
            _ => {
                eprintln!(
                    "usage: bdd_race [--backend native|oxidd] [--model permutation|philosophers] \
                     [--size N] [--budget NODES] [--gc-threshold NODES] [--cache-log2 N]"
                );
                return ExitCode::from(2);
            }
        }
    }

    let start = Instant::now();
    let outcome = match backend.as_str() {
        "native" => run::<NativeManager>(&model, size, config),
        #[cfg(feature = "oxidd")]
        "oxidd" => run::<dive_bdd::OxiddManager>(&model, size, config),
        other => Err(format!("back end {other} is not built in")),
    };
    let seconds = start.elapsed().as_secs_f64();
    match outcome {
        Ok(outcome) => {
            println!(
                "{{\"backend\":\"{backend}\",\"model\":\"{model}\",\"size\":{size},\
                 \"seconds\":{seconds:.3},\"levels\":{},\"images\":{},\"count\":\"{}\",\
                 \"reached_nodes\":{},\"peak_nodes\":{},\"gc_runs\":{},\"peak_rss_kib\":{}}}",
                outcome.levels,
                outcome.images,
                outcome.count,
                outcome.reached_nodes,
                outcome.peak_nodes,
                outcome.gc_runs,
                peak_rss_kib()
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("bdd_race: {error} after {seconds:.3} s");
            ExitCode::FAILURE
        }
    }
}
