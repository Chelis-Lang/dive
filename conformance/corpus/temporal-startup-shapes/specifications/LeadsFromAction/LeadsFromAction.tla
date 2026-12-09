---- MODULE LeadsFromAction ----
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == x' = 1 - x
Spec == Init /\ [][Next]_x /\ WF_x(Next)
P == <<Next>>_x ~> (x = 0)
====
