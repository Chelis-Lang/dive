---- MODULE Counter ----
EXTENDS Naturals
VARIABLES x, y
Init == x = 0 /\ y = 0
Next == \/ /\ x = 0 /\ x' = 1 /\ UNCHANGED y
        \/ /\ y = 0 /\ y' = 1 /\ UNCHANGED x
TypeOK == x \in 0..3 /\ y \in 0..1
====
