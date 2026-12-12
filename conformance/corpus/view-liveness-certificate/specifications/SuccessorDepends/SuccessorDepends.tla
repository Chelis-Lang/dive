---- MODULE SuccessorDepends ----
\* Two states of one DropC class have successors in different classes: x' is
\* computed from c, which DropC drops. Concretely x reaches 2; the
\* representative of class x = 0 (c = 0) only loops back into its class.
EXTENDS Naturals
VARIABLES x, c, z
vars == <<x, c, z>>
Init == x = 0 /\ c = 0 /\ z = 0
Next == /\ x' = (IF x = 2 THEN 2 ELSE x + c)
        /\ c' = 1 - c
        /\ z' = 1 - z
Spec == Init /\ [][Next]_vars /\ WF_vars(Next)
Prop == <>(x = 2)
DropC == x
DropZ == <<x, c>>
====
