//! Finite relational model of the three pinned KVS configurations.
//!
//! A hand translation of `specifications/KeyValueStore` of the pinned
//! Examples checkout: snapshot-isolated transactions over a key-value
//! store. It closes the reachable states, checks `TypeInvariant` and
//! `TxLifecycle` on them, counts states and generated occurrences up to the
//! configured transaction symmetry, and requires the counts to equal the
//! transaction-history formula and, for Small and Medium, the TLC golden.
//! Ported from `scripts/symbolic/kvs_symbolic.py` and
//! `scripts/symbolic/kvs_history.py`; it prints the same row, except that
//! `backend` names this engine.
//!
//! ```sh
//! cargo run --release -p dive-symbolic --example kvs_hand -- \
//!     KEY_VALUE_STORE_DIRECTORY Large --image-threads 4
//! ```

use std::ffi::OsString;
use std::fmt::{self, Write as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use dive_bdd::ImageAction;
use dive_symbolic::bdd::{Bdd, Bit, Manager};
use dive_symbolic::model::Counts;
use dive_symbolic::pyjson::{self, Json};
use dive_symbolic::{Error, Limits, count};
use num_bigint::BigUint;
use num_traits::{One, Zero};
use sha2::{Digest, Sha256};

/// One pinned configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    /// The name in `MCKVSSafety<name>.cfg`.
    pub name: &'static str,
    /// The number of keys.
    pub keys: u32,
    /// The number of values, not counting `NoVal`.
    pub values: u64,
    /// The number of transaction identifiers.
    pub tx: usize,
    /// Whether the configuration declares the transactions symmetric.
    pub symmetry: bool,
    /// The SHA-256 of the configuration file.
    pub cfg: &'static str,
}

/// The pinned configurations.
pub const CONFIGS: [Config; 3] = [
    Config {
        name: "Small",
        keys: 2,
        values: 2,
        tx: 3,
        symmetry: false,
        cfg: "2360ddff6cac82d84a7077e35cd5e77e7acf81a5d37fc37bc10f335082854103",
    },
    Config {
        name: "Medium",
        keys: 3,
        values: 3,
        tx: 2,
        symmetry: true,
        cfg: "d3272277738dce3a0f0c16480e96870a1630c9ea1fb7e64fdca0f0763fc7a629",
    },
    Config {
        name: "Large",
        keys: 3,
        values: 2,
        tx: 3,
        symmetry: true,
        cfg: "c1f414a1caf84df31089ecb569de0dd6b835fad640f7545b2b7b239b7aad7964",
    },
];

/// The modules of the model, with their SHA-256.
const MODULES: [(&str, &str); 2] = [
    (
        "MCKVS.tla",
        "4d66a40abeb29558b473770b736dc1bd16c841d9ac847b4644b36cd47d8c8962",
    ),
    (
        "KeyValueStore.tla",
        "0306e7659212ef214fdb40012f1f24a78b25669292a80127c815da5eec466b07",
    ),
];

/// The TLC goldens of the model, by configuration file.
const GOLDEN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../conformance/golden/tlc-2026.10.06.014338/examples/specifications/KeyValueStore"
);

/// What the row's `backend` says. The Python original ends in `CUDD`.
pub const BACKEND: &str = "hand-translated KVS transition relation / dive-bdd";

const USAGE: &str = "usage: kvs_hand MODEL_DIRECTORY {Small,Medium,Large} [--image-threads N]";

/// Why a run did not print its row.
#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    /// The command line is malformed.
    Usage(String),
    /// A source is missing or differs, or a check does not hold. The text
    /// is the message of the Python original.
    Check(String),
    /// The engine stopped or found a bug in itself.
    Engine(Error),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage(text) | Self::Check(text) => f.write_str(text),
            Self::Engine(error) => error.fmt(f),
        }
    }
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Self::Engine(error)
    }
}

