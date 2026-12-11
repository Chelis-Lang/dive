---- MODULE ActCon ----
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 0
Next == \/ x = 0 /\ x' \in {1, 2}
        \/ x \in {1, 2} /\ x' = 0
\* Only the step from 2 to 0 leaves the model, so TLC checks Inv on 0 at
\* level 3 and reports 0, 2, 0. From 1, 0 is reached inside the model, seen.
AC == ~(x = 2 /\ x' = 0)
Inv == TLCGet("level") < 3
====
