---- MODULE Bounds ----
EXTENDS Naturals
VARIABLES x,y
Init == /\ x \in {0,1} /\ y=2
Next == UNCHANGED <<x,y>>
Admit == x=0
Safety == x=x
Layout == /\ x \in {0,1} /\ y \in {2}
All == y=2
====
