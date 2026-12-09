# Release 0.3.0 gains ledger

The measured wins of dive 0.3.0. Release notes, charts and the launch post
take their numbers from this page. Every row is backed by a committed record
in [`conformance/reports/perf/`](../../conformance/reports/perf/README.md).
The gates these rows serve are in [RELEASE.md](../RELEASE.md).

Standing is one of:

- `release`: measured on a quiet node on the release candidate, under the
  [release performance qualification](release-performance-plan.md).
- `directional`: a workstation or single engineering run. Good for steering,
  replaced by a `release` row before it is quoted in the release notes.

No row is `release` yet. Ratio is before divided by after. Times are whole
process wall seconds.

## Rust engine against Python/CUDD

`dive-bdd`, the in-house Rust decision-diagram engine
([ADR 0167](../decisions/0167-bdd-backend.md)), replays the same exported
fixtures as the Python/CUDD worker and returns the same counts and depth on
every rung. Before is CUDD at one thread; after is `dive-bdd` at the listed
thread count.

Record: `2026-12-08-symbolic-replay-race.json`. Host: shared Ryzen AI MAX+ 395
workstation, CPUs 8 to 15, best of three runs under 60 s and one run above.

<!-- gains:replay -->
| Workload (rung) | CUDD | dive-bdd | Ratio | Threads | CUDD peak RSS, MiB | dive-bdd peak RSS, MiB | Standing |
|---|---:|---:|---:|---:|---:|---:|---|
| KVS Small (`kvs-small`) | 1.01 s | 0.22 s | 4.6x | 1 | 73 | 37 | directional |
| KVS Medium (`kvs-medium`) | 0.26 s | 0.04 s | 6.5x | 1 | 53 | 12 | directional |
| KVS Large (`kvs-large`) | 31.81 s | 6.36 s | 5.0x | 1 | 614 | 303 | directional |
| KVS Large (`kvs-large`) | 31.81 s | 5.06 s | 6.3x | 4 | 614 | 278 | directional |
| KVS Large (`kvs-large`) | 31.81 s | 4.56 s | 7.0x | 8 | 614 | 319 | directional |
| KVS, 7 keys, 2 txns (`kvs-2tx-7`) | 22.33 s | 1.34 s | 17x | 1 | 184 | 152 | directional |
| KVS, 4 keys, 3 txns (`kvs-3tx-4`) | 294.20 s | 88.93 s | 3.3x | 1 | 609 | 491 | directional |
| KVS, 4 keys, 3 txns (`kvs-3tx-4`) | 294.20 s | 67.82 s | 4.3x | 4 | 609 | 491 | directional |
| KVS, 4 keys, 3 txns (`kvs-3tx-4`) | 294.20 s | 66.21 s | 4.4x | 8 | 609 | 724 | directional |
| TCommit, 64 managers (`tcommit-64`) | 4.64 s | 0.28 s | 17x | 1 | 108 | 71 | directional |
| TCommit, 128 managers (`tcommit-128`) | 153.64 s | 4.99 s | 31x | 1 | 366 | 416 | directional |
| TCommit, 128 managers (`tcommit-128`) | 153.64 s | 3.65 s | 42x | 4 | 366 | 239 | directional |
| TCommit, 128 managers (`tcommit-128`) | 153.64 s | 3.53 s | 44x | 8 | 366 | 244 | directional |
| TCommit, 160 managers (`tcommit-160`) | 578.64 s | 10.66 s | 54x | 1 | 630 | 478 | directional |
| TCommit, 160 managers (`tcommit-160`) | 578.64 s | 10.58 s | 55x | 4 | 630 | 254 | directional |
| TCommit, 160 managers (`tcommit-160`) | 578.64 s | 9.70 s | 60x | 8 | 630 | 266 | directional |
| EWD998, 3 nodes (`ewd998-3`) | 2.25 s | 0.77 s | 2.9x | 1 | 74 | 83 | directional |
| EWD998, 4 nodes (`ewd998-4`) | 149.08 s | 45.51 s | 3.3x | 1 | 1,182 | 951 | directional |
| EWD998, 4 nodes (`ewd998-4`) | 149.08 s | 48.03 s | 3.1x | 4 | 1,182 | 1,068 | directional |
| EWD998, 4 nodes (`ewd998-4`) | 149.08 s | 79.33 s | 1.9x | 8 | 1,182 | 1,212 | directional |
| EmergencyCall f3 (`emergency-f3`) | 0.52 s | 0.12 s | 4.3x | 1 | 63 | 23 | directional |
| EmergencyCall full Init (`emergency-full`) | 134.21 s | 75.71 s | 1.8x | 1 | 1,176 | 964 | directional |
| EmergencyCall full Init (`emergency-full`) | 134.21 s | 39.72 s | 3.4x | 4 | 1,176 | 1,035 | directional |
| EmergencyCall full Init (`emergency-full`) | 134.21 s | 30.54 s | 4.4x | 8 | 1,176 | 1,085 | directional |
| EmergencyCall local-1 (`emergency-local-1`) | 419.99 s | 181.77 s | 2.3x | 1 | 1,215 | 997 | directional |
| EmergencyCall local-1 (`emergency-local-1`) | 419.99 s | 98.36 s | 4.3x | 4 | 1,215 | 1,232 | directional |
| EmergencyCall local-1 (`emergency-local-1`) | 419.99 s | 76.98 s | 5.5x | 8 | 1,215 | 1,455 | directional |
| EmergencyCall local-3 (`emergency-local-3`) | 1,436.01 s | 677.82 s | 2.1x | 1 | 2,354 | 1,543 | directional |
| EmergencyCall local-3 (`emergency-local-3`) | 1,436.01 s | 231.29 s | 6.2x | 8 | 2,354 | 2,399 | directional |
<!-- /gains:replay -->

