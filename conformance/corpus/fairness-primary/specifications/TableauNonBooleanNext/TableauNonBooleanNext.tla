---- MODULE TableauNonBooleanNext ----
EXTENDS Naturals
VARIABLE x

\* Live's state predicate is not a Boolean on the initial state. TLC stops
\* there (2102 wrapping 2250) before it evaluates Next.
Init == x = 0
Next == x' = 1 \div x
Spec == Init /\ [][Next]_x
Live == <>(x)
====