/// Whether `left` and `right` share a state.
fn meet(m: &mut Manager, left: &Bdd, right: &Bdd) -> Result<bool, Error> {
    let both = m.and(left, right)?;
    Ok(!m.is_false(&both))
}

fn failed<T>(text: impl Into<String>) -> Result<T, Failure> {
    Err(Failure::Check(text.into()))
}

/// Checks that the file at `path` has the SHA-256 `expected`.
///
/// # Errors
///
/// [`Failure::Check`] if the file cannot be read or differs.
pub fn check_pin(path: &Path, expected: &str) -> Result<(), Failure> {
    let name = path
        .file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy();
    let bytes = std::fs::read(path).map_err(|error| Failure::Check(format!("{name}: {error}")))?;
    let mut text = String::with_capacity(64);
    for byte in Sha256::digest(&bytes) {
        // Writing to a String cannot fail.
        let _ = write!(text, "{byte:02x}");
    }
    if text == expected {
        Ok(())
    } else {
        failed(format!("unexpected source for {name}"))
    }
}

/// `n` choose `k`.
fn comb(n: &BigUint, k: u64) -> BigUint {
    let mut result = BigUint::one();
    for i in 0..k {
        if *n < BigUint::from(i) + 1_u8 {
            return BigUint::zero();
        }
        // Each prefix is itself a binomial coefficient, so the division is exact.
        result = result * (n - i) / (i + 1);
    }
    result
}

fn factorial(n: u64) -> BigUint {
    (1..=n).map(BigUint::from).product()
}

/// The distinct and generated counts of the KVS relation in closed form:
/// an independent count using nested missed-key sets ordered by time of
/// opening.
///
/// For one key, an unwritten, unmissed snapshot equals the current store.
/// A written snapshot can be any value including `NoVal`. A missed key can
/// also have any unwritten snapshot. When all transactions are open the
/// youngest cannot have missed a commit: a committer would have closed.
///
/// Nested missed sets of cardinalities `i <= j` admit `C(K-i, j-i)` choices
/// for the larger set once the smaller one is fixed. The remaining factors
/// depend only on those cardinalities and the lengths of equal-size runs.
/// Grouping chains this way keeps the original multiplicity for each key.
///
/// # Errors
///
/// [`Failure::Check`] for an empty domain or a transition count that is
/// not an integer.
pub fn transaction_history_counts(
    keys: u32,
    values: u64,
    tx: u64,
    symmetry: bool,
) -> Result<Counts, Failure> {
    if keys < 1 || values < 1 || tx < 1 {
        return failed("the KVS count needs nonempty key, value and transaction domains");
    }
    let alphabet = BigUint::from(values) + 1_u8;
    let key_count = BigUint::from(keys);
    let mut distinct = BigUint::zero();
    // Generated occurrences times 2^keys: each closable term is a multiple
    // of 2^-missed. Init is the first occurrence.
    let mut generated = BigUint::one() << keys;
    for opened in 0..=tx {
        // The nondecreasing sequences of `opened` sizes in 0..=keys.
        let mut sizes = vec![0_u32; usize::try_from(opened).unwrap_or(usize::MAX)];
        loop {
            if opened < tx || sizes.first() == Some(&0) {
                // Equal sizes in a nested chain imply identical masks. To grow a
                // mask from i to j elements choose its j-i new keys among K-i.
                let mut groups: Vec<(u32, u64)> = Vec::new();
                for &size in &sizes {
                    match groups.last_mut() {
                        Some((last, run)) if *last == size => *run += 1,
                        _ => groups.push((size, 1)),
                    }
                }
                let mut configurations = alphabet.pow(keys);
                let mut previous = 0;
                for &(size, _) in &groups {
                    configurations *=
                        comb(&BigUint::from(keys - previous), u64::from(size - previous));
                    previous = size;
                }
                if !symmetry {
                    configurations *= comb(&BigUint::from(tx), opened) * factorial(opened);
                    for &(_, run) in &groups {
                        configurations /= factorial(run);
                    }
                }
                let mut closable = BigUint::zero();
                for &(missed, run) in &groups {
                    let kinds =
                        (&alphabet * 2_u8).pow(missed) * (&alphabet + 1_u8).pow(keys - missed);
                    configurations *= if symmetry {
                        comb(&(&kinds + run - 1_u8), run)
                    } else {
                        kinds.pow(u32::try_from(run).unwrap_or(u32::MAX))
                    };
                    // Among local states with the same mask, each missed key is
                    // written half the time. Equal-mask multisets treat all local
                    // states symmetrically, so this also gives their mean count.
                    closable += BigUint::from(run) << (keys - missed);
                }
                // Open or Rollback once per id, plus writes and conflict-free Close.
                let steps = BigUint::from(tx) + BigUint::from(opened) * &key_count * values;
                generated += &configurations * ((steps << keys) + closable);
                distinct += configurations;
            }
            let Some(at) = sizes.iter().rposition(|&size| size < keys) else {
                break;
            };
            let next = sizes[at] + 1;
            sizes[at..].fill(next);
        }
    }
    let unit = BigUint::one() << keys;
    if !(&generated % &unit).is_zero() {
        return failed("nonintegral transition count");
    }
    Ok(Counts {
        distinct,
        generated: generated >> keys,
    })
}

