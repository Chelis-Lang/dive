---- MODULE RepeatedInitNext ----
EXTENDS Naturals
VARIABLE x

\* One initial state generated twice; TLC reports the Next error (2179).
Init == x = 0 \/ x = 0
Next == x' = 1 \div x
Spec == Init /\ [][Next]_x
Live == <>(x = 5)
====
