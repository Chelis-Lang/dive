---- MODULE SeenPureInv ----
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 0
Next == \/ x = 0 /\ x' \in {1, 3}
        \/ x = 1 /\ x' = 3
        \/ x = 3 /\ x' = 3
\* LvlInv reads the level; Inv does not and is false on 3 wherever TLC
\* checks it, so a Prop trace 0, 1, 3 into the seen 3 is forged.
LvlInv == TLCGet("level") >= 1
Inv == x # 3
Prop == [][~(x = 1 /\ x' = 3)]_x
====
