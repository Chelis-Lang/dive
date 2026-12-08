---- MODULE RsInit ----
\* Probe: Init draws its two initial states; Next is deterministic.
EXTENDS Naturals, FiniteSets, Randomization, TLC
VARIABLE x
Init == x \in RandomSubset(2, 1..9)
Next == x' = IF x = 9 THEN 9 ELSE x + 1
Inv == x \in 1..9
====
