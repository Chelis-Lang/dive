---- MODULE RsExists ----
\* Probe: a draw under a bounded quantifier, once for each binding.
EXTENDS Naturals, FiniteSets, Randomization, TLC
VARIABLE x
Init == x = 1
Next == \E i \in 1..2 : x' \in RandomSubset(i, 1..12)
Inv == x \in 1..12
====
