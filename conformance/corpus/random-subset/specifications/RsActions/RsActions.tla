---- MODULE RsActions ----
\* Probe: two actions draw from the one stream of the expanded state, in
\* TLC's order of the disjuncts.
EXTENDS Naturals, FiniteSets, Randomization, TLC
VARIABLES x, y
Init == x = 1 /\ y = 1
Next == \/ x' \in RandomSubset(1, 1..6) /\ y' = y
        \/ y' \in RandomSubset(1, 1..6) /\ x' = x
Inv == x \in 1..6
====
