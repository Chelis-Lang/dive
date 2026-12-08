---- MODULE RsEqual ----
\* Probe: the drawn set is the state's value; a count above the set's size
\* gives the whole set.
EXTENDS Naturals, FiniteSets, Randomization, TLC
VARIABLE s
Init == s = RandomSubset(2, 1..6)
Next == \/ s' = RandomSubset(Cardinality(s), 1..6)
        \/ s' = RandomSubset(9, 1..3)
Inv == Cardinality(s) \in {2, 3}
====
