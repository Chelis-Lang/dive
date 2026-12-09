---- MODULE PathControls ----
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == \/ /\ x = 0 /\ x' = 0
        \/ /\ x \in 1..2 /\ x' = x + 1
TypeOK == x \in 0..3
Safe == x # 3
====
