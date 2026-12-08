---- MODULE RsNestedViolation ----
\* Probe: a counterexample whose steps draw an element of a drawn subset.
EXTENDS Naturals, FiniteSets, Randomization, TLC
VARIABLES x, n
Init == x = 1 /\ n = 0
Next == x' = RandomElement(RandomSubset(2, 1..12)) /\ n' = n + 1
Inv == n < 3
====
