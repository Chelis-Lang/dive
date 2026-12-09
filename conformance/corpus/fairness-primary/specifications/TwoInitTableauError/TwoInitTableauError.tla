---- MODULE TwoInitTableauError ----
EXTENDS Naturals
VARIABLE x

\* Live's predicate fails on the second initial state. TLC evaluates it on
\* every initial state before any Next and reports GENERAL 1000.
Init == x \in {0, 2}
Next == x' = 1 \div x
Spec == Init /\ [][Next]_x
Live == <>(1 \div (x - 2) = 1)
====
