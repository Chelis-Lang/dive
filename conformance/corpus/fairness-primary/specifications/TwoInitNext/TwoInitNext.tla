---- MODULE TwoInitNext ----
EXTENDS Naturals
VARIABLE x

\* Live's predicate evaluates on both initial states, so TLC reaches Next on
\* the first one and reports its error (2179) with the other still queued.
Init == x \in {0, 1}
Next == x' = 1 \div x
Spec == Init /\ [][Next]_x
Live == <>(x = 5)
====
