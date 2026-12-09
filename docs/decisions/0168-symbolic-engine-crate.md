# 0168: The symbolic engine is a pure crate under dive-api

- **Status:** accepted
- **Date:** 2026-12-08

## Context

The symbolic checker is Python (`scripts/symbolic/`) on CUDD. It is being
ported to Rust on `dive-bdd` (ADR 0167, issue #1409) so that every installed
dive has it. The port is cut into slices that land in parallel, so the crate
boundary, the module seams and the public types have to be fixed before the
first slice.

The Python engine mixes three things: the finite semantics of a bound model,
the files and subprocesses of one run (exporter, `dive validate-trace`,
predicate and trace files, a proof key, memory and time limits), and the
command line. Its counterexamples are trusted only after `dive-trace` has
replayed them, and that check is worth something only while the engine shares
no evaluator with the validator.

## Decision

1. **Crate and edges.** A new crate `dive-symbolic` holds the engine. It
   depends on `dive-bdd` and `dive-ir` only. `dive-api` gains the edge to
   `dive-symbolic` and none to `dive-bdd`. The layering table has a test that
   `dive-symbolic` reaches none of `dive-trace`, `dive-runtime`, `dive-core`,
   `dive-explore`, `dive-eval`, `dive-model`, `dive-value`, `dive-config` or
   `dive-api`, and both gates build it alone in a dedicated target, as they
   do `dive-trace`. `dive-cli`, `dive-conformance` and `dive-bench` reach the
   engine through `dive-api`.

2. **The input types move down.** `SymbolicInput`, `NamedExpr`, `Constant`,
   `Symmetry` and `InputFormat` live in `dive_symbolic::input` and are
   re-exported at their `dive_api::symbolic` paths. The exporter stays in
   `dive-api`, where the binder is. The exported bytes do not change.

3. **Purity.** `dive-symbolic` reads no file, clock, environment variable,
   subprocess or socket, and prints nothing. It takes a bound document and
   limits (a node budget, a cancel hook, a depth limit) and returns rows,
   counterexample candidates and the bytes of files to publish. Paths,
   deadlines, the proof-key file, trace validation and publication belong to
   `dive-api`. A test in the crate enforces the rule on its sources.

4. **Public API.** `dive_api::symbolic` has one entry point per question:
   - `check(&CheckRequest, rows) -> Result<Outcome, UsageError>`, where
     `Outcome` is `Done(Status)` or `UseCore { reason }`. `dive-api` never
     runs the user's Core check: on `UseCore` the caller does, with the
     user's own arguments. `Status` is `Success`, `Violation`, `Unsupported`,
     `Error` or `Stopped`, exit codes 0 to 4.
   - `check_input` for a document in memory, `select` for the choice `auto`
     makes, `source_obligations`, `validate_trace` and `capabilities`.
   - `usage(&Flags)` is the worker's option table over the options as a
     command line gives them; `CheckRequest::validate` applies it to a
     request.
   - `CheckRequest` carries the revisions, a `Strategy` (`Auto { workers }`,
     `Symbolic`, `Occupancy`, `Compiled`, `FiniteInduction`, `SymbolicPath`),
     a `Mode`, `compat_tlc`, and the predicate, trace, budget, proof-key and
     ablation options. The request types are non-exhaustive and have
     constructors.
   - Every counterexample is replayed in a profile its route names:
     `Replay::Tlc`, `Replay::Default` or `Replay::DefaultSeeded { seed }`.
   - Rows are ordered maps written in the Python worker's JSON text.

5. **Seams.** The scaffold fixes `lib.rs`, the evaluator's dispatch
   (`eval/mod.rs`), the `Dialect` hooks, the bind pipeline (`bind.rs`), the
   session loop (`session.rs`), the row type, the probe trait and the
   strategy dispatch in `dive-api`. Every other module is a
   stub that returns `Error::NotPorted(area)`, reported as
   `not ported to the Rust engine: <area>`. A slice fills the files it owns
   and edits no dispatcher. The cutover deletes the `NotPorted` variant, so a
   stub left behind does not compile.

6. **The Python engine is the oracle until it is deleted.** It stays the
   shipped worker and the reference of the differential harness until the
   Rust engine agrees with it on the whole corpus. Nothing user-visible
   changes before that cutover: `dive check --strategy` keeps running the
   Python worker.

Both `dive-bdd` and `dive-symbolic` opt in to crates.io publication, because
the published `dive-api` depends on them.

## Consequences

- An independent replay of every counterexample stays meaningful: the engine
  and `dive-trace` share the IR and nothing else.
- The engine can be driven in memory, by tests and by Sail, without a
  temporary directory.
- Anything that needs a path or the time is written twice over: a pure part
  in `dive-symbolic` that works on bytes, and its file handling in
  `dive-api`.
- Twenty crates are published where ADR 0157 counted eighteen.
- Changing a seam file after the scaffold is a coordinated change, since
  parallel slices build on it.
