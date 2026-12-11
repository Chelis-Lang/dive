---- MODULE LaterTableauNextError ----
EXTENDS Naturals
VARIABLE x

Init == x = 3
Next == x' = IF x = 3 THEN 0 ELSE 1 \div x
Spec == Init /\ [][Next]_x
Live == <>(1 \div x = 1)
====