/// The bits of one transaction's view of one key.
struct Local {
    snap: Vec<Bit>,
    written: Bit,
    missed: Bit,
}

/// The finite relation of one configuration.
pub struct Model {
    m: Manager,
    threads: usize,
    variables: Vec<Bit>,
    roles: Vec<Vec<Bit>>,
    type_ok: Bdd,
    lifecycle: Bdd,
    actions: Vec<ImageAction<Bdd>>,
    initial: Bdd,
}

impl Model {
    /// The relation over `keys` keys, `values` values besides `NoVal` and
    /// `tx` transactions. Images run on up to `threads` threads; the result
    /// is the same for every thread count.
    ///
    /// # Errors
    ///
    /// An engine stop.
    #[allow(
        clippy::too_many_lines,
        reason = "one constructor, in the order of the Python original"
    )]
    pub fn new(keys: u32, values: u64, tx: usize, threads: usize) -> Result<Self, Error> {
        let width = values.bit_width();
        let mut names: Vec<String> = Vec::new();
        let mut roles = vec![Vec::new(); tx];
        let mut field = |name: String, role: Option<usize>| {
            let bit = Bit(u32::try_from(names.len()).unwrap_or(u32::MAX));
            names.push(name);
            if let Some(role) = role {
                roles[role].push(bit);
            }
            bit
        };
        let active: Vec<Bit> = (0..tx)
            .map(|t| field(format!("active{t}"), Some(t)))
            .collect();
        let mut groups: Vec<(Vec<Bit>, Vec<Local>)> = Vec::new();
        for k in 0..keys {
            let store = (0..width).map(|i| field(format!("s{k}_{i}"), None));
            let store: Vec<Bit> = store.collect();
            let mut local = Vec::new();
            for t in 0..tx {
                let snap = (0..width).map(|i| field(format!("x{k}_{t}_{i}"), Some(t)));
                local.push(Local {
                    snap: snap.collect(),
                    written: field(format!("w{k}_{t}"), Some(t)),
                    missed: field(format!("m{k}_{t}"), Some(t)),
                });
            }
            groups.push((store, local));
        }
        let limits = Limits::default().with_memory_estimate(512 << 20);
        let mut m = Manager::with_bits(names.iter().map(String::as_str), &limits)?;
        let variables: Vec<Bit> = (0..m.pairs()).map(Bit).collect();
        let (truth, never) = (m.constant(true), m.constant(false));
        let functions = |m: &mut Manager, bits: &[Bit]| -> Result<Vec<Bdd>, Error> {
            bits.iter().map(|&bit| m.current(bit)).collect()
        };

        let (mut type_ok, mut lifecycle) = (truth.clone(), truth.clone());
        for (store, local) in &groups {
            let store = functions(&mut m, store)?;
            for (t, view) in local.iter().enumerate() {
                let snap = functions(&mut m, &view.snap)?;
                let (w, missed) = (m.current(view.written)?, m.current(view.missed)?);
                let open = m.current(active[t])?;
                let mut same = truth.clone();
                for (a, c) in snap.iter().zip(&store) {
                    let equal = m.equiv(a, c)?;
                    same = m.and(&same, &equal)?;
                }
                let mut idle = m.encoding(&snap, 0)?;
                for flag in [&w, &missed] {
                    let clear = m.not(flag)?;
                    idle = m.and(&idle, &clear)?;
                }
                let closed = m.or(&open, &idle)?;
                lifecycle = m.and(&lifecycle, &closed)?;
                let mut live = m.not(&open)?;
                for term in [&same, &w, &missed] {
                    live = m.or(&live, term)?;
                }
                lifecycle = m.and(&lifecycle, &live)?;
                let typed = m.domain(&snap, values)?;
                type_ok = m.and(&type_ok, &typed)?;
            }
            let typed = m.domain(&store, values)?;
            type_ok = m.and(&type_ok, &typed)?;
        }

        let mut actions = Vec::new();
        for t in 0..tx {
            let open = m.current(active[t])?;
            let (mut opened, mut rollback, mut close) = (Vec::new(), Vec::new(), Vec::new());
            let mut clean = open.clone();
            for (store, local) in &groups {
                let view = &local[t];
                let snap = functions(&mut m, &view.snap)?;
                let w = m.current(view.written)?;
                let missed = m.current(view.missed)?;
                let conflict = m.and(&w, &missed)?;
                let conflict = m.not(&conflict)?;
                clean = m.and(&clean, &conflict)?;
                let copy: Vec<(Bit, Bdd)> = (view.snap.iter().copied())
                    .zip(functions(&mut m, store)?)
                    .collect();
                opened.push(m.assignment(&copy)?);
                let reset: Vec<(Bit, Bdd)> = (view.snap.iter())
                    .chain([&view.written, &view.missed])
                    .map(|&bit| (bit, never.clone()))
                    .collect();
                rollback.push(m.assignment(&reset)?);
                let mut commit = reset;
                for (&bit, x) in store.iter().zip(&snap) {
                    let kept = m.current(bit)?;
                    commit.push((bit, m.ite(&w, x, &kept)?));
                }
                for (other, theirs) in local.iter().enumerate() {
                    if other != t {
                        let flag = m.current(theirs.missed)?;
                        let overwritten = m.or(&flag, &w)?;
                        let running = m.current(active[other])?;
                        commit.push((theirs.missed, m.ite(&running, &overwritten, &never)?));
                    }
                }
                close.push(m.assignment(&commit)?);
                // Exactly one enabled write per new value different from the snapshot.
                // Zero denotes NoVal (Remove), the other targets are Add/Update.
                for v in 0..=values {
                    let mut updates: Vec<(Bit, Bdd)> = (view.snap.iter().zip(0_u32..))
                        .map(|(&bit, i)| (bit, m.constant(v >> i & 1 == 1)))
                        .collect();
                    updates.push((view.written, truth.clone()));
                    let unchanged = m.encoding(&snap, v)?;
                    let changed = m.not(&unchanged)?;
                    actions.push(ImageAction {
                        guard: m.and(&open, &changed)?,
                        parts: vec![m.assignment(&updates)?],
                    });
                }
            }
            let on = m.assignment(&[(active[t], truth.clone())])?;
            let off = m.assignment(&[(active[t], never.clone())])?;
            opened.push(on);
            rollback.push(off.clone());
            close.push(off);
            actions.push(ImageAction {
                guard: m.not(&open)?,
                parts: opened,
            });
            actions.push(ImageAction {
                guard: open,
                parts: rollback,
            });
            actions.push(ImageAction {
                guard: clean,
                parts: close,
            });
        }
        let origin: Vec<(Bit, bool)> = variables.iter().map(|&bit| (bit, false)).collect();
        let initial = m.cube(&origin)?;
        Ok(Self {
            m,
            threads,
            variables,
            roles,
            type_ok,
            lifecycle,
            actions,
            initial,
        })
    }

    /// The reachable states and the depth of the search.
    ///
    /// # Errors
    ///
    /// [`Failure::Check`] for a reachable invariant violation or deadlock,
    /// or an engine stop.
    pub fn explore(&mut self) -> Result<(Bdd, u64), Failure> {
        let m = &mut self.m;
        let invariant = m.and(&self.type_ok, &self.lifecycle)?;
        let broken = m.not(&invariant)?;
        let enabled = m.any(self.actions.iter().map(|action| &action.guard))?;
        let stuck = m.not(&enabled)?;
        let mut reached = self.initial.clone();
        let mut frontier = self.initial.clone();
        let mut depth = 1;
        loop {
            if meet(m, &frontier, &broken)? {
                return failed("reachable invariant violation");
            }
            let successors = m.image(&frontier, &self.actions, self.threads)?;
            if meet(m, &frontier, &stuck)? {
                return failed("reachable deadlock");
            }
            let seen = m.not(&reached)?;
            frontier = m.and(&successors, &seen)?;
            if m.is_false(&frontier) {
                return Ok((reached, depth));
            }
            depth += 1;
            reached = m.or(&reached, &frontier)?;
        }
    }

    /// The distinct and generated counts of `states`, up to transaction
    /// renaming when `symmetry` is set, with Init as one occurrence.
    ///
    /// # Errors
    ///
    /// An engine stop, or [`Error::Bug`] for an incomplete orbit.
    pub fn counts(&mut self, states: &Bdd, symmetry: bool) -> Result<Counts, Error> {
        let guards: Vec<&Bdd> = self.actions.iter().map(|action| &action.guard).collect();
        count::orbit_counts(
            &mut self.m,
            &self.variables,
            &self.roles,
            &guards,
            states,
            symmetry,
            &BigUint::one(),
        )
    }

    /// The nodes of `f`, counting the terminal.
    ///
    /// # Errors
    ///
    /// [`Error::Bug`] for a handle of another manager.
    pub fn dag_size(&self, f: &Bdd) -> Result<usize, Error> {
        self.m.dag_size(f)
    }
}

