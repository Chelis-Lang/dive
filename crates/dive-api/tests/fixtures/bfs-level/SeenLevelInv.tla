---- MODULE SeenLevelInv ----
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 0
Next == \/ x = 0 /\ x' \in {1, 3}
        \/ x = 1 /\ x' = 3
        \/ x = 3 /\ x' = 3
\* TLC first records 3 at level 2, where Inv is false, and reports Inv on
\* 0, 3. A Prop trace 0, 1, 3 into the seen 3 is forged.
Inv == x = 3 => TLCGet("level") <= 1
Prop == [][~(x = 1 /\ x' = 3)]_x
====
