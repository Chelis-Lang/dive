---- MODULE FairSubscriptNext ----
EXTENDS Naturals
VARIABLE x

\* The fairness subscript fails on the initial state, but TLC does not
\* evaluate it before Next and reports the Next error (2179).
Init == x = 0
Next == x' = 1 \div x
Spec == Init /\ [][Next]_x /\ WF_<<1 \div x>>(Next)
Live == <>(x = 5)
====
