---- MODULE SeenInvProp ----
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 0
\* 1 is recorded at level 2. The step from 2 (level 3) back to it violates
\* Prop; TLC does not check Inv on a state it has recorded, so it reports
\* Prop at 0, 1, 2, 1 although Inv reads level 4 there.
Next == \/ x = 0 /\ x' = 1
        \/ x = 1 /\ x' = 2
        \/ x = 2 /\ x' = 1
Inv == x = 1 => TLCGet("level") <= 2
Prop == [][~(x = 2 /\ x' = 1)]_x
====
