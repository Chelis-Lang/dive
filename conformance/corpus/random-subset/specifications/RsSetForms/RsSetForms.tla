---- MODULE RsSetForms ----
\* Probe: draws from sets TLC holds in other forms: a powerset, a filtered
\* set, a union, a mapped set and an enumerated set.
EXTENDS Naturals, FiniteSets, Randomization, TLC
VARIABLES a, b, c, d, e
Init == /\ a \in RandomSubset(3, SUBSET (1..4))
        /\ b \in RandomSubset(2, {i \in 1..20 : i % 3 = 1})
        /\ c \in RandomSubset(2, (1..4) \cup {10, 20, 30})
        /\ d \in RandomSubset(2, {i * i : i \in 1..6})
        /\ e \in RandomSubset(2, {7, 3, 5, 9})
Next == /\ a' \in RandomSubset(2, SUBSET a)
        /\ b' \in RandomSubset(1, {i \in 1..20 : i >= b})
        /\ UNCHANGED <<c, d, e>>
Inv == a \subseteq 1..4
====
