---- MODULE CfgSignedInteger ----
\* A cfg constant written `-1`: TLA+ reads it as the integer -1, TLC's cfg
\* reader rejects it (D-052).
CONSTANT NULL
VARIABLE x
Init == x = 0
Next == x' = x
Inv == x # NULL
====
