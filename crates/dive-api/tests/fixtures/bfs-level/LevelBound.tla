---- MODULE LevelBound ----
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 0
\* 0 is generated again from 1 at level 3, outside Bound. TLC never records
\* it there, so it checks Inv on it and reports 0, 1, 0.
Next == x' = (x + 1) % 2
Inv == TLCGet("level") < 3
Bound == TLCGet("level") < 3
====
