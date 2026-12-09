//! Images on several threads against images on one, on random programs.
//!
//! One program of function building, images, dropped handles and collections
//! runs on three managers in step: a reference without a node budget that
//! computes every image from its definition, a budgeted manager whose images
//! all run on one thread, and a budgeted manager whose images run on one,
//! two, four or eight threads in turn. Checked at every step:
//!
//! - a result is the reference's function, whatever the thread count;
//! - a step that fits the node budget with one-thread images fits it with
//!   threaded ones (the converse is not promised: threads join their unions
//!   in another order and may need fewer nodes at once);
//! - the node count never passes the budget.
//!
//! At the end the two budgeted managers hold the same number of nodes. Both
//! budget checks stop for a program once one of its steps has fitted the
//! budget only on several threads: from then on the two managers hold
//! different quantification cubes.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a failed expectation is a test failure"
)]

use dive_bdd::{BddError, BddManager, Config, ImageAction, ImagePart, NativeManager, Var};

/// Splitmix64: a fixed sequence per seed, so every run tests the same programs.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, bound: usize) -> usize {
        usize::try_from(self.next() % (bound as u64)).unwrap_or(0)
    }

    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
}

fn var(index: usize) -> Var {
    Var::new(u32::try_from(index).unwrap_or(u32::MAX))
}

/// One part of an action: indices into the pool and a set of state bits.
struct PartSpec {
    relation: usize,
    bits: Vec<usize>,
}

struct ActionSpec {
    /// `None` for the constant true.
    guard: Option<usize>,
    parts: Vec<PartSpec>,
}

enum Step {
    Var(usize),
    Not(usize),
    And(usize, usize),
    Or(usize, usize),
    Xor(usize, usize),
    Ite(usize, usize, usize),
    Cube(Vec<(usize, bool)>),
    Image {
        states: usize,
        actions: Vec<ActionSpec>,
        threads: usize,
    },
    Drop(usize),
    Collect,
}

fn program(random: &mut Random, bits: usize, steps: usize) -> Vec<Step> {
    let vars = 2 * bits;
    // Entries the pool will hold when a step runs: two constants to start.
    let mut pool = 2;
    let mut all = Vec::new();
    for _ in 0..steps {
        let pick = |random: &mut Random| random.below(pool);
        let step = match random.below(20) {
            0..=2 => Step::Var(random.below(vars)),
            3 => Step::Not(pick(random)),
            4..=6 => Step::And(pick(random), pick(random)),
            7..=9 => Step::Or(pick(random), pick(random)),
            10..=11 => Step::Xor(pick(random), pick(random)),
            12 => Step::Ite(pick(random), pick(random), pick(random)),
            13 => Step::Cube(
                (0..vars)
                    .map(|v| (v, random.below(6)))
                    .filter(|&(_, draw)| draw < 2)
                    .map(|(v, draw)| (v, draw == 0))
                    .collect(),
            ),
            14..=17 => {
                let actions = (0..=random.below(9))
                    .map(|_| ActionSpec {
                        guard: random.chance(70).then(|| pick(random)),
                        parts: (0..random.below(3))
                            .map(|_| PartSpec {
                                relation: pick(random),
                                bits: (0..bits).filter(|_| random.chance(40)).collect(),
                            })
                            .collect(),
                    })
                    .collect();
                Step::Image {
                    // Often the newest entry, which after an image is that
                    // image: a frontier loop.
                    states: if random.chance(50) {
                        pool - 1
                    } else {
                        pick(random)
                    },
                    actions,
                    threads: [1, 2, 4, 8][random.below(4)],
                }
            }
            18 => Step::Drop(pick(random)),
            _ => Step::Collect,
        };
        if !matches!(step, Step::Drop(_) | Step::Collect) {
            pool += 1;
        }
        all.push(step);
    }
    all
}

/// How a manager computes the images of a step.
#[derive(Clone, Copy, PartialEq)]
enum Images {
    /// From the definition, one operation at a time.
    ByDefinition,
    OneThread,
    Threads,
}

