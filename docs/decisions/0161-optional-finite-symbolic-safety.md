# 0161. Optional finite symbolic safety evidence

- **Status:** accepted
- **Date:** 2026-11-20
- **Amendment:** 0.3 release contract ([#1413](https://github.com/jeffreykentjr/dive/issues/1413))

## Context

A finite protocol can have many states with the same local structure. On the
pinned KeyValueStore Large configuration, a decision diagram represents the
complete reachable set in 1,961 nodes. Explicit Core visits 594,616,815
distinct states. The source binder, golden results and independent trace
validator already supply cross-checks. [Measurements](../developer/large-models.md).

## Decision

Ship finite symbolic safety in the dive 0.3 checker on every supported
install route. The CLI and Rust API run the Rust engine in process
([ADR 0167](0167-bdd-backend.md), [ADR 0168](0168-symbolic-engine-crate.md)).
Admission checks total Init and updates against the proposed finite layout.
Symmetry counting requires equivariance and a complete supported group.

A completed search reports counts and breadth-first depth. A shortest
violating trace requires independent replay. Property edits may reuse a
completed closure only after comparing the compiled relation and concrete
encoding. A transferred state predicate is an untrusted induction hypothesis.
The receiver establishes Init inclusion, action preservation and implication
of all requested safety obligations, including deadlock freedom when enabled.

A receipt is a content-addressed cache of discharged obligations. With the
user's proof key, the engine authenticates the receipt with HMAC-SHA-256.
A closure receipt binds the predicate, Init, state constraint, invalid-state
sources, configured properties, variable layout and constant bindings. It
identifies each checked action by the canonical digests of its guard and
updates. An edit to the proof context invalidates the receipt. An edit to
one action requires checking that action and any other obligations without
authenticated matches. Init inclusion and the requested safety conditions
are checked against the current model.

The proof cache also binds the Rust implementation identity, which combines
the crate version and the source epoch defined in
[ADR 0169](0169-symbolic-format-compatibility.md). If the key is absent or the
cache cannot authenticate, the checker discharges the obligations afresh.
This includes receipts and cache files from the Python preview.

## Consequences

Induction can establish safety without visiting states or reporting a
diameter. A failed induction obligation supplies no counterexample.
Symbolic frontier order does not establish a Core prefix count at the first
violating state. The tool exposes these evidence choices in its own report
format. The ordinary Core entry point and its budget and report contracts
continue to apply to `dive check`.
