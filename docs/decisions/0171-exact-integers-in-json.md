# 0171: Exact integers in dive's JSON documents

- **Status:** accepted
- **Date:** 2026-12-11

## Context

dive writes TLA+ integers into JSON that users and tools read back: traces
(`dive-trace`), the state values of `dive check --output json`, bound symbolic
documents, symbolic witnesses and counter traces. dive 0.2 wrote every
integer in `i64` as a bare JSON number. Many readers (JavaScript, `jq`,
Python's float path) hold numbers as doubles, which are exact only within
±2^53, so a larger value can come back as a different integer. The default
profile's integers now reach the full 64-bit range in the symbolic engine
(#1673), so such values are no longer rare. These formats are frozen for 0.3.0
(ADR 0169), so the encoding is a public contract.

## Decision

1. **Writers** emit an integer as a bare JSON number when its magnitude is at
   most 2^53, and as `{"int": "<decimal digits>"}` otherwise, in every
   document above. That includes the display view of a report's
   counterexample states (TLC's structure, `dive_value::json::to_tlc_json_exact`),
   the labeled graph, `ALIAS` renderings and simulation documents; only
   output meant to match TLC's byte for byte (`--trace-format json`) keeps
   bare numbers. The cutoff is 2^53, not 2^63, because it is the bound JSON
   consumers hold exactly: an IEEE double has 53 bits of mantissa. The Python
   engine writes the same form.
2. **Readers** accept the tagged form for any value, and a bare integer token
   only when it parses exactly: within `i64` in `dive-trace`, within `i64` or
   `u64` in the symbolic reader. A float token, or an integer token beyond 64
   bits, is refused by name; it never passes through `f64`. The tagged text
   must be canonical: no leading zero, and not `-0`.
3. **Compatibility.** dive 0.2 documents, with bare 64-bit integers, still
   read and validate. A committed dive 0.2.0 trace
   (`crates/dive-cli/tests/fixtures/trace-0.2/`) pins this.

## Consequences

- Any JSON reader holds every dive integer exactly, provided it reads the
  one-key `{"int": ...}` object, which `dive_trace::value_json` documents.
- A consumer that read bare numbers past 2^53 must accept the tagged form;
  CHANGELOG and `docs/user/traces.md` say so.
- Changing the threshold or the tag later is a format change under ADR 0169.
