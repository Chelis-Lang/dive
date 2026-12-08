---- MODULE RsFunctions ----
\* Probe: a draw from a function set, a record set and a product, which TLC
\* indexes without enumerating them.
EXTENDS Naturals, FiniteSets, Randomization, TLC
VARIABLES f, r, t
Node == 0..2
Init == /\ f \in RandomSubset(3, [Node -> 0..2])
        /\ r \in RandomSubset(2, [a : 1..3, b : BOOLEAN])
        /\ t \in RandomSubset(2, (1..3) \X (1..3))
Next == /\ f' \in RandomSubset(2, [Node -> 0..2])
        /\ UNCHANGED <<r, t>>
Inv == f \in [Node -> 0..2]
====
