# Release 0.3.0: symbolic proofs

[ADR 0153](decisions/0153-core-is-the-product.md) sets the direction. This file
defines when dive 0.3.0 ships and what work is on the path to it. It gives no
dates and no effort estimates. Progress is the measured gate numbers below.

The owner set this direction on 2026-12-08. Tracking:
[epic #1417](https://github.com/jeffreykentjr/dive/issues/1417), milestone
[`v0.3: symbolic proofs`](https://github.com/jeffreykentjr/dive/milestone/13).

dive 0.2.0 shipped on 2026-11-28 with Sail 0.3.1. Its qualification results
are in [scoreboard.md](scoreboard.md) and the
[release results](developer/release-performance-results.md).

## What 0.3.0 delivers

0.3.0 puts symbolic proofs in every installed dive. The symbolic strategies
(`--strategy symbolic | auto | occupancy | finite-induction | symbolic-path |
compiled`) run in an in-process Rust engine, a port of the Python/CUDD worker
in `scripts/symbolic/`. The engine is pure Rust, with no CUDD FFI, so a
strategy needs no Python environment and no companion install.
[ADR 0161](decisions/0161-optional-finite-symbolic-safety.md) and
[ADR 0170](decisions/0170-in-process-compiled-finite-safety.md) hold the
contracts; charter appendix item 17 records the scope change.

macOS arm64 archives join the install routes (#1415), next to
`cargo install dive-cli` and the Linux x86_64 and aarch64 archives.

A paired Sail point release on Sail 0.4.0 follows dive 0.3.0. It runs
`symbolic-check` and `source-obligations` on the released dive with no
`--dive` flag (jeffreykentjr/sail#805).

The explicit-state product stays what 0.2.0 shipped: R1 to R7 below keep
their definitions and thresholds.

## 0.2.1 patch

A 0.2.1 patch release carries the `serde_json` advisory fix
(RUSTSEC-2026-0649 and RUSTSEC-2026-0650). It ships from the 0.2 line ahead of
0.3.0 and is not gated on anything below.

## Breaking changes

0.3.0 is a minor bump under ADR 0157. The symbolic strategies and their flags
join the installed `--help`, and the symbolic report, receipt and certificate
formats are versioned and frozen (#1416). The curated `## 0.3.0` section of
`CHANGELOG.md` lists each breaking change with its migration.

## Gates

Each gate is measured on the frozen release-candidate commit. All eleven must
hold to tag `v0.3.0`.

| Gate | Requirement | How it is measured |
|---|---|---|
| **R1 Coverage** | Default profile, **Core engine** (`--impl dive:core`), pinned Examples full tier, 1 worker. **0 disagreements.** Agreements plus registered expected divergences are at least 140, the frozen floor from the first release. The run leaves out the long tier, per the cached-TLC discipline. For comparison, 0.1.0 covered 169 with the long tier included. Every other model gives a named refusal or a declared budget stop. The four Core baselines in `conformance/baselines/` are refreshed through the harness from this run. | `dive-conformance run --impl dive:core --impl-profile dive --corpus examples --tier all --workers 1`, without the long-tier models, and the same with `--impl-profile tlc` |
| **R2 Speed** | End to end, including TLC's JVM startup, Core is faster than TLC on the geometric mean over the R1 agreeing models. A model slower than TLC gets a `perf` issue. A model more than 2x slower than TLC blocks the release. | One host, one worker, seed and fingerprint 0: pinned TLC (through the harness JRE) and `dive check` on every R1 agreeing model, wall clock including startup. Report the geometric mean of dive/TLC and list every model above 1x and above 2x. Golden TLC times from another host are triage only. The [R2 measurement procedure](developer/performance.md#r2-measurement-procedure) governs a gate run. |
| **R3 Bare use** | TLAPS and the CommunityModules ship inside dive at the lowest search priority, with provenance recorded. Ten original Examples specifications resolve with **no** `--module-path` or `--library-path` options. Nine must check successfully, including MCPaxos, MCBakery, at least two PlusCal specs and two liveness/fairness specs. EWD998ChanID may succeed or give its specific named VIEW/liveness or recursive-LET refusal (owner-approved bounded fallback); other failures block the gate. | The CI smoke test, and the same smoke on each built release archive with an empty `PATH` |
| **R4 Compat exists** | `--compat=tlc` runs on Core. Its known gaps are listed in `docs/tlc-differences.md`. It is not measured against an agreement target. | Small-tier run in the TLC profile reports no internal errors |
| **R5 Stable surface** | Per-command `--help` works. `--version` names the commit. Unimplemented commands such as `lsp` are hidden. The symbolic strategies and their flags appear in installed `--help`; experimental tuning flags say so in their help. The JSON report, the symbolic report, receipt and certificate formats (#1416) and the CLI help are pinned by golden tests. | Golden tests in the workspace gate |
| **R6 Shipped** | A release workflow builds Linux x86_64, Linux aarch64 and macOS arm64 archives with checksums. No archive contains a Python worker. Every published crate is on crates.io at `0.3.0`, and `cargo install dive-cli --locked` works in a clean Cargo home. `CHANGELOG.md` has a curated `0.3.0` section with measured performance numbers. One release-candidate qualification (`cargo xtask gate --full`) passes on the tagged source. | Release workflow dry run on the candidate, then the run on the tag |
| **R7 Sail with dive** | Sail pinned to the dive release candidate. Through Sail's native temporal backend, checks on small specs and a session of many small checks are much faster than the standard TLC approach (a fresh JVM per check), with the same verdicts and distinct-state counts as the goldens and independently replayed counterexamples. A slower or disagreeing case blocks the release. | S7 of the [release performance qualification](developer/release-performance-plan.md), on one quiet host, 5 alternating repetitions, pinned TLC with its standard invocation |
| **Y1 Port agrees** | The Rust engine agrees with the Python oracle on the full symbolic differential suite: verdicts, counts, depth, exit codes, reports and independently replayed witnesses, for every strategy. The Python worker is deleted only after this holds. | The differential suite in CI (#1410), run on the candidate with both engines |
| **Y2 Scale reproduced** | Each headline scale result in [large-models.md](developer/large-models.md) that the Python worker produced is reproduced on the Rust engine, with the same counts and independently replayed verdicts. Time and peak memory are recorded next to the Python figures; a regression gets a `perf` issue. | One run per result on the quiet reference host, with a compact record under `conformance/reports/perf/` |
| **Y3 Every route** | Every strategy works from `cargo install dive-cli --locked`, the Linux x86_64 and aarch64 archives and the macOS arm64 archive, and through Sail with no `--dive` flag. No route needs Python, CUDD or a companion download; `--strategy compiled` needs no Rust toolchain at run time (#1411). | One smoke per strategy on each route with an empty `PATH`, and Sail's `symbolic-check` and `source-obligations` on the candidate (jeffreykentjr/sail#805) |
| **Y4 Peer panel** | dive has a measured column on the 46-configuration Apalache/Manyan panel (#1299): every configuration has a result, and a resource cutoff is reported as inconclusive. | The panel on the quiet reference host, same limits as the peers, compact record under `conformance/reports/perf/` |

The [release performance qualification](developer/release-performance-plan.md)
runs on the release-candidate source before the tag. Its R2 and S7 runs are
gate runs; its other measurements are directional, and each regression gets a
`perf` issue.

Not required for 0.3.0:
- SMT-based or unbounded symbolic checking;
- macOS as a conformance or performance gate, and macOS archives other than
  arm64;
- Core-native coverage beyond R1;
- distributed workers;
- DAP;
- checkpoint, spill or recovery breadth;
- IOUtils/IOEnv;
- TLC coverage and logical costs;
- LSP;
- the deep tier.

## Critical path

Each item is a checkbox in #1417.

1. **Backend bake-off** (#1408). Choose the pure-Rust decision-diagram back
   end from measurements on the worker's own workloads and record it in an
   ADR. CUDD FFI is not a candidate.
2. **Port** (#1409). Move the worker into a Rust crate behind the existing
   strategies, with the differential suite in CI as the oracle (#1410). The
   port includes a `--strategy compiled` that needs no toolchain at run time (#1411), an `auto`
   fallback that keeps the user's store and output (#1412) and the ADR 0161
   amendment (#1413). The Python worker is deleted when Y1 holds.
3. **Formats** (#1416). Version and freeze the symbolic report, receipt and
   certificate formats, pinned by golden tests.
4. **Divergence registration** (#1414). Register the `inductive-safety`
   verdict in `docs/divergences.md` and describe it in
   `docs/tlc-differences.md`.
5. **macOS archives** (#1415). Build and smoke the macOS arm64 archive in the
   release workflow.
6. **Perf regressions** (#1431, #1432, #1433). Close the three regressions the
   0.2.0 qualification recorded: worker scaling, liveness peak RSS, and the
   exact-store and stop-latency figures.
7. **Evidence campaign** on the frozen candidate, posting each result in
   #1417:
   - `cargo xtask gate --full`;
   - R1 on Core in both profiles, refreshing the Core baselines;
   - R2 under the quiet-node procedure;
   - R3 on each built archive;
   - R7/S7, Sail with dive;
   - Y1 to Y4;
   - a dry run of `release.yml`.
8. **Release.** Lockstep version bump to `0.3.0`, the curated `## 0.3.0`
   CHANGELOG section with measured numbers, then tag and publish dive
   `v0.3.0` once every gate holds (owner, 2026-12-08). The launch post stays a
   draft for the owner.
9. **Sail point release** on Sail 0.4.0, pinned to the published dive
   (jeffreykentjr/sail#805).
10. **Docs surfaces**, before the tag and after publication, per the
    [release playbook](developer/releasing.md#docs-surfaces).

## Status

The current numbers live in [scoreboard.md](scoreboard.md). The pinned status
issue gets one comment per week with the R1–R3 numbers from the latest `main`.
Release-candidate results go in #1417.

The measured wins that the release notes and the launch post quote are
collected in the [gains ledger](developer/release-0.3-gains.md).
