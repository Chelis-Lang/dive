---- MODULE Swap ----
EXTENDS TLC
CONSTANT Procs
VARIABLE owner
Moves == FALSE
Init == owner \in Procs
Next == Moves /\ owner' \in Procs
Spec == Init /\ [][Next]_owner
TypeOK == owner \in Procs
Sym == Permutations(Procs)
====
