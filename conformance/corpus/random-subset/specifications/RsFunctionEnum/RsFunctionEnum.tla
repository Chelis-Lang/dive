---- MODULE RsFunctionEnum ----
\* Probe: a draw from an enumerated set of functions, and from a union of
\* function sets.
EXTENDS Naturals, FiniteSets, Randomization, TLC
VARIABLES f, g
Init == /\ f \in RandomSubset(2, {[i \in 1..2 |-> i], [i \in 1..2 |-> 3 - i], [i \in 1..2 |-> 1]})
        /\ g \in RandomSubset(3, [1..2 -> 1..3] \cup [{5} -> 1..2])
Next == UNCHANGED <<f, g>>
Inv == DOMAIN f = 1..2
====
