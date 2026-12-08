---- MODULE RsViolation ----
\* Probe: a counterexample whose steps are draws of a member. TLC rebuilds
\* the trace by drawing again from each state's stream.
EXTENDS Naturals, FiniteSets, Randomization, TLC
VARIABLES x, n
Init == x = 1 /\ n = 0
Next == x' \in RandomSubset(2, 1..12) /\ n' = n + 1
Inv == n < 3
====
