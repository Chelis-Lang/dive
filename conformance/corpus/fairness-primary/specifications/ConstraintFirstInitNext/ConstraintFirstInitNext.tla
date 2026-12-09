---- MODULE ConstraintFirstInitNext ----
EXTENDS Naturals
VARIABLE x

\* Live's predicate fails only on x = 0, which the constraint removes. TLC
\* never checks that state and reports the Next error on x = 1, the first
\* initial state of the model.
Init == x \in 0..3
Next == x' = IF x = 1 THEN 1 \div 0 ELSE x
Spec == Init /\ [][Next]_x
Live == <>(1 \div x = 7)
Con == x # 0
====
