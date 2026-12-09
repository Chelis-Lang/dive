---- MODULE DivRow ----
EXTENDS Naturals, TLC
VARIABLES s, x
Init == s = 0 /\ x = 0
Pick == s' = 1 /\ x' = 1 \div (x-x)
Next == Pick
Spec == Init /\ [][Next]_<<s, x>> /\ WF_<<s, x>>(Pick)
Live == <>(s = 1)
====
