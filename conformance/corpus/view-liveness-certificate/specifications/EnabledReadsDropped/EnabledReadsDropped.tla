---- MODULE EnabledReadsDropped ----
\* Strong fairness on Go2, whose enabledness reads c, which the VIEW DropC
\* drops. Concretely Go2 is enabled infinitely often while x = 0, so x reaches
\* 1; the representative of class x = 0 has c = 0, where Go2 is disabled.
EXTENDS Naturals
VARIABLES x, c, z
vars == <<x, c, z>>
Init == x = 0 /\ c = 0 /\ z = 0
Tick == c' = 1 - c /\ x' = x /\ z' = 1 - z
Go == x = 0 /\ x' = 1 /\ c' = c /\ z' = 1 - z
Go2 == c = 1 /\ Go
Next == Tick \/ Go
Spec == Init /\ [][Next]_vars /\ WF_vars(Tick) /\ SF_vars(Go2)
Prop == <>(x = 1)
DropC == x
DropZ == <<x, c>>
====