fn actions_of(
    m: &mut NativeManager,
    pool: &[<NativeManager as BddManager>::Bdd],
    specs: &[ActionSpec],
) -> Vec<ImageAction<<NativeManager as BddManager>::Bdd>> {
    specs
        .iter()
        .map(|spec| ImageAction {
            guard: spec
                .guard
                .map_or_else(|| m.constant(true), |index| pool[index].clone()),
            parts: spec
                .parts
                .iter()
                .map(|part| ImagePart {
                    relation: pool[part.relation].clone(),
                    quantify: part.bits.iter().map(|&bit| var(2 * bit)).collect(),
                    rename: part
                        .bits
                        .iter()
                        .map(|&bit| (var(2 * bit + 1), var(2 * bit)))
                        .collect(),
                })
                .collect(),
        })
        .collect()
}

type Bdd = <NativeManager as BddManager>::Bdd;

fn image(
    m: &mut NativeManager,
    states: &Bdd,
    actions: &[ImageAction<Bdd>],
    how: Images,
    threads: usize,
) -> Result<Bdd, BddError> {
    match how {
        Images::OneThread => m.image(states, actions, 1),
        Images::Threads => m.image(states, actions, threads),
        Images::ByDefinition => {
            let mut all = m.constant(false);
            for action in actions {
                let mut image = m.and(states, &action.guard)?;
                for part in &action.parts {
                    image = m.and_exists(&image, &part.relation, &part.quantify)?;
                    image = m.rename(&image, &part.rename)?;
                }
                all = m.or(&all, &image)?;
            }
            Ok(all)
        }
    }
}

/// One step on one manager: the new pool entry, if the step makes one.
fn run(
    m: &mut NativeManager,
    pool: &mut [Bdd],
    step: &Step,
    how: Images,
) -> Result<Option<Bdd>, BddError> {
    Ok(Some(match step {
        Step::Var(v) => m.var(var(*v))?,
        Step::Not(a) => m.not(&pool[*a])?,
        Step::And(a, b) => m.and(&pool[*a], &pool[*b])?,
        Step::Or(a, b) => m.or(&pool[*a], &pool[*b])?,
        Step::Xor(a, b) => m.xor(&pool[*a], &pool[*b])?,
        Step::Ite(a, b, c) => m.ite(&pool[*a], &pool[*b], &pool[*c])?,
        Step::Cube(literals) => {
            let literals: Vec<(Var, bool)> = literals.iter().map(|&(v, b)| (var(v), b)).collect();
            m.cube(&literals)?
        }
        Step::Image {
            states,
            actions,
            threads,
        } => {
            let actions = actions_of(m, pool, actions);
            image(m, &pool[*states], &actions, how, *threads)?
        }
        Step::Drop(a) => {
            pool[*a] = m.constant(false);
            return Ok(None);
        }
        Step::Collect => {
            m.collect_garbage();
            return Ok(None);
        }
    }))
}

struct Tally {
    /// Steps that made a function on every manager.
    made: usize,
    /// Steps that did not fit the budget with one-thread images.
    over: usize,
    /// Programs with a step that fitted it only with threaded images.
    only_threads: usize,
}

