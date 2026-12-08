---- MODULE RsLetViolation ----
\* Probe: a counterexample whose steps take a member of a LET-bound draw.
\* Its validation needs the draws the trace document records.
EXTENDS Naturals, FiniteSets, Randomization, TLC
VARIABLES x, n
Init == x = 1 /\ n = 0
Next == LET s == RandomSubset(2, 1..12) IN x' \in s /\ n' = n + 1
Inv == n < 3
====
