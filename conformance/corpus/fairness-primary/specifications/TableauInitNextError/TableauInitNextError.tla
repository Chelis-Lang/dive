---- MODULE TableauInitNextError ----
EXTENDS Naturals
VARIABLE x

\* Both the property's state predicate and Next fail on the initial state.
\* TLC reports the predicate's error, GENERAL 1000, before it evaluates Next.
Init == x = 0
Next == x' = 1 \div x
Bad == IF x = 0 THEN 1 \div 0 = 0 ELSE TRUE
P == (x = 1) \/ <>Bad
====