/// The result of one configuration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    /// The configuration name.
    pub model: &'static str,
    /// Distinct and generated counts.
    pub counts: Counts,
    /// The depth of the search.
    pub depth: u64,
    /// The nodes of the reachable set.
    pub reachable_bdd_nodes: usize,
}

impl Outcome {
    /// The row the example prints.
    #[must_use]
    pub fn row(&self) -> Json {
        Json::object([
            ("model", Json::from(self.model)),
            ("distinct", Json::from(self.counts.distinct.clone())),
            ("generated", Json::from(self.counts.generated.clone())),
            ("depth", Json::from(self.depth)),
            ("reachable_bdd_nodes", Json::from(self.reachable_bdd_nodes)),
            (
                "invariants",
                Json::from(vec!["TypeInvariant", "TxLifecycle"]),
            ),
            ("backend", Json::from(BACKEND)),
        ])
    }
}

/// Explores `config` and requires its counts to equal the closed form.
///
/// # Errors
///
/// [`Failure::Check`] for a violated invariant, a deadlock or a count that
/// differs from [`transaction_history_counts`]; or an engine stop.
pub fn solve(config: &Config, threads: usize) -> Result<Outcome, Failure> {
    let mut model = Model::new(config.keys, config.values, config.tx, threads)?;
    let (reached, depth) = model.explore()?;
    let counts = model.counts(&reached, config.symmetry)?;
    let tx = u64::try_from(config.tx).unwrap_or(u64::MAX);
    if counts != transaction_history_counts(config.keys, config.values, tx, config.symmetry)? {
        return failed("symbolic and transaction-history counts disagree");
    }
    Ok(Outcome {
        model: config.name,
        counts,
        depth,
        reachable_bdd_nodes: model.dag_size(&reached)?,
    })
}

