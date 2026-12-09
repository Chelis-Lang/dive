---- MODULE LaterInitFiftyStates ----
EXTENDS Naturals
VARIABLE x

\* Next fails on the last of fifty initial states. TLC stops earlier, on a
\* successor of x = 20 that fails Live's predicate.
Init == x \in 0..49
Next == x' = IF x = 49 THEN 1 \div 0 ELSE x + 100
Spec == Init /\ [][Next]_x
Live == <>(1 \div (x - 120) = 1)
====
