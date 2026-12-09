---- MODULE LaterInitFairnessError ----
EXTENDS Naturals
VARIABLE x

\* Next fails on the second initial state. TLC first finishes the first one,
\* where evaluating the fair action fails, and reports that error.
Init == x \in {1, 2}
Next == x' = IF x = 1 THEN 3 ELSE 1 \div 0
Spec == Init /\ [][Next]_x /\ WF_x(x' = 1 \div (x - 1) /\ Next)
Live == <>(x = 5)
====