EWD998 at four nodes is the one rung that gets slower with threads; eight
threads take 79.33 s against 45.51 s at one.

Record keys: each element of `rows` has `rung`, `engine`, `wall_s` and
`peak_rss_kib`. Before is the row with `engine` `cudd`; after is `native`,
`native-t4` or `native-t8` for 1, 4 and 8 threads. `wall_vs_cudd` is the
inverse of the ratio here. `distinct`, `generated` and `depth` hold the counts,
and `same_counts_as_cudd` the agreement. The `oxidd` rows are the candidate
ADR 0167 did not choose.

## Scale ladder end to end (gate Y2)

The Rust engine against Python/CUDD on the rows of
`scripts/perf/release/y2-manifest.json`, through `dive check`, at 1, 4 and 8
threads. `scripts/perf/release/records/gains.py y2 RUST-RECORD --python
2026-12-09-y2-python-8f07a726.json --write` fills this table once the Rust
engine has a Y2 record.

<!-- gains:y2 -->
<!-- /gains:y2 -->

### Python/CUDD reference on the reference host

The Python/CUDD worker at one thread on a quiet c7i.metal-24xl (SMT and turbo
off, 2.4 GHz), one process at a time, from `main` at `8f07a7261`. Every row's
distinct, generated and depth (or proof result) equal the manifest's. These are
the Python figures the Rust rows compare against. Earlier figure is the
manifest's recorded Python baseline, from the 0.2 cycle's worker.

Record: `2026-12-09-y2-python-8f07a726.json`.

