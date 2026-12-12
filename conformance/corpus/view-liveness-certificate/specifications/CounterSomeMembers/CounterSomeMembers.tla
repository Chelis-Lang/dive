---- MODULE CounterSomeMembers ----
\* The dropped counter c decides whether x ever becomes 1, so <>(x = 1) holds
\* on some members of the initial DropC class and fails on others. TLC keeps
\* the member with c = 0 and misses the violation.
EXTENDS Naturals
CONSTANT Starts
VARIABLES x, c, z
vars == <<x, c, z>>
Init == x = 0 /\ c \in Starts /\ z = 0
Next == /\ x' = (IF c = 0 THEN 1 ELSE x)
        /\ c' = c
        /\ z' = 1 - z
Spec == Init /\ [][Next]_vars /\ WF_vars(Next)
Prop == <>(x = 1)
DropC == x
DropZ == <<x, c>>
====
