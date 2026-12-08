---- MODULE Lanes ----
EXTENDS Naturals
CONSTANTS Limit, Lanes
VARIABLES count, lane
Init == count = 0 /\ lane \in Lanes
Step(l) == count < Limit /\ count' = count + 1 /\ lane' = l
Reset == count = Limit /\ count' = 0 /\ UNCHANGED lane
Next == (\E l \in Lanes : Step(l)) \/ Reset
TypeOK == count \in 0..Limit /\ lane \in Lanes
Low == count < 2
====
