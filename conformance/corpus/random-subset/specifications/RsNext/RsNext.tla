---- MODULE RsNext ----
\* Probe: every expanded state draws its two successors from the stream TLC
\* seeds with the state's fingerprint.
EXTENDS Naturals, FiniteSets, Randomization, TLC
VARIABLE x
Init == x = 1
Next == x' \in RandomSubset(2, 1..12)
Inv == x \in 1..12
====