fn check(seed: u64, tally: &mut Tally) {
    let mut random = Random(seed);
    let bits = 4 + random.below(5);
    let steps = 30 + random.below(50);
    let budget = random
        .chance(75)
        .then(|| [20, 40, 80, 160, 320, 640, 1_280][random.below(7)]);
    let gc_threshold = random.chance(50).then_some(16);
    let program = program(&mut random, bits, steps);

    let manager = |budget: Option<usize>| {
        let mut config = Config::default();
        if let Some(budget) = budget {
            config = config.with_node_budget(budget);
        }
        if let Some(nodes) = gc_threshold {
            config = config.with_gc_threshold(nodes);
        }
        NativeManager::from_order((0..2 * bits).map(|v| format!("v{v}")), config)
            .expect("a manager")
    };
    let mut managers = [
        (manager(None), Images::ByDefinition),
        (manager(budget), Images::OneThread),
        (manager(budget), Images::Threads),
    ];
    let mut pools: Vec<Vec<Bdd>> = managers
        .iter()
        .map(|(m, _)| vec![m.constant(false), m.constant(true)])
        .collect();
    let all: Vec<Var> = (0..2 * bits).map(var).collect();
    let mut diverged = false;

    for (at, step) in program.iter().enumerate() {
        let place = format!("seed {seed}, step {at}");
        let mut outcomes = Vec::new();
        for ((m, how), pool) in managers.iter_mut().zip(&mut pools) {
            let outcome = run(m, pool, step, *how);
            if let Some(budget) = budget.filter(|_| *how != Images::ByDefinition) {
                assert!(m.stats().nodes <= budget, "{place}: over the budget");
            }
            outcomes.push(outcome);
        }
        let reference = outcomes[0].as_ref().expect("the reference has no budget");
        let Some(reference) = reference else {
            continue;
        };
        let expected = managers[0]
            .0
            .export_nodes(&all, &[reference])
            .expect("an export");
        for (index, outcome) in outcomes.iter().enumerate().skip(1) {
            match outcome {
                Ok(Some(f)) => {
                    let got = managers[index].0.export_nodes(&all, &[f]);
                    assert_eq!(got.as_ref(), Ok(&expected), "{place}: manager {index}");
                }
                Err(BddError::NodeBudgetExceeded { budget: reported }) => {
                    assert_eq!(Some(*reported), budget, "{place}");
                }
                other => panic!("{place}: manager {index} gave {other:?}"),
            }
        }
        let (one, several) = (outcomes[1].is_ok(), outcomes[2].is_ok());
        // Once a step has fitted the budget only on several threads, the
        // two managers hold different quantification cubes and what fits
        // in one says nothing about the other.
        assert!(
            several || !one || diverged,
            "{place}: fits the budget on one thread only"
        );
        if several && !one && !diverged {
            diverged = true;
            tally.only_threads += 1;
        }
        // The managers go on with the same live handles: a function that
        // one of them could not make is false on all three.
        let made = one && several;
        tally.made += usize::from(made);
        tally.over += usize::from(!one);
        for (outcome, ((m, _), pool)) in outcomes.into_iter().zip(managers.iter().zip(&mut pools)) {
            pool.push(match outcome {
                Ok(Some(f)) if made => f,
                _ => m.constant(false),
            });
        }
    }

    // Handles made before the first threaded image moved the nodes are
    // still the reference's functions.
    for index in 1..3 {
        for (f, reference) in pools[index].iter().zip(&pools[0]) {
            let expected = managers[0].0.export_nodes(&all, &[reference]);
            assert_eq!(
                managers[index].0.export_nodes(&all, &[f]),
                expected,
                "seed {seed}"
            );
        }
    }
    for (m, _) in &mut managers {
        m.collect_garbage();
    }
    if !diverged {
        assert_eq!(
            managers[2].0.stats().nodes,
            managers[1].0.stats().nodes,
            "seed {seed}: nodes held at the end"
        );
    }
}

#[test]
fn threaded_images_match_one_thread_on_random_programs() {
    let mut tally = Tally {
        made: 0,
        over: 0,
        only_threads: 0,
    };
    // `DIVE_BDD_FUZZ_SEEDS=N` runs the first N programs instead of 120.
    let seeds = std::env::var("DIVE_BDD_FUZZ_SEEDS")
        .ok()
        .and_then(|count| count.parse().ok())
        .unwrap_or(120);
    for seed in 0..seeds {
        check(seed, &mut tally);
    }
    // The programs make functions and run into the budget often enough to
    // test both.
    let Tally {
        made,
        over,
        only_threads,
    } = tally;
    assert!(
        made > 2_000 && over > 100 && only_threads < over / 10,
        "{made} made, {over} over the budget, {only_threads} only on threads"
    );
}
