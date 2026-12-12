---- MODULE DisjunctAfterAssign ----
\* With every variable already assigned, TLC evaluates the trailing
\* disjunction left to right and stops at the true q = <<>>, so
\* Head(<<>>) is never evaluated: success.
EXTENDS Sequences
VARIABLES q, n
Init == q = <<>> /\ n = 0
Next == q' = q /\ n' = n /\ (q = <<>> \/ Head(q) = 1)
====
