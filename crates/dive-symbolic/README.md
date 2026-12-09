# dive-symbolic

Symbolic finite-state safety checking for TLA+. A bound safety question goes in; exact counts, proofs and counterexample candidates come out. The engine reads no files, clock or environment.

This crate is part of [dive](https://github.com/jeffreykentjr/dive), a native Rust
TLA+ toolchain whose model checker reports the same results as TLC. Most users
want the `dive-cli` command-line tool or the `dive-api` library.
API documentation is on [docs.rs](https://docs.rs/dive-symbolic).
