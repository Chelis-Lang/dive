---- MODULE PartialLaterLive ----
EXTENDS Naturals
VARIABLES x, y
Init == x = 0 /\ y = 0
Next == IF x < 2 THEN x' = x + 1 /\ y' = y ELSE x' = x
Spec == Init /\ [][Next]_<<x, y>>
Live == <>(x = 5)
====
