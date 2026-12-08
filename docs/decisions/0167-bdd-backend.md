# 0167: A pure-Rust BDD back end for symbolic proofs

- **Status:** proposed
- **Date:** 2026-12-08

## Context

The symbolic checker is about 9,700 lines of Python (`scripts/symbolic/`) on
CUDD through the `dd` package. To ship in every installed dive it is being
ported to Rust (issue #1408). The owner has ruled out a CUDD FFI: the back end
must be pure Rust in our crates, under `unsafe_code = "forbid"`.

What the Python engine asks of CUDD is narrow:

- a fixed variable order, current and next bits interleaved; dynamic reordering
  is switched off everywhere;
- `and`, `or`, `not`, `equiv`, `ite`, and constant-time comparison with false;
- `and_exists` followed by a next-to-current rename, the hot path of `image`
  and `witness`;
- `let` as rename and as simultaneous substitution of functions; `exist`;
- `cube`, `pick`, `pick_iter`, `support`, `dag_size`, `level_of_var`;
- node traversal (`low`, `high`, `negated`, `var`) for the exact state count
  and for the `finite-state-predicate-v1` transfer format, which writes
  complement edges as negative references.

Models reach about 1,024 state bits, frontiers of 10^5 to 10^7 nodes, and are
run under memory limits of 0.5 to 2.5 GiB.

## Decision

1. **A leaf crate, `dive-bdd`, owns the decision-diagram layer.** It has no
   internal dependencies. Its `BddManager` trait covers exactly the operations
   above, with a node budget, a cancellation hook, an exact `BigUint` model
   count and import/export of the predicate node list. Every operation that
   can create nodes is fallible.
2. **Two back ends sit behind the trait until the headline-model race.**
   - `NativeManager`, in-house and safe: node arena, unique table, complement
     edges in CUDD's canonical form, computed cache, mark-and-sweep collection
     between operations, and an explicit-stack interpreter instead of
     recursion.
   - `OxiddManager`, the `oxidd` crate's complement-edge BDD, behind the cargo
     feature `oxidd` (MIT OR Apache-2.0; `default-features = false` with
     `manager-index`, `bcdd`, `apply-cache-direct-mapped`).
3. **The back end is chosen on these criteria**, measured by replaying the
   headline proof models against today's Python/CUDD run:
   - identical state counts and identical node counts for every transferred
     predicate;
   - wall time at most 1.5 times Python/CUDD;
   - peak RSS at most 1.25 times Python/CUDD;
   - pure Rust, no C in the build.
4. **`biodivine-lib-bdd` is not a candidate.** Each of its `Bdd` values owns a
   private node vector: there is no shared unique table, so equality is
   structural and frontier, reached set and relations duplicate their common
   nodes. It has no complement edges, so node counts and the transfer format
   cannot match CUDD's, and it substitutes one variable at a time.

## Evidence so far

Both back ends pass the same tests: random programs over at most 12 variables
against truth tables for every operation, the back ends against each other
(same sizes, same exported node lists), exact counts at 200 and 1,024
variables, node budget, cancellation, and 2,048 levels. A fixture written by
`induction.encode` on CUDD is imported and re-exported byte for byte with
CUDD's `dag_size` and the Python checker's state counts.

What oxidd lacks and the wrapper adds: support, DAG size, a model count over a
chosen variable list and the predicate export (this crate's own walks over
oxidd's nodes); rename (oxidd's general substitution with variables as
replacements). Cancellation is only polled between oxidd operations, and its
node budget is the capacity of a node store reserved at creation.

Synthetic race (`crates/dive-bdd/examples/bdd_race.rs` and `bdd_race.py`):
breadth-first reachability with one partitioned relation per action, image by
`and_exists` then rename. Best of three runs (two for size 11) on a Ryzen AI
Max+ 395 that other jobs were loading at the time, so read differences under
about 20% as noise. All three engines report the same state count and the
same node count for the reached set.

| Workload | Engine | Wall s | Peak RSS MiB | Peak nodes |
|---|---|---:|---:|---:|
| permutation 10 (3,628,800 states, 414 images) | Python/CUDD | 6.74 | 73 | 763,434 |
| | native | 2.71 | 86 | 1,051,201 |
| | oxidd | 1.50 | 118 | 1,051,257 |
| permutation 11 (39,916,800 states, 560 images) | Python/CUDD | 35.2 | 148 | 2,238,180 |
| | native | 29.8 | 85 | 1,291,835 |
| | oxidd | 21.9 | 125 | 1,291,897 |
| philosophers 48 (2.4 × 10^18 states, 7,056 images) | Python/CUDD | 7.79 | 108 | 775,698 |
| | native | 2.87 | 86 | 1,048,717 |
| | oxidd | 2.13 | 117 | 1,049,017 |
| permutation 11, 800,000-node budget, 2^18 cache | native | 31.7 | 25 | ≤ 800,000 |
| | oxidd | 22.5 | 35 | ≤ 800,000 |

Peak nodes include garbage awaiting collection, so they reflect each engine's
collection policy more than the workload. Both Rust back ends collect when the
node count has doubled past a threshold (2^20 by default); how often the
computed cache is lost to a collection moved these timings by a factor of two
to five, more than the choice of back end did.

## Verdict

Pending the headline-model race.

On the synthetic workloads both back ends meet the time criterion. oxidd is
1.3 to 1.8 times faster than the in-house engine. The in-house engine's peak
RSS is 0.6 to 1.2 times CUDD's; oxidd's is 0.8 to 1.6 times, over the limit on
permutation 10.

## Consequences

- The Rust port of the symbolic checker programs against `BddManager`, so the
  verdict changes a type parameter, not the port.
- A replay harness can load fixtures through `BddManager::from_order` and
  `import_nodes` without knowing the back end.
- Choosing oxidd adds 31 crates to the lock file (among them `parking_lot`, `rayon`
  and proc-macro helpers) with unsafe code inside them, a collector thread per
  manager, and recursion one frame per level: 2,048 levels overflow a 2 MiB
  stack in a debug build, so its operations need a thread with a large stack.
  oxidd also panics rather than returning an error on some misuse, which the
  wrapper has to keep unreachable.
- Choosing the in-house engine means owning about 1,300 lines of BDD code and
  its performance. It is the only one of the two that can be cancelled inside
  an operation.
- Neither back end reorders variables. If a model needs reordering, this
  decision is reopened.
