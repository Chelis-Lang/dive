---- MODULE Families ----
EXTENDS FiniteSets, Naturals
CONSTANT IDs
VARIABLES chosen, seen
Pairs == IDs \X IDs
TypeOK == chosen \in SUBSET IDs /\ seen \in SUBSET Pairs
Init == /\ chosen \in SUBSET IDs
        /\ seen = {}
Next == \/ \E q \in SUBSET chosen : \E i \in q :
             /\ seen' = seen \cup {<<i,i>>}
             /\ UNCHANGED chosen
        \/ UNCHANGED <<chosen,seen>>
Diagonal == \A <<i,j>> \in seen : i = j /\ i \in chosen
====