| Workload | Python, this run | Peak RSS, MiB | Earlier figure | Earlier host |
|---|---:|---:|---:|---|
| KVS Small: 2 keys, 2 values, 3 transactions (`kvs-small`) | 1.50 s | 80 | 4.01 s | shared Ryzen AI MAX+ 395 workstation |
| KVS Medium: 3 keys, 3 values, 2 transactions (`kvs-medium`) | 0.55 s | 61 | 0.38 s | shared Ryzen AI MAX+ 395 workstation |
| KVS Large: 3 keys, 2 values, 3 transactions (`kvs-large`) | 26.69 s | 621 | 133.90 s | c7i.metal-24xl |
| KVS Medium + one key: 4 keys, 3 values, 2 transactions (`kvs-medium-k4`) | 1.45 s | 81 | 3.68 s | shared Ryzen AI MAX+ 395 workstation |
| KVS Medium + two keys: 5 keys, 3 values, 2 transactions (`kvs-medium-k5`) | 3.51 s | 117 | 13.97 s | shared Ryzen AI MAX+ 395 workstation |
| KVS Large + one value: 3 keys, 3 values, 3 transactions (`kvs-large-v3`) | 54.03 s | 634 | 248.44 s | shared Ryzen AI MAX+ 395 workstation |
| KVS Medium grown to 7 keys (2 transactions), with transaction symmetry (`kvs-2tx-7`) | 16.98 s | 192 | 85.60 s | c7i.metal-24xl |
| KVS Large grown to 4 keys (3 transactions) (`kvs-3tx-4`) | 229.62 s | 616 | 303.49 s | c7i.4xlarge |
| KVS Large grown to 5 keys (3 transactions) (`kvs-3tx-5`) | 1,108.95 s | 631 | 1,431.39 s | c7i.4xlarge |
| TCommit, 160 managers (`tcommit-160`) | 367.73 s | 631 | 591.76 s | c7i.4xlarge |
| TCommit, 256 managers (`tcommit-256`) | 3,148.80 s | 581 | 4,543.95 s | c7i.4xlarge |
| TCommit, 1000 managers, inductive safety proof (`tcommit-1000-induction`) | 84.08 s | 582 | 99.01 s | c7i.4xlarge |
| EmergencyCall f3 (`emergency-f3`) | 1.00 s | 82 | 0.80 s | c7i.4xlarge |
| EmergencyCall full Init (`emergency-full`) | 94.14 s | 878 | 108.18 s | c7i.4xlarge |
| EmergencyCall, one extra local emergency number (`emergency-local-1`) | 337.97 s | 1,254 | 333.94 s | c7i.4xlarge |
| EmergencyCall, one extra ordinary number (`emergency-ordinary-1`) | 246.71 s | 1,275 | 261.94 s | c7i.4xlarge |
| EmergencyCall, two extra local emergency numbers (`emergency-local-2`) | 644.11 s | 1,399 | 683.73 s | c7i.4xlarge |
| EmergencyCall, three extra local emergency numbers (`emergency-local-3`) | 1,203.46 s | 2,482 | 1,262.70 s | c7i.4xlarge |
| EWD998 ring, 3 nodes, invariants and both temporal properties (`ewd998-3`) | 2.21 s | 110 | 2.74 s | r7i.4xlarge |
| EWD998 ring, 4 nodes, invariants and both temporal properties (`ewd998-4`) | 101.70 s | 1,178 | 143.50 s | r7i.4xlarge |

Not measured here: `kvs-3tx-6`, `kvs-3tx-7` and `ewd998-5` keep their earlier
figures until a later session runs them on this host type; `kvs-2tx-7-raw` and
`tcommit-3` to `tcommit-128` were already measured on it; the MongoRaft and
AsyncRaft induction rows have no Rust path.

## Baseline: what the Python/CUDD worker reached in the 0.2 cycle

These are the scale results the Rust engine must reproduce for gate Y2, with
the same counts and independently replayed verdicts. The symbolic worker ran
at one thread.
They are `directional`: single engineering runs of the Python worker, except
the two three-run medians.

