---- MODULE FalseAssume ----
EXTENDS Naturals
VARIABLE x
ASSUME 1 = 2
Init == x = 0
Next == x' = 1 - x
Spec == Init /\ [][Next]_x /\ WF_x(Next)
Equivalence == []<>(x = 0) <=> []<>(x = 1)
EventuallyAction == <><<Next>>_x
====
