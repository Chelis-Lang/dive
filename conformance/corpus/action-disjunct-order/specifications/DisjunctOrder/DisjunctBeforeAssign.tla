---- MODULE DisjunctBeforeAssign ----
\* The same disjunction before the assignments: TLC explores each
\* disjunct as its own branch, and the second applies Head to the
\* empty sequence: an evaluation error.
EXTENDS Sequences
VARIABLES q, n
Init == q = <<>> /\ n = 0
Next == (q = <<>> \/ Head(q) = 1) /\ q' = q /\ n' = n
====
