---- MODULE RsEqualViolation ----
\* Probe: a counterexample whose steps assign the drawn set.
EXTENDS Naturals, FiniteSets, Randomization, TLC
VARIABLES s, n
Init == s = {} /\ n = 0
Next == s' = RandomSubset(2, 1..12) /\ n' = n + 1
Inv == n < 3
====
