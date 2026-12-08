---- MODULE RsSetOfSubsets ----
\* Probe: RandomSetOfSubsets in Init and in Next.
EXTENDS Naturals, FiniteSets, Randomization, TLC
VARIABLE s
Init == s \in RandomSetOfSubsets(3, 2, 1..5)
Next == s' \in RandomSetOfSubsets(2, 2, 1..5)
Inv == s \subseteq 1..5
====