/// Requires `outcome` to equal the TLC golden in `text`.
///
/// # Errors
///
/// [`Failure::Check`] (`pinned oracle disagreement`) when the verdict or a
/// count differs or the golden cannot be read.
pub fn check_golden(outcome: &Outcome, text: &str) -> Result<(), Failure> {
    let golden: serde_json::Value = serde_json::from_str(text)
        .map_err(|error| Failure::Check(format!("unreadable golden: {error}")))?;
    let result = &golden["result"];
    let count = |name: &str| result["counts"][name].as_u64().map(BigUint::from);
    if result["verdict"].as_str() == Some("success")
        && count("distinct_states").as_ref() == Some(&outcome.counts.distinct)
        && count("states_generated").as_ref() == Some(&outcome.counts.generated)
        && result["counts"]["depth"].as_u64() == Some(outcome.depth)
    {
        Ok(())
    } else {
        failed("pinned oracle disagreement")
    }
}

fn run(arguments: Vec<OsString>) -> Result<String, Failure> {
    let usage = |text: String| Failure::Usage(text);
    let mut positional = Vec::new();
    let mut threads = 1;
    let mut arguments = arguments.into_iter();
    while let Some(argument) = arguments.next() {
        let text = argument.to_str().unwrap_or_default();
        let value = if text == "--image-threads" {
            arguments.next()
        } else if let Some(value) = text.strip_prefix("--image-threads=") {
            Some(OsString::from(value))
        } else if text.starts_with("--") {
            return Err(usage(format!("unknown option {text}")));
        } else {
            positional.push(argument);
            continue;
        };
        threads = value
            .as_deref()
            .and_then(|value| value.to_str()?.parse().ok())
            .filter(|threads| (1..=64).contains(threads))
            .ok_or_else(|| usage("--image-threads takes a count from 1 to 64".to_owned()))?;
    }
    let [directory, size] = <[OsString; 2]>::try_from(positional)
        .map_err(|_| usage("give the model directory and a size".to_owned()))?;
    let config = (CONFIGS.iter())
        .find(|config| size.to_str() == Some(config.name))
        .ok_or_else(|| usage("the size is Small, Medium or Large".to_owned()))?;
    let directory = PathBuf::from(directory);
    for (name, expected) in MODULES {
        check_pin(&directory.join(name), expected)?;
    }
    let cfg = format!("MCKVSSafety{}.cfg", config.name);
    check_pin(&directory.join(&cfg), config.cfg)?;
    let outcome = solve(config, threads)?;
    if config.name != "Large" {
        let path = Path::new(GOLDEN).join(format!("{cfg}.json"));
        let text = std::fs::read_to_string(&path)
            .map_err(|error| Failure::Check(format!("{}: {error}", path.display())))?;
        check_golden(&outcome, &text)?;
    }
    Ok(pyjson::dumps(&outcome.row())?)
}

fn main() -> ExitCode {
    match run(std::env::args_os().skip(1).collect()) {
        Ok(row) => {
            println!("{row}");
            ExitCode::SUCCESS
        }
        Err(Failure::Usage(text)) => {
            eprintln!("{USAGE}\nerror: {text}");
            ExitCode::from(2)
        }
        Err(failure) => {
            eprintln!("error: {failure}");
            ExitCode::FAILURE
        }
    }
}
