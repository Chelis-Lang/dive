---- MODULE LaterInitSuccessorError ----
EXTENDS Naturals
VARIABLE x

\* Next fails on the second initial state. TLC first finishes the first one,
\* whose successor x = 3 fails Live's predicate, and reports that error.
Init == x \in {1, 2}
Next == x' = IF x = 1 THEN 3 ELSE 1 \div 0
Spec == Init /\ [][Next]_x
Live == <>(1 \div (x - 3) = 1)
====
