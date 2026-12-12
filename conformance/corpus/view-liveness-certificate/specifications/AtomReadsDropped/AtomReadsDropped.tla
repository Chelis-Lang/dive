---- MODULE AtomReadsDropped ----
\* A temporal atom reads h, which the VIEW DropH drops. Concretely h reaches 2;
\* the class representatives under DropH never show it. DropZ drops only z.
EXTENDS Naturals
VARIABLES x, h, z
vars == <<x, h, z>>
Init == x = 0 /\ h = 0 /\ z = 0
Next == /\ x' = 1 - x
        /\ h' = (IF h < 2 THEN h + 1 ELSE 2)
        /\ z' = 1 - z
Spec == Init /\ [][Next]_vars /\ WF_vars(Next)
Prop == <>(h = 2)
DropH == x
DropZ == <<x, h>>
====
