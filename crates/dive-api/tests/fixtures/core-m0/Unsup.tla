---- MODULE Unsup ----
\* A temporal property that reads data its VIEW drops: refused by the core.
EXTENDS Naturals
VARIABLES x, h
Init == x = 0 /\ h = 0
Next == x' = (x + 1) % 3 /\ h' = 1 - h
Live == <>(h = 1)
View == x
Spec == Init /\ [][Next]_<<x, h>> /\ WF_<<x, h>>(Next)
====