| Workload | Compared | Before | After | Ratio | Host | Record and keys |
|---|---|---|---|---:|---|---|
| KVS Large, 594,616,815 distinct states, depth 30 | symbolic against TLC at 1 and 8 workers | TLC stopped at the 600 s limit, at depth 16 with 1 worker and depth 20 with 8 | complete in 133.90 s, 607 MiB | over 4.4x, TLC unfinished | c7i.metal-24xl | `2026-11-20-kvs-large-reference.json`: `cells.symbolic-1`, `cells.tlc-1`, `cells.tlc-8` |
| KVS, 7 keys, 3 txns, 503,442,490,368,989,477,835 symmetry classes, depth 58 | symbolic alone | none; no explicit search reaches it | complete in 11,650.37 s, 2,266 MiB | | c7i.4xlarge | `2026-11-20-isolated-symbolic-growth.json`: `seven_key_three_transaction_growth.observed` |
| KVS, 7 keys, 2 txns, 80,269,130,471,718,912 symmetry classes, depth 42 | symbolic alone | none | complete in 85.60 s, median of 3 | | c7i.metal-24xl | `2026-11-20-isolated-symbolic-growth.json`: `rows[0]` |
| EmergencyCall full Init, 49,911,672,768 distinct states, depth 44 | symbolic alone | none | complete in 108.18 s, 878 MiB | | c7i.4xlarge | `2026-11-21-source-whole-values.json`: `full` |
| EmergencyCall local-3, 1,400,862,255,552 distinct states, depth 44 | symbolic alone | none | complete in 1,262.70 s, 2,482 MiB | | c7i.4xlarge | `2026-11-21-source-whole-growth.json`: `rows[2]` |
| TCommit, 128 managers, about 1.18 x 10^61 states, depth 257 | symbolic alone | none | complete in 153.22 s, median of 3 | | c7i.metal-24xl | `2026-11-20-isolated-symbolic-growth.json`: `rows[5]` |
| TCommit, 160 managers, about 2.18 x 10^76 states, depth 321 | symbolic alone | none | complete in 591.76 s, 631 MiB | | c7i.4xlarge | `2026-11-21-wide-source-induction.json`: `full_original_160.observed` |
| TCommit, 256 managers, about 1.39 x 10^122 states, depth 513 | symbolic alone | none | complete in 4,543.95 s, 582 MiB | | c7i.4xlarge | `2026-11-21-wide-source-induction.json`: `full_original_256_extended.observed` |
| TCommit, 1,000 managers, inductive safety proof | symbolic alone | none | proved in 99.01 s, 584 MiB | | c7i.4xlarge | `2026-11-21-wide-source-induction.json`: `final_original.T1000` |

In each named object the time is `wall_seconds` or `wall_s` and the memory is
`peak_rss_kib`; the counts are `distinct`, `generated` and `depth`, or the
`_decimal` strings where they exceed 64 bits. The TLC stop depths are the last
element of `cells.tlc-1.samples` and `cells.tlc-8.samples`.
[large-models.md](large-models.md) explains each result.

## Rows the release campaign fills

Each becomes one or more `release` rows above, with its record, when the
campaign has run on the candidate.

| Target | Gate | Compared | Baseline record |
|---|---|---|---|
| Scale ladder at 1, 4 and 8 threads: the replay rungs and the baseline rows above, end to end through `dive check` | Y2 | Rust engine against Python/CUDD, and against TLC where TLC finishes | `2026-12-08-symbolic-replay-race.json` and the baseline records above |
| The 46-configuration Apalache/Manyan panel (#1299) | Y4 | dive against Apalache and Manyan, same limits | `2026-11-22-bounded-peers.json` |
| R2 explicit-engine set | R2 | Core against TLC, and Core now against 0.2.0 | `2026-11-27-r2-procedure-5bb88063.json` |
| D7 on macOS arm64 | informational | Core against TLC on the Mac | `2026-11-18-release-d7-macos-08a14fba.json` |
| Sail S7 with symbolic rechecks | R7 | Sail with dive against a fresh TLC per check | `2026-11-28-release-s7-sail-vs-tlc-f01027f6.json` |
