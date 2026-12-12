---- MODULE GuardReadsDropped ----
\* Action guards read c, which the VIEW DropC drops, and choose the successor's
\* class: from x = 0, c = 0 leads to x = 1 and c = 1 leads to x = 2.
EXTENDS Naturals
VARIABLES x, c, z
vars == <<x, c, z>>
Init == x = 0 /\ c = 0 /\ z = 0
A == x = 0 /\ c = 0 /\ x' = 1 /\ c' = 0 /\ z' = 1 - z
B == x = 1 /\ x' = 0 /\ c' = 1 /\ z' = 1 - z
D == x = 0 /\ c = 1 /\ x' = 2 /\ c' = 1 /\ z' = 1 - z
Done == x = 2 /\ UNCHANGED vars
Next == A \/ B \/ D \/ Done
Spec == Init /\ [][Next]_vars /\ WF_vars(Next)
Prop == <>(x = 2)
DropC == x
DropZ == <<x, c>>
====
