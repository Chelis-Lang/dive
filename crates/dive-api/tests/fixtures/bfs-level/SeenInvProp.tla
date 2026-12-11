---- MODULE SeenInvProp ----
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 0
Next == \/ x = 0 /\ x' = 1
        \/ x = 1 /\ x' = 2
        \/ x = 2 /\ x' = 1
        \/ x = 2 /\ x' = 3
\* From 2, TLC reaches 1 again: seen, so it skips Inv and reports Prop on
\* 0, 1, 2, 1. A trace ending at the new 3 would have stopped at Inv.
Inv == x \in {1, 3} => TLCGet("level") <= 2
Prop == [][~(x = 2 /\ x' \in {1, 3})]_x
====
